use regex::Regex;
use serde::de::{self, Deserializer};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const VERSION: &str = "1.0.1";
pub const SELF_BUNDLE_ID: &str = "dev.onecot.uribridge";

pub fn default_browser_name() -> &'static str {
    #[cfg(windows)]
    {
        "Edge"
    }
    #[cfg(not(windows))]
    {
        "Safari"
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BridgeConfig {
    #[serde(rename = "defaultBrowser")]
    pub default_browser: String,
    #[serde(rename = "idleExitSeconds")]
    pub idle_exit_seconds: f64,
    pub rules: Vec<RoutingRule>,
    #[serde(rename = "stripParams", skip_serializing_if = "Option::is_none")]
    pub strip_params: Option<Vec<String>>,
}

impl Default for BridgeConfig {
    fn default() -> Self {
        Self {
            default_browser: default_browser_name().to_string(),
            idle_exit_seconds: 1.5,
            rules: Vec::new(),
            strip_params: None,
        }
    }
}

impl<'de> Deserialize<'de> for BridgeConfig {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct RawBridgeConfig {
            #[serde(rename = "defaultBrowser")]
            default_browser: Option<String>,
            #[serde(rename = "idleExitSeconds")]
            idle_exit_seconds: Option<f64>,
            #[serde(rename = "stripParams")]
            strip_params: Option<Vec<String>>,
            rules: Option<Vec<RoutingRule>>,
        }

        let raw = RawBridgeConfig::deserialize(deserializer)?;
        Ok(Self {
            default_browser: raw
                .default_browser
                .unwrap_or_else(|| default_browser_name().to_string()),
            idle_exit_seconds: raw.idle_exit_seconds.unwrap_or(1.5),
            rules: raw.rules.unwrap_or_default(),
            strip_params: raw.strip_params,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct RoutingRule {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(rename = "match", skip_serializing_if = "Option::is_none")]
    pub r#match: Option<MatchCriteria>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(rename = "openInBackground", skip_serializing_if = "Option::is_none")]
    pub open_in_background: Option<bool>,
    #[serde(rename = "openWith", skip_serializing_if = "Option::is_none")]
    pub open_with: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rewrite: Option<RewriteAction>,
}

fn decode_optional_field<T, E>(map: &Map<String, Value>, key: &str) -> Result<Option<T>, E>
where
    T: for<'de> Deserialize<'de>,
    E: de::Error,
{
    match map.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => serde_json::from_value(v.clone()).map(Some).map_err(E::custom),
    }
}

impl<'de> Deserialize<'de> for RoutingRule {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let map = Map::<String, Value>::deserialize(deserializer)?;

        let name: Option<String> = decode_optional_field(&map, "name")?;
        let enabled: Option<bool> =
            Some(decode_optional_field::<bool, D::Error>(&map, "enabled")?.unwrap_or(true));
        let open_in_background: Option<bool> = decode_optional_field(&map, "openInBackground")?;

        if map.contains_key("match") || map.contains_key("rewrite") || map.contains_key("openWith") {
            let r#match: Option<MatchCriteria> = decode_optional_field(&map, "match")?;
            let rewrite: Option<RewriteAction> = decode_optional_field(&map, "rewrite")?;
            let open_with: Option<String> = decode_optional_field(&map, "openWith")?;
            Ok(Self {
                enabled,
                r#match,
                name,
                open_in_background,
                open_with,
                rewrite,
            })
        } else {
            let host: Option<String> = decode_optional_field(&map, "host")?;
            let path_prefix: Option<String> = decode_optional_field(&map, "pathPrefix")?;
            let allowed_scheme: Option<String> = decode_optional_field(&map, "allowedScheme")?;
            let target_bundle_id: Option<String> = decode_optional_field(&map, "targetBundleId")?;

            Ok(Self {
                enabled,
                r#match: Some(MatchCriteria {
                    host,
                    path_prefix,
                    fragment_scheme: allowed_scheme,
                    ..MatchCriteria::default()
                }),
                name,
                open_in_background,
                open_with: target_bundle_id,
                rewrite: Some(RewriteAction {
                    extract_fragment: Some(true),
                    ..RewriteAction::default()
                }),
            })
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct MatchCriteria {
    #[serde(rename = "fragmentScheme", skip_serializing_if = "Option::is_none")]
    pub fragment_scheme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hosts: Option<Vec<String>>,
    #[serde(rename = "pathPrefix", skip_serializing_if = "Option::is_none")]
    pub path_prefix: Option<String>,
    #[serde(rename = "pathRegex", skip_serializing_if = "Option::is_none")]
    pub path_regex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scheme: Option<String>,
    #[serde(rename = "sourceApp", skip_serializing_if = "Option::is_none")]
    pub source_app: Option<String>,
    #[serde(rename = "sourceApps", skip_serializing_if = "Option::is_none")]
    pub source_apps: Option<Vec<String>>,
    #[serde(rename = "urlRegex", skip_serializing_if = "Option::is_none")]
    pub url_regex: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct RewriteAction {
    #[serde(rename = "extractFragment", skip_serializing_if = "Option::is_none")]
    pub extract_fragment: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replace: Option<RegexReplace>,
    #[serde(rename = "stripParams", skip_serializing_if = "Option::is_none")]
    pub strip_params: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegexReplace {
    pub regex: String,
    pub with: String,
}

fn home_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        env::var_os("USERPROFILE")
            .or_else(|| env::var_os("HOME"))
            .map(PathBuf::from)
    }
    #[cfg(not(windows))]
    {
        env::var_os("HOME").map(PathBuf::from)
    }
}

pub fn expand_tilde(path: &str) -> PathBuf {
    if path == "~" {
        if let Some(home) = home_dir() {
            return home;
        }
    } else if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = home_dir() {
            return home.join(rest);
        }
    }
    #[cfg(windows)]
    if let Some(rest) = path.strip_prefix("~\\") {
        if let Some(home) = home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(path)
}

/// Resolves the Windows config path given APPDATA and USERPROFILE directories.
/// For reads, if `%APPDATA%\uribridge\config.json` does not exist and
/// `%USERPROFILE%\.config\uribridge\config.json` exists, falls back to the latter.
pub fn resolve_windows_config_path(
    appdata: Option<&Path>,
    userprofile: Option<&Path>,
    for_write: bool,
) -> PathBuf {
    let primary = appdata
        .map(|p| p.join("uribridge").join("config.json"))
        .or_else(|| userprofile.map(|p| p.join(".config").join("uribridge").join("config.json")))
        .unwrap_or_else(|| PathBuf::from("config.json"));

    if !for_write && !primary.exists() {
        if let Some(profile) = userprofile {
            let fallback = profile.join(".config").join("uribridge").join("config.json");
            if fallback.exists() {
                return fallback;
            }
        }
    }
    primary
}

pub fn default_config_path(for_write: bool) -> PathBuf {
    #[cfg(windows)]
    {
        let appdata = env::var_os("APPDATA").map(PathBuf::from);
        let userprofile = env::var_os("USERPROFILE")
            .or_else(|| env::var_os("HOME"))
            .map(PathBuf::from);
        resolve_windows_config_path(appdata.as_deref(), userprofile.as_deref(), for_write)
    }
    #[cfg(not(windows))]
    {
        let _ = for_write;
        expand_tilde("~/.config/uribridge/config.json")
    }
}

pub fn config_path(custom_path: Option<&str>, for_write: bool) -> PathBuf {
    match custom_path {
        Some(p) => {
            let expanded = expand_tilde(p);
            if expanded.is_absolute() {
                expanded
            } else {
                env::current_dir()
                    .map(|cwd| cwd.join(&expanded))
                    .unwrap_or(expanded)
            }
        }
        None => default_config_path(for_write),
    }
}

pub fn load_bridge_config(custom_path: Option<&str>) -> Result<BridgeConfig, String> {
    let path = config_path(custom_path, false);
    if !path.exists() {
        return Ok(BridgeConfig::default());
    }
    let data = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    serde_json::from_str::<BridgeConfig>(&data).map_err(|e| e.to_string())
}

pub fn save_bridge_config(
    config: &BridgeConfig,
    custom_path: Option<&str>,
) -> Result<PathBuf, String> {
    let path = config_path(custom_path, true);
    write_config_atomically(config, &path).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn write_config_atomically(config: &BridgeConfig, path: &Path) -> io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;

    let json = serde_json::to_string_pretty(config)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_name = format!(".uribridge-{}-{}.tmp", std::process::id(), nanos);
    let tmp_path = parent.join(tmp_name);

    fs::write(&tmp_path, json.as_bytes())?;
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    Ok(())
}

pub fn validate_config(config: &BridgeConfig) -> Vec<String> {
    let mut errors = Vec::new();
    if config.idle_exit_seconds < 0.0 {
        errors.push("idleExitSeconds must not be negative".to_string());
    }

    for (index, rule) in config.rules.iter().enumerate() {
        let default_label = format!("rules[{index}]");
        let label = rule.name.as_deref().unwrap_or(&default_label);

        if let Some(m) = &rule.r#match {
            if let Some(pat) = &m.path_regex {
                if Regex::new(pat).is_err() {
                    errors.push(format!(
                        "{label}.match.pathRegex is not a valid regular expression"
                    ));
                }
            }
            if let Some(pat) = &m.url_regex {
                if Regex::new(pat).is_err() {
                    errors.push(format!(
                        "{label}.match.urlRegex is not a valid regular expression"
                    ));
                }
            }
        }

        if rule.rewrite.as_ref().and_then(|r| r.extract_fragment) == Some(true) {
            let has_scheme = rule
                .r#match
                .as_ref()
                .and_then(|m| m.fragment_scheme.as_deref())
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
            if !has_scheme {
                errors.push(format!(
                    "{label}.rewrite.extractFragment requires match.fragmentScheme"
                ));
            }
        }

        if let Some(rep) = rule.rewrite.as_ref().and_then(|r| r.replace.as_ref()) {
            if Regex::new(&rep.regex).is_err() {
                errors.push(format!(
                    "{label}.rewrite.replace.regex is not a valid regular expression"
                ));
            }
        }
    }

    errors
}

pub fn resolve_app_bundle_id(name_or_bundle_id: &str, self_bundle_id: &str) -> String {
    let name = name_or_bundle_id.trim();
    let lower = name.to_ascii_lowercase();
    let resolved = match lower.as_str() {
        "safari" => "com.apple.Safari",
        "dia" => "company.thebrowser.dia",
        "chrome" | "google chrome" => "com.google.Chrome",
        "arc" => "company.thebrowser.Browser",
        "firefox" => "org.mozilla.firefox",
        "brave" => "com.brave.Browser",
        "edge" | "microsoft edge" => "com.microsoft.edgemac",
        "orion" => "com.kagi.kagimacOS",
        "zen" => "app.zen-browser.zen",
        "vivaldi" => "com.vivaldi.Vivaldi",
        "opera" => "com.operasoftware.Opera",
        "zotero" => "org.zotero.zotero",
        "obsidian" => "md.obsidian",
        "slack" => "com.tinyspeck.slackmacgap",
        "mail" => "com.apple.mail",
        "linear" => "com.linear",
        "notion" => "notion.id",
        "vs code" | "visual studio code" => "com.microsoft.VSCode",
        "zoom" => "us.zoom.xos",
        _ => name,
    };

    if resolved.eq_ignore_ascii_case(self_bundle_id) {
        "com.apple.Safari".to_string()
    } else {
        resolved.to_string()
    }
}
