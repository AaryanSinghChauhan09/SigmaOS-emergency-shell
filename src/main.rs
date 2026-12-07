//! emergency-shell — SigmaOS minimal rescue shell.
//!
//! Usage:
//!   emergency-shell [-c "command"]   Run one command and exit
//!   emergency-shell                  Interactive REPL on stdin/stdout
//!   emergency-shell --help           This text
//!
//! Safe builtins only — no shell spawning, no pipes/globs.

use sigmaos_emergency_shell::emshell::EmergencyShell;
use std::io::{self, BufReader};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut shell = EmergencyShell::new();

    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("usage: emergency-shell [-c \"command\"] | [interactive REPL]");
        println!("commands: help pwd cd ls cat echo date uname uptime ps df free env exit");
        return ExitCode::SUCCESS;
    }

    if let Some(i) = args.iter().position(|a| a == "-c" || a == "--command") {
        if let Some(cmd) = args.get(i + 1) {
            return match shell.exec_line(cmd) {
                Ok(out) => {
                    print!("{out}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("emergency-shell: {e}");
                    ExitCode::FAILURE
                }
            };
        }
        eprintln!("emergency-shell: -c requires a command");
        return ExitCode::FAILURE;
    }

    // interactive REPL
    let stdin = io::stdin();
    let reader = BufReader::new(stdin.lock());
    let stdout = io::stdout();
    match shell.repl(reader, stdout.lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("emergency-shell: {e}");
            ExitCode::FAILURE
        }
    }
}
