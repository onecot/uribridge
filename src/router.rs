use crate::config::{resolve_app_bundle_id, BridgeConfig, SELF_BUNDLE_ID};
use regex::{Regex, RegexBuilder};
use serde::Serialize;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RouteResult {
    #[serde(rename = "isCustomScheme")]
    pub is_custom_scheme: bool,
    #[serde(rename = "matchedRuleName")]
    pub matched_rule_name: Option<String>,
    #[serde(rename = "openInBackground")]
    pub open_in_background: bool,
    #[serde(rename = "targetBundleId")]
    pub target_bundle_id: Option<String>,
    #[serde(rename = "urlString")]
    pub url_string: String,
}

#[derive(Debug, Default)]
pub struct UrlDeduplicator {
    last_url: Option<String>,
    last_delivery: Option<Instant>,
}

impl UrlDeduplicator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` if `url` is a duplicate delivered within 0.5 seconds.
    pub fn should_skip(&mut self, url: &str) -> bool {
        let now = Instant::now();
        if let (Some(last_url), Some(last_time)) = (&self.last_url, self.last_delivery) {
            if last_url == url && now.duration_since(last_time) < Duration::from_millis(500) {
                return true;
            }
        }
        self.last_url = Some(url.to_string());
        self.last_delivery = Some(now);
        false
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct UrlParts<'a> {
    scheme: &'a str,
    host: &'a str,
    path: &'a str,
}

/// Parses RFC 3986 URI components matching Foundation's `URLComponents(string:)` semantics:
/// - Does not normalize `https://example.com` path to `/` (returns `""`).
/// - Rejects strings containing unescaped whitespace or control characters (returns empty parts).
/// - Does not require a scheme.
fn parse_url_parts(base: &str) -> UrlParts<'_> {
    if base.bytes().any(|b| b <= 0x20 || b == 0x7f) {
        return UrlParts::default();
    }

    let before_query = base.split_once('?').map_or(base, |(before, _)| before);

    let (scheme, rest) = if let Some(colon_idx) = before_query.find(':') {
        let candidate = &before_query[..colon_idx];
        let mut chars = candidate.bytes();
        let valid_scheme = chars
            .next()
            .map(|b| b.is_ascii_alphabetic())
            .unwrap_or(false)
            && chars.all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'.');
        if valid_scheme {
            (candidate, &before_query[colon_idx + 1..])
        } else {
            ("", before_query)
        }
    } else {
        ("", before_query)
    };

    if let Some(after_slashes) = rest.strip_prefix("//") {
        let (authority, path) = match after_slashes.find('/') {
            Some(idx) => (&after_slashes[..idx], &after_slashes[idx..]),
            None => (after_slashes, ""),
        };
        let hostport = authority
            .rsplit_once('@')
            .map_or(authority, |(_, hp)| hp);
        let host = if let Some(after_bracket) = hostport.strip_prefix('[') {
            match after_bracket.find(']') {
                Some(end) => &after_bracket[..end],
                None => return UrlParts::default(),
            }
        } else {
            hostport.split_once(':').map_or(hostport, |(h, _)| h)
        };
        UrlParts { scheme, host, path }
    } else {
        UrlParts {
            scheme,
            host: "",
            path: rest,
        }
    }
}

fn is_http_scheme(scheme: &str) -> bool {
    scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
}

fn split_fragment(input: &str) -> (&str, Option<&str>) {
    match input.split_once('#') {
        Some((base, frag)) => (base, Some(frag)),
        None => (input, None),
    }
}

fn matches_host(host: &str, patterns: &[&str]) -> bool {
    if patterns.is_empty() {
        return true;
    }
    for pattern in patterns {
        let escaped = regex::escape(pattern).replace(r"\*", ".*");
        let full_pattern = format!("^{escaped}$");
        if let Ok(re) = RegexBuilder::new(&full_pattern)
            .case_insensitive(true)
            .build()
        {
            if re.is_match(host) {
                return true;
            }
        }
    }
    false
}

