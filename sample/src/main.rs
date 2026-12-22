//! Says its version, or writes it into the file that `TIDY_SAMPLE_LOG` names:
//! that shows which version an installer has started. With `TIDY_SAMPLE_CALLS`
//! it adds its options to that file: the system sample is also called by the
//! installer.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        if let Some(file) = std::env::var_os("TIDY_SAMPLE_CALLS") {
            let file = std::fs::OpenOptions::new().append(true).create(true).open(file);
            writeln!(file.expect("the file can be opened"), "{}", args.join(" ")).expect("it can be written");
        }
        return;
    }
    let version = env!("CARGO_PKG_VERSION");
    match std::env::var_os("TIDY_SAMPLE_LOG") {
        Some(file) => std::fs::write(file, version).expect("the file can be written"),
        None => println!("{version}"),
    }
}
