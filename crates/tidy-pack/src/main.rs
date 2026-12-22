//! See the crate's documentation. `tidy-pack` without arguments says how to
//! call it.

use std::path::PathBuf;
use std::process::ExitCode;

use tidy_pack::{Config, Error, Result, bump, finish, pack};

const HELP: &str = "\
tidy-pack <what> [--app <folder with tidy.toml>]

  version                 prints the version
  bump <part> <date>      raises it: patch, minor, major or none
  pack <target> <folder with the program> <where to> [tidy-setup.exe]
                          makes the release files for one target, such as
                          x86_64-pc-windows-msvc
  finish <files>          writes SHA256SUMS and prints the release's notes";

fn run(mut args: Vec<String>) -> Result<String> {
    let mut app = PathBuf::from(".");
    if let Some(at) = args.iter().position(|a| a == "--app").filter(|at| at + 1 < args.len()) {
        args.remove(at);
        app = args.remove(at).into();
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if args.is_empty() {
        return Err(Error(HELP.into()));
    }
    let config = Config::read(&app)?;
    match args[..] {
        ["version"] => Ok(config.version()?.to_string()),
        ["bump", part, date] => bump(&config, part, date),
        ["pack", target, programs, out, ref setup @ ..] if setup.len() < 2 => {
            let files =
                pack(&config, target, programs.as_ref(), out.as_ref(), setup.first().map(|s| s.as_ref()))?;
            Ok(files.join("\n"))
        }
        ["finish", files] => finish(&config, files.as_ref()),
        _ => Err(Error(HELP.into())),
    }
}

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
