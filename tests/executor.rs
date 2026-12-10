use fuzzbuzz::executor::run;
use std::os::unix::process::ExitStatusExt;

use std::{path::Path, time::Duration};

const TIMEOUT: Duration = Duration::from_secs(5);

#[test]

fn stdin_empty_byte_sequence_returns_18() {
    let path = Path::new("./tests/targets/target/debug/check_stdin");
    let report = run(path, &[], TIMEOUT).expect("failed to run check_stdin");
    assert_eq!(report.status.code(), Some(18));
}

#[test]
fn stdin_matching_byte_sequence_returns_0() {
    let path = Path::new("./tests/targets/target/debug/check_stdin");
    let input = [0xde, 0xad, 0xbe, 0xef, 0x67];
    let report = run(path, &input, TIMEOUT).expect("failed to run check_stdin");
    assert_eq!(report.status.code(), Some(0));
}

#[test]
fn missing_executable_returns_not_found() {
    let path = Path::new("./bla/bla/bla");

    match run(path, &[], TIMEOUT) {
        Ok(_) => panic!("expected invalid executable to fail to launch"),
        Err(err) => assert_eq!(err.kind(), std::io::ErrorKind::NotFound),
    };
}

#[test]
fn abort_signals_abort() {
    let path = Path::new("./tests/targets/target/debug/abort");
    let report = run(path, &[], TIMEOUT).expect("failed to run abort");
    assert_eq!(report.status.signal(), Some(libc::SIGABRT));
}

#[test]
fn sleeping_target_times_out() {
    let path = Path::new("./tests/targets/target/debug/sleep_five_seconds");
    match run(path, &[], Duration::from_millis(500)) {
        Ok(_) => panic!("expected the sleeping target to time out"),
        Err(err) => assert_eq!(err.kind(), std::io::ErrorKind::TimedOut),
    }
}

#[test]
fn unread_stdin_times_out() {
    let path = Path::new("./tests/targets/target/debug/sleep_five_seconds");
    match run(path, &[0xbe, 0xef, 0x67], Duration::from_millis(500)) {
        Ok(_) => panic!("expected the sleeping target to time out"),
        Err(err) => assert_eq!(err.kind(), std::io::ErrorKind::TimedOut),
    }
}