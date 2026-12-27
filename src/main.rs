//! CLI wrapper around the educational brute-force search.

use std::env;
use std::path::PathBuf;
use std::process;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use btc_bfs::format::format_scientific;
use btc_bfs::{
    load_targets_from_path, run as run_search, SearchConfig, SearchError, SECP256K1_ORDER,
};

#[derive(Debug)]
struct Args {
    targets: PathBuf,
    seconds: Option<f64>,
    workers: usize,
    both_formats: bool,
}

fn main() {
    let program = program_name();
    let raw_args: Vec<String> = env::args().skip(1).collect();

    let args = match parse_args(&program, &raw_args) {
        Ok(Some(args)) => args,
        Ok(None) => return,
        Err(message) => {
            eprintln!("{program}: error: {message}");
            eprintln!("Try '{program} --help' for more information.");
            process::exit(2);
        }
    };

    if let Err(error) = run(&args) {
        eprintln!("Error: {error}");
        process::exit(1);
    }
}

fn run(args: &Args) -> Result<(), SearchError> {
    println!("Loading targets from {} ...", args.targets.display());
    let targets = load_targets_from_path(&args.targets)?;

    if targets.is_empty() {
        eprintln!("No usable addresses found in that CSV (need an 'address' column).");
        process::exit(1);
    }

    println!("Loaded {} target addresses.\n", targets.len());
    println!(
        "Private key space size: ~{}",
        format_scientific(SECP256K1_ORDER, 3)
    );
    println!("Target addresses:       {}", targets.len());
    println!(
        "Effective odds per guess: ~{}\n",
        format_scientific(targets.len() as f64 / SECP256K1_ORDER, 3)
    );

    let interrupted = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&interrupted);
    ctrlc::set_handler(move || flag.store(true, Ordering::SeqCst))
        .map_err(|error| SearchError::Signal(error.to_string()))?;

    let config = SearchConfig {
        seconds: args.seconds,
        workers: args.workers,
        both_formats: args.both_formats,
    };

    let outcome = run_search(&targets, &config, &interrupted)?;

    if let Some(found) = outcome.found {
        println!("\n*** MATCH FOUND ***");
        let json = serde_json::to_string_pretty(&found).expect("found key serialises");
        println!("{json}");
        println!(
            "\n(Yes, really -- if this ever happens for real, stop and verify \
             independently before trusting it; it's astronomically more likely \
             to be a bug than a genuine collision.)"
        );
    }

    Ok(())
}

/// Parses the command line, returning `None` when help was printed.
fn parse_args(program: &str, args: &[String]) -> std::result::Result<Option<Args>, String> {
    let mut targets: Option<PathBuf> = None;
    let mut seconds: Option<f64> = None;
    let mut workers = default_workers();
    let mut both_formats = false;

    let mut index = 0;

    while index < args.len() {
        let arg = args[index].as_str();

        match arg {
            "-h" | "--help" => {
                println!("{}", usage(program));
                return Ok(None);
            }
            "--both-formats" => both_formats = true,
            "--targets" => {
                targets = Some(PathBuf::from(next_value(args, &mut index, arg)?));
            }
            "--seconds" => {
                seconds = Some(parse_seconds(next_value(args, &mut index, arg)?)?);
            }
            "--workers" => {
                workers = parse_workers(next_value(args, &mut index, arg)?)?;
            }
            _ if arg.starts_with("--targets=") => {
                targets = Some(PathBuf::from(&arg["--targets=".len()..]));
            }
            _ if arg.starts_with("--seconds=") => {
                seconds = Some(parse_seconds(&arg["--seconds=".len()..])?);
            }
            _ if arg.starts_with("--workers=") => {
                workers = parse_workers(&arg["--workers=".len()..])?;
            }
            _ if arg.starts_with('-') && arg.len() > 1 => {
                return Err(format!("unrecognized arguments: {arg}"));
            }
            _ => return Err(format!("unrecognized arguments: {arg}")),
        }

        index += 1;
    }

    let targets =
        targets.ok_or_else(|| "the following arguments are required: --targets".to_string())?;

    Ok(Some(Args {
        targets,
        seconds,
        workers,
        both_formats,
    }))
}

/// Returns the value after a flag and advances the index past it.
fn next_value<'a>(
    args: &'a [String],
    index: &mut usize,
    flag: &str,
) -> std::result::Result<&'a str, String> {
    *index += 1;
    args.get(*index)
        .map(String::as_str)
        .ok_or_else(|| format!("argument {flag}: expected one argument"))
}

fn parse_seconds(value: &str) -> std::result::Result<f64, String> {
    value
        .parse()
        .map_err(|_| format!("argument --seconds: invalid float value: '{value}'"))
}

fn parse_workers(value: &str) -> std::result::Result<usize, String> {
    value
        .parse::<usize>()
        .ok()
        .filter(|parsed| *parsed > 0)
        .ok_or_else(|| format!("argument --workers: invalid positive integer value: '{value}'"))
}

fn default_workers() -> usize {
    std::thread::available_parallelism()
        .map(|parallelism| parallelism.get().saturating_sub(1))
        .unwrap_or(1)
        .max(1)
}

fn program_name() -> String {
    env::args()
        .next()
        .map(|arg| {
            std::path::Path::new(&arg)
                .file_name()
                .map_or_else(|| arg.clone(), |name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_default()
}

fn usage(program: &str) -> String {
    format!(
        "usage: {program} --targets TARGETS [--seconds SECONDS] [--workers WORKERS]\n\
         \x20                  [--both-formats]\n\n\
         Brute-force BTC private key search (educational).\n\n\
         options:\n  \
         -h, --help            show this help message and exit\n  \
         --targets TARGETS     CSV file with an 'address' column (required)\n  \
         --seconds SECONDS     stop after this many seconds\n                        \
         (0 = run until Ctrl+C or a match)\n  \
         --workers WORKERS     number of worker threads\n                        \
         (default: CPU count - 1)\n  \
         --both-formats        also check the compressed-pubkey address for each key\n                        \
         (slower, more thorough)\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().copied().map(String::from).collect()
    }

    #[test]
    fn requires_targets() {
        assert!(parse_args("tool", &[]).is_err());
    }

    #[test]
    fn parses_the_required_and_optional_flags() {
        let parsed = parse_args(
            "tool",
            &args(&[
                "--targets",
                "targets.csv",
                "--seconds",
                "30",
                "--workers",
                "8",
            ]),
        )
        .expect("parses")
        .expect("not help");

        assert_eq!(parsed.targets, PathBuf::from("targets.csv"));
        assert_eq!(parsed.seconds, Some(30.0));
        assert_eq!(parsed.workers, 8);
        assert!(!parsed.both_formats);
    }

    #[test]
    fn parses_equals_style_flags_and_both_formats() {
        let parsed = parse_args(
            "tool",
            &args(&[
                "--targets=targets.csv",
                "--seconds=1.5",
                "--workers=2",
                "--both-formats",
            ]),
        )
        .expect("parses")
        .expect("not help");

        assert_eq!(parsed.seconds, Some(1.5));
        assert_eq!(parsed.workers, 2);
        assert!(parsed.both_formats);
    }

    #[test]
    fn rejects_bad_workers_and_unknown_arguments() {
        assert!(parse_args("tool", &args(&["--targets", "t.csv", "--workers", "0"])).is_err());
        assert!(parse_args("tool", &args(&["--nope"])).is_err());
    }

    #[test]
    fn help_is_not_an_error() {
        assert!(parse_args("tool", &args(&["--help"]))
            .expect("help is not an error")
            .is_none());
    }
}
