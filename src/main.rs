use std::{env, path::Path, process::ExitCode, time::Duration};

use fuzzbuzz::fuzz::{run_once, single_bit_flips};

pub fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().collect();
    let [_, mode, target, input, timeout] = args.as_slice() else {
        eprintln!("usage: fuzzbuzz <run|fuzz> <target-path> <input-file> <timeout-ms>");
        return ExitCode::FAILURE;
    };
    if mode != "run" && mode != "fuzz" {
        eprintln!("usage: fuzzbuzz <run|fuzz> <target-path> <input-file> <timeout-ms>");
        return ExitCode::FAILURE;
    }

    let Some(timeout_ms) = timeout.to_str().and_then(|value| value.parse::<u64>().ok()) else {
        eprintln!("(!) invalid timeout {timeout:?}. use a nonnegative integer in milliseconds.");
        return ExitCode::FAILURE;
    };
    let target = Path::new(target);
    let input = Path::new(input);
    let mut input_bytes = match std::fs::read(input) {
        Ok(bytes) => bytes,
        Err(err) => {
            eprintln!("(!) could not read {}: {err}", input.display());
            return ExitCode::FAILURE;
        }
    };

    println!("running {}", target.display());
    println!(".. input bytes {}", input_bytes.len());
    println!(".. timeout {timeout_ms} ms");

    let timeout = Duration::from_millis(timeout_ms);
    let result = if mode == "run" {
        run_once(target, &input_bytes, timeout)
    } else {
        single_bit_flips(target, &mut input_bytes, timeout)
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!(".. (!) could not run {}: {err}", target.display());
            ExitCode::FAILURE
        }
    }
}
