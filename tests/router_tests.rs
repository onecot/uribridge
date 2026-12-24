use std::fs;
use std::path::PathBuf;
use std::process::Command;
use uribridge::config::{
    load_bridge_config, resolve_app_bundle_id, resolve_windows_config_path, validate_config,
    BridgeConfig, MatchCriteria, RegexReplace, RewriteAction, RoutingRule, SELF_BUNDLE_ID,
};
use uribridge::router::{resolve_route, RouteResult, UrlDeduplicator};

fn route(
    url: &str,
    rule: RoutingRule,
    browser: &str,
    strip: Option<Vec<String>>,
    source: Option<&str>,
) -> RouteResult {
    let config = BridgeConfig {
        default_browser: browser.to_string(),
        idle_exit_seconds: 1.5,
        strip_params: strip,
        rules: vec![rule],
    };
    resolve_route(url, source, &config, SELF_BUNDLE_ID)
}

fn route_safari(url: &str, rule: RoutingRule) -> RouteResult {
    route(url, rule, "Safari", None, None)
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "uribridge-test-{}-{}",
        name,
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

// =========================================================================
// All 33 original RouterTests.swift cases
// =========================================================================

#[test]
fn test_01_02_03_04_legacy_rules_and_verbatim_extraction() {
    let legacy_json = r#"{"defaultBrowser":"Safari","idleExitSeconds":1.5,"rules":[{"host":"www.zotero.org","pathPrefix":"/open","allowedScheme":"zotero","targetBundleId":"org.zotero.zotero"},{"host":"obsidian.md","pathPrefix":"/open","allowedScheme":"obsidian","targetBundleId":"md.obsidian"}]}"#;
    let legacy: BridgeConfig = serde_json::from_str(legacy_json).expect("legacy rules decode");

    // 1. legacy rules decode
    assert_eq!(legacy.rules.len(), 2);
    // 2. legacy allowedScheme maps to fragmentScheme
    assert_eq!(
        legacy.rules[0].r#match.as_ref().and_then(|m| m.fragment_scheme.as_deref()),
        Some("zotero")
    );
    // 3. legacy Zotero deep link is extracted verbatim
    let zotero = resolve_route(
        "https://www.zotero.org/open#zotero://open-pdf/library/items/5TUXH53C?page=5",
        None,
        &legacy,
        SELF_BUNDLE_ID,
    );
    assert_eq!(
        zotero.url_string,
        "zotero://open-pdf/library/items/5TUXH53C?page=5"
    );
    assert_eq!(zotero.target_bundle_id.as_deref(), Some("org.zotero.zotero"));
    assert!(zotero.is_custom_scheme);

    // 4. Obsidian percent escapes survive extraction
    let obsidian = resolve_route(
        "https://obsidian.md/open#obsidian://open?vault=Obsidian&file=ML%20Concepts/AdaBoost%20%28draft%29%23How%20it%20works",
        None,
        &legacy,
        SELF_BUNDLE_ID,
    );
    assert_eq!(
        obsidian.url_string,
        "obsidian://open?vault=Obsidian&file=ML%20Concepts/AdaBoost%20%28draft%29%23How%20it%20works"
    );
}

#[test]
fn test_05_06_exact_host_matching() {
    let exact = RoutingRule {
        r#match: Some(MatchCriteria {
            host: Some("example.com".to_string()),
            ..Default::default()
        }),
        open_with: Some("Chrome".to_string()),
        ..Default::default()
    };
    // 5. exact host matches case insensitively
    assert_eq!(
        route_safari("https://EXAMPLE.com/a", exact.clone())
            .target_bundle_id
            .as_deref(),
        Some("com.google.Chrome")
    );
    // 6. exact host does not match subdomain
    assert_eq!(
        route_safari("https://sub.example.com/a", exact)
            .target_bundle_id
            .as_deref(),
        Some("com.apple.Safari")
    );
}

#[test]
fn test_07_08_09_wildcard_host_matching() {
    let wildcard = RoutingRule {
        r#match: Some(MatchCriteria {
            host: Some("*.github.com".to_string()),
            ..Default::default()
        }),
        open_with: Some("Chrome".to_string()),
        ..Default::default()
    };
    // 7. wildcard host excludes apex
    assert_eq!(
        route_safari("https://github.com/x", wildcard.clone())
            .target_bundle_id
            .as_deref(),
        Some("com.apple.Safari")
    );
    // 8. wildcard host matches subdomain
    assert_eq!(
        route_safari("https://sub.github.com/x", wildcard.clone())
            .target_bundle_id
            .as_deref(),
        Some("com.google.Chrome")
    );
    // 9. wildcard host matches nested subdomain
    assert_eq!(
        route_safari("https://a.b.github.com/x", wildcard)
            .target_bundle_id
            .as_deref(),
        Some("com.google.Chrome")
    );
}

