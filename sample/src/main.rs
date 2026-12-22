//! Says its version, or writes it into the file that `TIDY_SAMPLE_LOG` names:
//! that shows which version an installer has started.

#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    let version = env!("CARGO_PKG_VERSION");
    match std::env::var_os("TIDY_SAMPLE_LOG") {
        Some(file) => std::fs::write(file, version).expect("the file can be written"),
        None => println!("{version}"),
    }
}
