use std::process::ExitCode;
use std::{thread, time::Duration};

fn main() -> ExitCode {
    let five_seconds = Duration::new(5, 0);
    thread::sleep(five_seconds);
    ExitCode::SUCCESS
}

// important: stdin always stays open for 5 seconds while never being read from