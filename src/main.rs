//! SigmaOS-mintlocale — locale.gen tool (locale-gen equivalent).
//!
//! Commands:
//!   list [file]                     Show enabled/available locales
//!   generate [--target DIR] [file]  Build enabled locales via localedef
//!   status [--target DIR] [file]    Report which enabled locales are missing
//!
//! Defaults: file `/etc/locale.gen`, target `/usr/lib/locale`.

#![forbid(unsafe_code)]
#![deny(clippy::all)]

use std::path::PathBuf;
use std::process::ExitCode;

use sigmaos_mintlocale::{generate, load, missing};

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("mintlocale: {msg}");
    ExitCode::FAILURE
}

const USAGE: &str = "usage: mintlocale <command> [options]\n\
         commands:\n\
         \x20 list [file]\n\
         \x20 generate [--target DIR] [file]\n\
         \x20 status [--target DIR] [file]";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        help();
    }
    let cmd = args[0].as_str();
    if !matches!(cmd, "list" | "generate" | "status") {
        usage();
    }

    // Parse trailing options: --target DIR, positional file.
    let mut target = PathBuf::from("/usr/lib/locale");
    let mut file: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--target" => {
                i += 1;
                match args.get(i) {
                    Some(t) => target = PathBuf::from(t),
                    None => return fail("--target requires a path"),
                }
            }
            a if a.starts_with('-') => return fail(format!("unknown option: {a}")),
            a => {
                if file.is_some() {
                    return fail("only one file argument allowed");
                }
                file = Some(PathBuf::from(a));
            }
        }
        i += 1;
    }
    let file = file.unwrap_or_else(|| PathBuf::from("/etc/locale.gen"));

    let entries = match load(&file) {
        Ok(e) => e,
        Err(e) => return fail(format!("{}: {e}", file.display())),
    };

    match cmd {
        "list" => {
            let mut enabled = 0;
            let mut avail = 0;
            for e in &entries {
                if e.enabled {
                    enabled += 1;
                    println!("{}\t{}", e.output_name(), e.codeset);
                } else {
                    avail += 1;
                }
            }
            eprintln!("# {enabled} enabled, {avail} available (commented)");
            ExitCode::SUCCESS
        }
        "generate" => match generate(&entries, &target) {
            Ok(produced) => {
                println!(
                    "generated {} locale(s) into {}",
                    produced.len(),
                    target.display()
                );
                for p in &produced {
                    println!("  {p}");
                }
                ExitCode::SUCCESS
            }
            Err(e) => fail(e.to_string()),
        },
        "status" => {
            let miss = missing(&entries, &target);
            let total = entries.iter().filter(|e| e.enabled).count();
            if miss.is_empty() {
                println!(
                    "all {total} enabled locale(s) present in {}",
                    target.display()
                );
                ExitCode::SUCCESS
            } else {
                println!("{} of {total} enabled locale(s) missing:", miss.len());
                for m in &miss {
                    println!("  {m}");
                }
                ExitCode::FAILURE
            }
        }
        _ => usage(),
    }
}
