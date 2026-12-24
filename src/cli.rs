use crate::config::{
    config_path, load_bridge_config, resolve_app_bundle_id, save_bridge_config, validate_config,
    BridgeConfig, SELF_BUNDLE_ID, VERSION,
};
use crate::router::resolve_route;

pub fn run_if_needed(arguments: &[String]) -> Option<i32> {
    let args = arguments.get(1..).unwrap_or(&[]);
    let command = args.first()?.as_str();
    if command.starts_with("-psn_") {
        return None;
    }

    let is_known = matches!(
        command,
        "test"
            | "browser"
            | "validate"
            | "init"
            | "version"
            | "help"
            | "-h"
            | "--help"
            | "-v"
            | "--version"
    );

    #[cfg(windows)]
    let is_known = is_known || matches!(command, "register" | "unregister" | "status");

    if !is_known {
        return None;
    }

    Some(run(command, &args[1..]))
}

pub fn run(command: &str, arguments: &[String]) -> i32 {
    match command {
        "version" | "-v" | "--version" => {
            println!("URIBridge {VERSION}");
            0
        }
        "help" | "-h" | "--help" => {
            print_help();
            0
        }
        "validate" => run_validate(arguments),
        "init" => run_init(arguments),
        "browser" => run_browser(arguments),
        "test" => run_test(arguments),
        #[cfg(windows)]
        "register" => run_register(arguments),
        #[cfg(windows)]
        "unregister" => run_unregister(),
        #[cfg(windows)]
        "status" => run_status(arguments),
        _ => 0,
    }
}

fn print_help() {
    #[cfg(windows)]
    {
        println!(
            "URIBridge {VERSION} \u{2014} lightweight URL router\n\n\
Usage:\n  \
uribridge test <url> [--source <app>] [--config <path>] [--json]\n  \
uribridge browser [<name-or-bundle-id>] [--config <path>]\n  \
uribridge validate [--config <path>]\n  \
uribridge init [--force] [--config <path>]\n  \
uribridge register [--no-open-settings]\n  \
uribridge unregister\n  \
uribridge status [--config <path>]\n  \
uribridge version | help"
        );
    }
    #[cfg(not(windows))]
    {
        println!(
            "URIBridge {VERSION} \u{2014} lightweight macOS URL router\n\n\
Usage:\n  \
uribridge test <url> [--source <app>] [--config <path>] [--json]\n  \
uribridge browser [<name-or-bundle-id>] [--config <path>]\n  \
uribridge validate [--config <path>]\n  \
uribridge init [--force] [--config <path>]\n  \
uribridge version | help"
        );
    }
}

fn option_value<'a>(option: &str, arguments: &'a [String]) -> Option<&'a str> {
    let prefix = format!("{option}=");
    for (i, arg) in arguments.iter().enumerate() {
        if arg == option {
            if let Some(next) = arguments.get(i + 1) {
                return Some(next.as_str());
            }
        } else if let Some(rest) = arg.strip_prefix(&prefix) {
            return Some(rest);
        }
    }
    None
}

fn run_validate(arguments: &[String]) -> i32 {
    let custom = option_value("--config", arguments);
    let config = match load_bridge_config(custom) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("uribridge: {e}");
            return 1;
        }
    };

    let errors = validate_config(&config);
    if errors.is_empty() {
        println!("Configuration is valid.");
        0
    } else {
        for err in errors {
            eprintln!("Error: {err}");
        }
        1
    }
}

fn run_init(arguments: &[String]) -> i32 {
    let custom = option_value("--config", arguments);
    let force = arguments.iter().any(|a| a == "--force");
    let path = config_path(custom, true);

    if path.exists() && !force {
        eprintln!(
            "Config already exists: {} (use --force to replace)",
            path.display()
        );
        return 1;
    }

    let default_cfg = BridgeConfig::default();
    match save_bridge_config(&default_cfg, custom) {
        Ok(written) => {
            println!("Wrote {}", written.display());
            0
        }
        Err(e) => {
            eprintln!("uribridge: {e}");
            1
        }
    }
}