#[test]
fn test_10_hosts_array() {
    let hosts = RoutingRule {
        r#match: Some(MatchCriteria {
            hosts: Some(vec!["one.test".to_string(), "two.test".to_string()]),
            ..Default::default()
        }),
        open_with: Some("Chrome".to_string()),
        ..Default::default()
    };
    assert_eq!(
        route_safari("https://two.test/", hosts.clone())
            .target_bundle_id
            .as_deref(),
        Some("com.google.Chrome")
    );
    assert_eq!(
        route_safari("https://no.test/", hosts)
            .target_bundle_id
            .as_deref(),
        Some("com.apple.Safari")
    );
}

#[test]
fn test_11_12_13_path_prefix() {
    let prefix = RoutingRule {
        r#match: Some(MatchCriteria {
            host: Some("example.com".to_string()),
            path_prefix: Some("/docs".to_string()),
            ..Default::default()
        }),
        open_with: Some("Chrome".to_string()),
        ..Default::default()
    };
    // 11. pathPrefix matches exact path
    assert_eq!(
        route_safari("https://example.com/docs", prefix.clone())
            .target_bundle_id
            .as_deref(),
        Some("com.google.Chrome")
    );
    // 12. pathPrefix matches child path
    assert_eq!(
        route_safari("https://example.com/docs/page", prefix.clone())
            .target_bundle_id
            .as_deref(),
        Some("com.google.Chrome")
    );
    // 13. pathPrefix does not match partial segment
    assert_eq!(
        route_safari("https://example.com/docsite", prefix)
            .target_bundle_id
            .as_deref(),
        Some("com.apple.Safari")
    );
}

#[test]
fn test_14_15_16_regex_and_scheme() {
    // 14. pathRegex
    let path_regex = RoutingRule {
        r#match: Some(MatchCriteria {
            path_regex: Some("^/tickets/[0-9]+$".to_string()),
            ..Default::default()
        }),
        open_with: Some("Chrome".to_string()),
        ..Default::default()
    };
    assert_eq!(
        route_safari("https://example.com/tickets/42", path_regex)
            .target_bundle_id
            .as_deref(),
        Some("com.google.Chrome")
    );

    // 15. urlRegex
    let url_regex = RoutingRule {
        r#match: Some(MatchCriteria {
            url_regex: Some(r"^https://example\.com/".to_string()),
            ..Default::default()
        }),
        open_with: Some("Chrome".to_string()),
        ..Default::default()
    };
    assert_eq!(
        route_safari("https://example.com/a", url_regex)
            .target_bundle_id
            .as_deref(),
        Some("com.google.Chrome")
    );

    // 16. scheme match
    let scheme = RoutingRule {
        r#match: Some(MatchCriteria {
            scheme: Some("mailto".to_string()),
            ..Default::default()
        }),
        open_with: Some("Mail".to_string()),
        ..Default::default()
    };
    assert_eq!(
        route_safari("mailto:hello@example.com", scheme)
            .target_bundle_id
            .as_deref(),
        Some("com.apple.mail")
    );
}

#[test]
fn test_17_18_source_app_matching() {
    let source = RoutingRule {
        r#match: Some(MatchCriteria {
            source_app: Some("Slack".to_string()),
            ..Default::default()
        }),
        open_with: Some("Chrome".to_string()),
        ..Default::default()
    };
    // 17. source app alias matches bundle ID
    assert_eq!(
        route(
            "https://example.com",
            source.clone(),
            "Safari",
            None,
            Some("com.tinyspeck.slackmacgap")
        )
        .target_bundle_id
        .as_deref(),
        Some("com.google.Chrome")
    );
    // 18. source app matches friendly name
    assert_eq!(
        route("https://example.com", source, "Safari", None, Some("slack"))
            .target_bundle_id
            .as_deref(),
        Some("com.google.Chrome")
    );
}

