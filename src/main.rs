use std::{env, os::unix::process::ExitStatusExt, path::Path, process::ExitCode, time::Duration};

use fuzzbuzz::executor::run;

pub fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().collect();
    let [_, mode, target, input, timeout] = args.as_slice() else {
        eprintln!("usage: fuzzbuzz run <target-path> <input-file> <timeout-ms>");
        return ExitCode::FAILURE;
    };
    if mode != "run" {
        eprintln!("usage: fuzzbuzz run <target-path> <input-file> <timeout-ms>");
        return ExitCode::FAILURE;
    }

    let Some(timeout_ms) = timeout.to_str().and_then(|value| value.parse::<u64>().ok()) else {
        eprintln!("(!) invalid timeout {timeout:?}. use a nonnegative integer in milliseconds.");
        return ExitCode::FAILURE;
    };
    let target = Path::new(target);
    let input = Path::new(input);
    let input_bytes = match std::fs::read(input) {
        Ok(bytes) => bytes,
        Err(err) => {
            eprintln!("(!) could not read {}: {err}", input.display());
            return ExitCode::FAILURE;
        }
    };

    println!("running {}", target.display());
    println!(".. input bytes {}", input_bytes.len());
    println!(".. timeout {timeout_ms} ms");

    match run(target, &input_bytes, Duration::from_millis(timeout_ms)) {
        Ok(report) => {
            let elapsed = report.elapsed;
            if let Some(code) = report.status.code() {
                println!(".. target exited with code {code}");
            } else if let Some(signal) = report.status.signal() {
                println!(".. target terminated by signal {signal}");
            } else {
                println!(".. target status {}", report.status);
            }
            println!(".... elapsed {elapsed:.1?}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!(".. (!) could not run {}: {err}", target.display());
            ExitCode::FAILURE
        }
    }
}
