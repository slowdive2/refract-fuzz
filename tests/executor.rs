use fuzzbuzz::executor::{
    run,
};

use std::{
    path::Path,
};

#[test]

fn stdin_empty_byte_sequence_returns_18() {
    let path = Path::new("./tests/targets/target/debug/check_stdin");
    let report = run(path, &[]).expect("failed to run check_stdin");
    assert_eq!(report.status.code(), Some(18));
}
#[test]

fn stdin_matching_byte_sequence_returns_0() {
    let path = Path::new("./tests/targets/target/debug/check_stdin");
    let input = [0xde, 0xad, 0xbe, 0xef, 0x67];
    let report = run(path, &input).expect("failed to run check_stdin");
    assert_eq!(report.status.code(), Some(0));
}