#[test]
fn test_19_20_21_22_fragment_extraction_security() {
    let fragment_rule = RoutingRule {
        r#match: Some(MatchCriteria {
            host: Some("example.com".to_string()),
            fragment_scheme: Some("zotero".to_string()),
            ..Default::default()
        }),
        rewrite: Some(RewriteAction {
            extract_fragment: Some(true),
            ..Default::default()
        }),
        open_with: Some("Zotero".to_string()),
        ..Default::default()
    };
    // 19. fragment scheme extracted
    assert_eq!(
        route_safari("https://example.com/#zotero://open/1", fragment_rule.clone()).url_string,
        "zotero://open/1"
    );
    // 20. file fragment is not extracted
    assert_eq!(
        route_safari("https://example.com/#file:///etc/passwd", fragment_rule.clone()).url_string,
        "https://example.com/#file:///etc/passwd"
    );
    // 21. javascript fragment is not extracted
    assert_eq!(
        route_safari("https://example.com/#javascript:alert(1)", fragment_rule).url_string,
        "https://example.com/#javascript:alert(1)"
    );
    // 22. extractFragment without scheme is blocked
    let unsafe_rule = RoutingRule {
        r#match: Some(MatchCriteria {
            host: Some("example.com".to_string()),
            ..Default::default()
        }),
        rewrite: Some(RewriteAction {
            extract_fragment: Some(true),
            ..Default::default()
        }),
        ..Default::default()
    };
    assert_eq!(
        route_safari("https://example.com/#zotero://open", unsafe_rule).url_string,
        "https://example.com/#zotero://open"
    );
}

#[test]
fn test_23_24_25_26_strip_params() {
    // 23 & 24. rule stripParams preserves fragment and other query, http fallback to defaultBrowser
    let stripping = RoutingRule {
        r#match: Some(MatchCriteria {
            host: Some("example.com".to_string()),
            ..Default::default()
        }),
        rewrite: Some(RewriteAction {
            strip_params: Some(vec!["private".to_string(), "utm_*".to_string()]),
            ..Default::default()
        }),
        ..Default::default()
    };
    let stripped_result = route_safari(
        "https://example.com/?keep=1&utm_source=x&private=y#frag",
        stripping,
    );
    assert_eq!(stripped_result.url_string, "https://example.com/?keep=1#frag");
    assert_eq!(
        stripped_result.target_bundle_id.as_deref(),
        Some("com.apple.Safari")
    );

    // 25. global stripParams
    let global_cfg = BridgeConfig {
        default_browser: "Safari".to_string(),
        idle_exit_seconds: 1.5,
        strip_params: Some(vec!["utm_*".to_string()]),
        rules: vec![],
    };
    let global_strip = resolve_route(
        "https://example.com/?utm_source=x&keep=2#f",
        None,
        &global_cfg,
        SELF_BUNDLE_ID,
    );
    assert_eq!(global_strip.url_string, "https://example.com/?keep=2#f");

    // 26. empty query marker is removed
    let only_tracking = resolve_route(
        "https://example.com/?utm_source=x",
        None,
        &global_cfg,
        SELF_BUNDLE_ID,
    );
    assert_eq!(only_tracking.url_string, "https://example.com/");
}

