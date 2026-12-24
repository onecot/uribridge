#[cfg(target_os = "macos")]
pub mod macos;

#[cfg(windows)]
pub mod windows;

use crate::config::{load_bridge_config, BridgeConfig, SELF_BUNDLE_ID};
use crate::router::{resolve_route, RouteResult};

pub fn dispatch_url_once(raw_url: &str, custom_config: Option<&str>) -> Result<RouteResult, String> {
    let config = load_bridge_config(custom_config).unwrap_or_else(|_| BridgeConfig::default());
    let source = detect_source_app();
    let result = resolve_route(raw_url, source.as_deref(), &config, SELF_BUNDLE_ID);
    open_route(&result)?;
    Ok(result)
}

pub fn detect_source_app() -> Option<String> {
    #[cfg(windows)]
    {
        windows::detect_foreground_source_app()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub fn open_route(result: &RouteResult) -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::open_route(result)
    }
    #[cfg(target_os = "macos")]
    {
        macos::open_route(result);
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = result;
        Err("URL opening is only supported on macOS and Windows".to_string())
    }
}
