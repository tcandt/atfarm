use atfarm_desktop_host::DesktopAppHost;
use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    let data_dir = env::var("ATFARM_DATA_DIR").unwrap_or_else(|_| "artifacts/runtime-data".to_string());
    let host = match DesktopAppHost::initialize_default(&data_dir) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("ATFarm host initialization error: {e}");
            std::process::exit(1);
        }
    };

    if args.iter().any(|a| a == "--snapshot-json") {
        let snap = host.runtime.runtime_snapshot();
        println!(
            "{}",
            serde_json::to_string_pretty(&snap).unwrap_or_else(|_| "{}".to_string())
        );
        host.runtime.shutdown();
        return;
    }

    println!("ATFarm v0.1.0 Compact V5 Host initialized (Data dir: {data_dir}).");
    host.runtime.shutdown();
}
