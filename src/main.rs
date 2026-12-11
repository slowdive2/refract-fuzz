use std::{env, fs, path::{Path, PathBuf}, process::ExitCode, time::{Duration, SystemTime, UNIX_EPOCH}};
 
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
        run_once(target, &input_bytes, timeout).map(drop)
    } else {
        let run_ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
        let run_dir = PathBuf::from(format!("crashes/run_{run_ms}"));
        fs::create_dir_all(&run_dir)
            .and_then(|()| fs::write(run_dir.join("header"), format!("v2\n{timeout_ms}\n{}\n", target.display())))
            .and_then(|()| fs::write(run_dir.join("seed"), &input_bytes))
            .and_then(|()| fs::File::create(run_dir.join("crashes.log")))
            .and_then(|mut log| single_bit_flips(target, &mut input_bytes, timeout, &mut log))
    };
 
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!(".. (!) could not run {}: {err}", target.display());
            ExitCode::FAILURE
        }
    }
}
 