fn matches_path(path: &str, prefix: Option<&str>) -> bool {
    let Some(prefix) = prefix else {
        return true;
    };
    if path == prefix {
        return true;
    }
    if prefix.ends_with('/') {
        path.starts_with(prefix)
    } else {
        let with_slash = format!("{prefix}/");
        path.starts_with(&with_slash)
    }
}

fn regex_matches(pattern: Option<&str>, value: &str) -> bool {
    let Some(pattern) = pattern else {
        return true;
    };
    Regex::new(pattern).map(|re| re.is_match(value)).unwrap_or(false)
}

fn matches_fragment_scheme(fragment: Option<&str>, expected: Option<&str>) -> bool {
    let Some(expected) = expected else {
        return true;
    };
    let Some(fragment) = fragment else {
        return false;
    };
    let trimmed_expected = expected.trim();
    if trimmed_expected.is_empty() {
        return false;
    }
    let prefix = format!("{trimmed_expected}://");
    let escaped = regex::escape(&prefix);
    let full_pattern = format!("^{escaped}");
    let trimmed_fragment = fragment.trim();
    RegexBuilder::new(&full_pattern)
        .case_insensitive(true)
        .build()
        .map(|re| re.is_match(trimmed_fragment))
        .unwrap_or(false)
}

fn matches_source(
    source_app_bundle_id: Option<&str>,
    expected: &[&str],
    self_bundle_id: &str,
) -> bool {
    if expected.is_empty() {
        return true;
    }
    let Some(source) = source_app_bundle_id else {
        return false;
    };
    let resolved_source = resolve_app_bundle_id(source, self_bundle_id);
    for candidate in expected {
        if source.eq_ignore_ascii_case(candidate) {
            return true;
        }
        let resolved_candidate = resolve_app_bundle_id(candidate, self_bundle_id);
        if resolved_source.eq_ignore_ascii_case(&resolved_candidate) {
            return true;
        }
    }
    false
}

fn percent_decode_utf8(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| input.to_string())
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn strip_query_params(input: &str, names: &[String]) -> String {
    if names.is_empty() {
        return input.to_string();
    }
    let (base, fragment) = match input.split_once('#') {
        Some((b, f)) => (b, Some(f)),
        None => (input, None),
    };
    let Some((prefix, query)) = base.split_once('?') else {
        return input.to_string();
    };

    let kept: Vec<&str> = query
        .split('&')
        .filter(|item| {
            let raw_name = item.split_once('=').map_or(*item, |(k, _)| k);
            let name = percent_decode_utf8(raw_name);
            !names.iter().any(|pattern| {
                if let Some(pat_prefix) = pattern.strip_suffix('*') {
                    name.starts_with(pat_prefix)
                } else {
                    name == *pattern
                }
            })
        })
        .collect();

    let mut result = String::with_capacity(input.len());
    result.push_str(prefix);
    if !kept.is_empty() {
        result.push('?');
        result.push_str(&kept.join("&"));
    }
    if let Some(frag) = fragment {
        result.push('#');
        result.push_str(frag);
    }
    result
}

