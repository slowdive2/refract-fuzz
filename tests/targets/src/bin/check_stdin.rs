use std::{
    io::{self, Read}, 
    process::ExitCode
};

fn main() -> ExitCode {
    let byte_seq: Vec<u8> = vec![0xde, 0xad, 0xbe, 0xef, 0x67]; // creative.
    let mut buffer: Vec<u8> = Vec::new();

    let stdin: io::Stdin = io::stdin();
    let mut handle: io::StdinLock<'_> = stdin.lock();

    if let Ok(_) = handle.read_to_end(&mut buffer) {
        drop(handle);
        if buffer == byte_seq {
            return ExitCode::SUCCESS;
        }
        return ExitCode::from(18);
    }
    ExitCode::FAILURE
}