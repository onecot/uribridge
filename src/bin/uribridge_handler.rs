#![cfg_attr(windows, windows_subsystem = "windows")]

use std::process;
use uribridge::platform;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let Some(url) = args.get(1) else {
        process::exit(0);
    };

    if url.trim().is_empty() {
        process::exit(0);
    }

    let _ = platform::dispatch_url_once(url, None);
}