fn run_browser(arguments: &[String]) -> i32 {
    let custom = option_value("--config", arguments);
    let positional = arguments.iter().enumerate().find_map(|(i, value)| {
        if !value.starts_with('-') && (i == 0 || arguments[i - 1] != "--config") {
            Some(value.as_str())
        } else {
            None
        }
    });

    let mut config = match load_bridge_config(custom) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("uribridge: {e}");
            return 1;
        }
    };

    match positional {
        None => {
            println!("{}", config.default_browser);
            0
        }
        Some(browser) => {
            config.default_browser = browser.to_string();
            match save_bridge_config(&config, custom) {
                Ok(_) => {
                    println!("Default browser set to {browser}");
                    0
                }
                Err(e) => {
                    eprintln!("uribridge: {e}");
                    1
                }
            }
        }
    }
}

fn run_test(arguments: &[String]) -> i32 {
    let custom = option_value("--config", arguments);
    let source = option_value("--source", arguments)
        .map(|s| resolve_app_bundle_id(s, SELF_BUNDLE_ID));
    let as_json = arguments.iter().any(|a| a == "--json");

    let url = arguments.iter().enumerate().find_map(|(i, value)| {
        if !value.starts_with('-')
            && (i == 0 || (arguments[i - 1] != "--source" && arguments[i - 1] != "--config"))
        {
            Some(value.as_str())
        } else {
            None
        }
    });

    let Some(url) = url else {
        eprintln!("Usage: uribridge test <url> [--source <app>] [--config <path>] [--json]");
        return 2;
    };

    let config = match load_bridge_config(custom) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("uribridge: {e}");
            return 1;
        }
    };

    let result = resolve_route(url, source.as_deref(), &config, SELF_BUNDLE_ID);

    if as_json {
        match serde_json::to_string_pretty(&result) {
            Ok(json) => {
                println!("{json}");
                0
            }
            Err(e) => {
                eprintln!("uribridge: {e}");
                1
            }
        }
    } else {
        println!("URL: {}", result.url_string);
        println!(
            "Target: {}",
            result.target_bundle_id.as_deref().unwrap_or("system default")
        );
        if let Some(rule_name) = &result.matched_rule_name {
            println!("Rule: {rule_name}");
        }
        println!("Background: {}", result.open_in_background);
        0
    }
}

#[cfg(windows)]
fn run_register(arguments: &[String]) -> i32 {
    let open_settings = !arguments.iter().any(|a| a == "--no-open-settings");
    match crate::platform::windows::register_handler(open_settings) {
        Ok(handler_path) => {
            println!("Registered URIBridge URL handler: {}", handler_path.display());
            if open_settings {
                println!("Opened Windows Default Apps settings. Select URIBridge for HTTP/HTTPS.");
            }
            0
        }
        Err(e) => {
            eprintln!("uribridge: {e}");
            1
        }
    }
}

#[cfg(windows)]
fn run_unregister() -> i32 {
    match crate::platform::windows::unregister_handler() {
        Ok(()) => {
            println!("Unregistered URIBridge URL handler.");
            0
        }
        Err(e) => {
            eprintln!("uribridge: {e}");
            1
        }
    }
}

#[cfg(windows)]
fn run_status(arguments: &[String]) -> i32 {
    let custom = option_value("--config", arguments);
    let cfg_path = config_path(custom, false);
    let status = crate::platform::windows::registration_status();

    println!("URIBridge {VERSION} (Windows)");
    println!("Config: {} ({})", cfg_path.display(), if cfg_path.exists() { "exists" } else { "default" });
    println!("Handler: {}", status.handler_path.display());
    println!(
        "Registered: {}",
        if status.registered { "yes" } else { "no" }
    );
    println!(
        "HTTP default: {}",
        status.http_prog_id.as_deref().unwrap_or("unknown")
    );
    println!(
        "HTTPS default: {}",
        status.https_prog_id.as_deref().unwrap_or("unknown")
    );
    0
}
