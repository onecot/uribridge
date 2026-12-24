use std::process;
use uribridge::{cli, platform};

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if let Some(code) = cli::run_if_needed(&args) {
        process::exit(code);
    }

    // Direct URL dispatch if a URL argument was passed (e.g. `uribridge https://example.com`)
    if let Some(first) = args.get(1) {
        if !first.starts_with("-psn_") {
            match platform::dispatch_url_once(first, None) {
                Ok(_) => process::exit(0),
                Err(e) => {
                    eprintln!("uribridge: {e}");
                    process::exit(1);
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        let code = platform::macos::run_app_loop();
        process::exit(code);
    }

    #[cfg(not(target_os = "macos"))]
    {
        let code = cli::run("help", &[]);
        process::exit(code);
    }
}