#[test]
fn test_27_28_29_30_31_rewrite_background_ordering_self_loop() {
    // 27. regex replacement
    let zoom = RoutingRule {
        r#match: Some(MatchCriteria {
            host: Some("zoom.us".to_string()),
            ..Default::default()
        }),
        rewrite: Some(RewriteAction {
            replace: Some(RegexReplace {
                regex: r"^https://zoom\.us/j/".to_string(),
                with: "zoommtg://zoom.us/j/".to_string(),
            }),
            ..Default::default()
        }),
        ..Default::default()
    };
    let zoom_res = route_safari("https://zoom.us/j/123", zoom);
    assert_eq!(zoom_res.url_string, "zoommtg://zoom.us/j/123");
    assert!(zoom_res.is_custom_scheme);
    assert_eq!(zoom_res.target_bundle_id, None);

    // 28. openInBackground
    let background = RoutingRule {
        r#match: Some(MatchCriteria {
            host: Some("example.com".to_string()),
            ..Default::default()
        }),
        open_in_background: Some(true),
        ..Default::default()
    };
    assert!(route_safari("https://example.com", background).open_in_background);

    // 29. disabled rule skipped
    let disabled = RoutingRule {
        enabled: Some(false),
        r#match: Some(MatchCriteria {
            host: Some("example.com".to_string()),
            ..Default::default()
        }),
        open_with: Some("Chrome".to_string()),
        ..Default::default()
    };
    assert_eq!(
        route_safari("https://example.com", disabled)
            .target_bundle_id
            .as_deref(),
        Some("com.apple.Safari")
    );

    // 30. first matching rule wins
    let first = RoutingRule {
        name: Some("first".to_string()),
        r#match: Some(MatchCriteria {
            host: Some("example.com".to_string()),
            ..Default::default()
        }),
        open_with: Some("Chrome".to_string()),
        ..Default::default()
    };
    let second = RoutingRule {
        name: Some("second".to_string()),
        r#match: Some(MatchCriteria {
            host: Some("example.com".to_string()),
            ..Default::default()
        }),
        open_with: Some("Firefox".to_string()),
        ..Default::default()
    };
    let ordered = resolve_route(
        "https://example.com",
        None,
        &BridgeConfig {
            default_browser: "Safari".to_string(),
            idle_exit_seconds: 1.5,
            strip_params: None,
            rules: vec![first, second],
        },
        SELF_BUNDLE_ID,
    );
    assert_eq!(ordered.matched_rule_name.as_deref(), Some("first"));
    assert_eq!(ordered.target_bundle_id.as_deref(), Some("com.google.Chrome"));

    // 31. self-loop target falls back to Safari
    let self_loop = RoutingRule {
        r#match: Some(MatchCriteria {
            host: Some("example.com".to_string()),
            ..Default::default()
        }),
        open_with: Some("dev.onecot.uribridge".to_string()),
        ..Default::default()
    };
    assert_eq!(
        route_safari("https://example.com", self_loop)
            .target_bundle_id
            .as_deref(),
        Some("com.apple.Safari")
    );
}

#[test]
fn test_32_33_validation_and_alias_case_insensitivity() {
    // 32. config validation reports bad timeout, regex and unsafe extraction
    let invalid = BridgeConfig {
        default_browser: "Safari".to_string(),
        idle_exit_seconds: -1.0,
        strip_params: None,
        rules: vec![RoutingRule {
            name: Some("bad".to_string()),
            r#match: Some(MatchCriteria {
                path_regex: Some("[".to_string()),
                ..Default::default()
            }),
            rewrite: Some(RewriteAction {
                extract_fragment: Some(true),
                replace: Some(RegexReplace {
                    regex: "(".to_string(),
                    with: "x".to_string(),
                }),
                strip_params: None,
            }),
            ..Default::default()
        }],
    };
    let validation = validate_config(&invalid).join(" ");
    assert!(validation.contains("negative"));
    assert!(validation.contains("pathRegex"));
    assert!(validation.contains("fragmentScheme"));
    assert!(validation.contains("replace.regex"));

    // 33. alias resolution is case insensitive
    assert_eq!(
        resolve_app_bundle_id("sLaCk", SELF_BUNDLE_ID),
        "com.tinyspeck.slackmacgap"
    );
}

// =========================================================================
// Additional edge-case, Windows, CLI, and example config tests
// =========================================================================

#[test]
fn test_percent_decoded_param_stripping_and_capture_replace() {
    let rule = RoutingRule {
        r#match: Some(MatchCriteria {
            host: Some("example.com".to_string()),
            ..Default::default()
        }),
        rewrite: Some(RewriteAction {
            replace: Some(RegexReplace {
                regex: r"^https://example\.com/r/([^/?#]+)/([^/?#]+)".to_string(),
                with: "https://target.example/$2/$1".to_string(),
            }),
            strip_params: Some(vec!["utm_*".to_string()]),
            ..Default::default()
        }),
        ..Default::default()
    };
    let res = route_safari(
        "https://example.com/r/one/two?utm%5Fsource=mail&keep=1#sec",
        rule,
    );
    assert_eq!(res.url_string, "https://target.example/two/one?keep=1#sec");
}

#[test]
fn test_deduplicator_window() {
    let mut dedupe = UrlDeduplicator::new();
    assert!(!dedupe.should_skip("https://example.com/a"));
    assert!(dedupe.should_skip("https://example.com/a"));
    assert!(!dedupe.should_skip("https://example.com/b"));
}

