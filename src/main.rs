//! update-mime-database — freedesktop MIME database compiler CLI.

use sigmaos_shared_mime_info::{compile, ComponentError};
use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "update-mime-database [OPTIONS] DIRECTORY
Compile shared MIME database.

Options:
  -v            verbose
  -V, --version show version
  -h, --help    show this help
";

fn main() -> ExitCode {
    let mut verbose = false;
    let mut dirs = Vec::new();
    for a in env::args().skip(1) {
        match a.as_str() {
            "-v" => verbose = true,
            "-h" | "--help" => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("update-mime-database 0.1.0 (SigmaOS)");
                return ExitCode::SUCCESS;
            }
            _ if a.starts_with('-') => {
                eprintln!("update-mime-database: invalid option: {a}");
                return ExitCode::from(1);
            }
            _ => dirs.push(a),
        }
    }
    if dirs.len() != 1 {
        eprint!("{USAGE}");
        return ExitCode::from(1);
    }
    match compile(&PathBuf::from(&dirs[0]), verbose) {
        Ok(n) => {
            if verbose {
                eprintln!("{n} types");
            }
            ExitCode::SUCCESS
        }
        Err(ComponentError::Io(e)) => {
            eprintln!("update-mime-database: {e}");
            ExitCode::from(1)
        }
        Err(e) => {
            eprintln!("update-mime-database: {e}");
            ExitCode::from(1)
        }
    }
}