pub fn resolve_route(
    raw_url_string: &str,
    source_app_bundle_id: Option<&str>,
    config: &BridgeConfig,
    self_bundle_id: &str,
) -> RouteResult {
    let (base, fragment) = split_fragment(raw_url_string);
    let parts = parse_url_parts(base);

    for rule in &config.rules {
        if rule.enabled == Some(false) {
            continue;
        }
        let Some(m) = &rule.r#match else {
            continue;
        };

        let mut host_patterns: Vec<&str> = Vec::new();
        if let Some(h) = m.host.as_deref() {
            host_patterns.push(h);
        }
        if let Some(hs) = &m.hosts {
            host_patterns.extend(hs.iter().map(String::as_str));
        }
        if !matches_host(parts.host, &host_patterns) {
            continue;
        }

        if !matches_path(parts.path, m.path_prefix.as_deref()) {
            continue;
        }

        if !regex_matches(m.path_regex.as_deref(), parts.path) {
            continue;
        }

        if !regex_matches(m.url_regex.as_deref(), raw_url_string) {
            continue;
        }

        if let Some(expected_scheme) = m.scheme.as_deref() {
            if !expected_scheme.eq_ignore_ascii_case(parts.scheme) {
                continue;
            }
        }

        if !matches_fragment_scheme(fragment, m.fragment_scheme.as_deref()) {
            continue;
        }

        let mut source_patterns: Vec<&str> = Vec::new();
        if let Some(s) = m.source_app.as_deref() {
            source_patterns.push(s);
        }
        if let Some(ss) = &m.source_apps {
            source_patterns.extend(ss.iter().map(String::as_str));
        }
        if !matches_source(source_app_bundle_id, &source_patterns, self_bundle_id) {
            continue;
        }

        // First matching rule wins — apply rewrite pipeline
        let mut rewritten = raw_url_string.to_string();

        // 1) extractFragment
        if rule.rewrite.as_ref().and_then(|r| r.extract_fragment) == Some(true)
            && m.fragment_scheme.is_some()
            && matches_fragment_scheme(fragment, m.fragment_scheme.as_deref())
        {
            if let Some(frag) = fragment {
                rewritten = frag.to_string();
            }
        }

        // 2) regex replace
        if let Some(rep) = rule.rewrite.as_ref().and_then(|r| r.replace.as_ref()) {
            if let Ok(re) = Regex::new(&rep.regex) {
                rewritten = re.replace_all(&rewritten, rep.with.as_str()).into_owned();
            }
        }

        // 3) stripParams (rule-level + global if rewritten scheme is http/https)
        let (rewritten_base, _) = split_fragment(&rewritten);
        let rewritten_scheme = parse_url_parts(rewritten_base).scheme;
        let mut params_to_strip: Vec<String> = rule
            .rewrite
            .as_ref()
            .and_then(|r| r.strip_params.clone())
            .unwrap_or_default();
        if is_http_scheme(rewritten_scheme) {
            if let Some(global) = &config.strip_params {
                params_to_strip.extend(global.iter().cloned());
            }
        }
        rewritten = strip_query_params(&rewritten, &params_to_strip);

        let (final_base, _) = split_fragment(&rewritten);
        let result_scheme = parse_url_parts(final_base).scheme;
        let is_custom = !is_http_scheme(result_scheme);

        let target_bundle_id = if let Some(open_with) = &rule.open_with {
            Some(resolve_app_bundle_id(open_with, self_bundle_id))
        } else if is_custom {
            None
        } else {
            Some(resolve_app_bundle_id(&config.default_browser, self_bundle_id))
        };

        return RouteResult {
            is_custom_scheme: is_custom,
            matched_rule_name: rule.name.clone(),
            open_in_background: rule.open_in_background.unwrap_or(false),
            target_bundle_id,
            url_string: rewritten,
        };
    }

    // Fallback when no rule matches
    let fallback_params: &[String] = if is_http_scheme(parts.scheme) {
        config.strip_params.as_deref().unwrap_or(&[])
    } else {
        &[]
    };
    let stripped = strip_query_params(raw_url_string, fallback_params);
    let (fallback_base, _) = split_fragment(&stripped);
    let fallback_scheme = parse_url_parts(fallback_base).scheme;
    let is_custom = !is_http_scheme(fallback_scheme);

    RouteResult {
        is_custom_scheme: is_custom,
        matched_rule_name: None,
        open_in_background: false,
        target_bundle_id: Some(resolve_app_bundle_id(
            &config.default_browser,
            self_bundle_id,
        )),
        url_string: stripped,
    }
}

pub fn resolve_route_default(
    raw_url_string: &str,
    source_app_bundle_id: Option<&str>,
    config: &BridgeConfig,
) -> RouteResult {
    resolve_route(raw_url_string, source_app_bundle_id, config, SELF_BUNDLE_ID)
}