#[test]
fn test_windows_config_path_fallback() {
    let root = temp_dir("win-cfg-path");
    let appdata = root.join("AppData");
    let userprofile = root.join("UserProfile");
    fs::create_dir_all(&appdata).unwrap();
    let fallback_dir = userprofile.join(".config").join("uribridge");
    fs::create_dir_all(&fallback_dir).unwrap();
    let fallback_file = fallback_dir.join("config.json");
    fs::write(&fallback_file, "{}").unwrap();

    // When AppData config doesn't exist, read falls back to %USERPROFILE%\.config\uribridge\config.json
    let read_path = resolve_windows_config_path(Some(&appdata), Some(&userprofile), false);
    assert_eq!(read_path, fallback_file);

    // Write always targets %APPDATA%\uribridge\config.json
    let write_path = resolve_windows_config_path(Some(&appdata), Some(&userprofile), true);
    assert_eq!(write_path, appdata.join("uribridge").join("config.json"));

    // Once AppData config exists, read uses AppData config
    fs::create_dir_all(write_path.parent().unwrap()).unwrap();
    fs::write(&write_path, "{}").unwrap();
    let read_path_after = resolve_windows_config_path(Some(&appdata), Some(&userprofile), false);
    assert_eq!(read_path_after, write_path);

    let _ = fs::remove_dir_all(&root);
}

#[cfg(windows)]
#[test]
fn test_windows_alias_and_self_loop_guards() {
    use uribridge::platform::windows::{is_self_target, windows_candidates_for_target};

    assert!(is_self_target("dev.onecot.uribridge"));
    assert!(is_self_target("uribridge.exe"));
    assert!(is_self_target("URIBRIDGE-HANDLER.EXE"));
    assert!(!is_self_target("msedge.exe"));

    let (exes, paths) = windows_candidates_for_target("Edge");
    assert!(exes.contains(&"msedge.exe"));
    assert!(!paths.is_empty());

    let (exes, _) = windows_candidates_for_target("com.google.Chrome");
    assert!(exes.contains(&"chrome.exe"));

    let (exes, _) = windows_candidates_for_target("LibreWolf");
    assert!(exes.contains(&"librewolf.exe"));
}

#[test]
fn test_all_example_configs_load_and_validate() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let examples_dir = manifest_dir.join("examples");
    let mut count = 0;

    for entry in fs::read_dir(&examples_dir).expect("read examples dir") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) == Some("json") {
            count += 1;
            let cfg = load_bridge_config(Some(path.to_str().unwrap()))
                .unwrap_or_else(|e| panic!("failed to load {}: {e}", path.display()));
            let errors = validate_config(&cfg);
            assert!(
                errors.is_empty(),
                "example {} had validation errors: {:?}",
                path.display(),
                errors
            );
        }
    }
    assert!(count >= 4, "expected at least 4 example configs");
}

#[test]
fn test_cli_subcommands_end_to_end() {
    let bin = env!("CARGO_BIN_EXE_uribridge");
    let dir = temp_dir("cli-e2e");
    let cfg_file = dir.join("config.json");
    let cfg_str = cfg_file.to_str().unwrap();

    // 1. version
    let out = Command::new(bin).arg("--version").output().unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "URIBridge 1.0.1");

    // 2. init
    let out = Command::new(bin)
        .args(["init", "--config", cfg_str])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(cfg_file.exists());

    // 3. init without --force fails
    let out = Command::new(bin)
        .args(["init", "--config", cfg_str])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("Config already exists"));

    // 4. init with --force succeeds
    let out = Command::new(bin)
        .args(["init", "--force", "--config", cfg_str])
        .output()
        .unwrap();
    assert!(out.status.success());

    // 5. browser set + query
    let out = Command::new(bin)
        .args(["browser", "Firefox", "--config", cfg_str])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "Default browser set to Firefox"
    );

    let out = Command::new(bin)
        .args(["browser", "--config", cfg_str])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "Firefox");

    // 6. validate
    let out = Command::new(bin)
        .args(["validate", "--config", cfg_str])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "Configuration is valid."
    );

    // 7. test missing url -> exit 2
    let out = Command::new(bin).args(["test"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));

    // 8. test --json
    let out = Command::new(bin)
        .args([
            "test",
            "https://example.com",
            "--config",
            cfg_str,
            "--json",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let parsed: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("valid json from test --json");
    assert_eq!(parsed["urlString"], "https://example.com");
    assert_eq!(parsed["targetBundleId"], "org.mozilla.firefox");
    assert_eq!(parsed["matchedRuleName"], serde_json::Value::Null);
    assert_eq!(parsed["openInBackground"], false);
    assert_eq!(parsed["isCustomScheme"], false);

    let _ = fs::remove_dir_all(&dir);
}
