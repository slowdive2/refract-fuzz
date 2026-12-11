use std::process::abort;
use std::{
    io::{self, Read}, 
    process::ExitCode
};

fn main() -> ExitCode {
    let byte_seq : Vec<u8> = vec![0x69, 0x20, 0x6C, 0x6F, 0x76, 0x65, 0x20, 0x79, 0x6F, 0x75]; // to claude
    let mut buffer : Vec<u8> = Vec::new();

    let stdin: io::Stdin = io::stdin();
    let mut handle: io::StdinLock<'_> = stdin.lock();

    if let Ok(_) = handle.read_to_end(&mut buffer) {
        drop(handle);
        if buffer == byte_seq {
            abort();
        }
        return ExitCode::from(0);
    }
    ExitCode::FAILURE
}