use std::{io, os::unix::process::ExitStatusExt, path::Path, time::Duration};

use crate::{executor::run, mutation::flip_bit};

// for an n-byte seed, we obtain (8 bits) * (n bytes) possible mutations
// performance:

/*
for an n-byte seed, if we collect all 8n candidates,
then memory will hold 8n^2 bytes of candidate data along
with allocation overhead. this is bad for large inputs

therefore, we reuse the same buffer and avoid building large
candidate queues. this approach limits memory to holding n
bytes of candidate data at any given time

we reuse the Vec<u8> loaded by the CLi to further reduce memory/allocation work

*/
pub fn single_bit_flips(target: &Path, seed: &mut [u8], timeout: Duration) -> io::Result<()> {
    for byte_index in 0..seed.len() {
        for bit_index in 0..8 {
            flip_bit(seed, byte_index, bit_index);
            let result = run_once(target, seed, timeout);
            flip_bit(seed, byte_index, bit_index); // yields original buffer so
            result?;                               // that we mutate 1 bit in place at a time
        }
    }
    Ok(())
}

pub fn run_once(target: &Path, input: &[u8], timeout: Duration) -> io::Result<()> {
    let report = run(target, input, timeout)?;
    match (report.status.code(), report.status.signal()) {
        (Some(code), _) => println!(".. target exited with code {code}"),
        (None, Some(signal)) => println!(".. target terminated by signal {signal}"),
        (None, None) => println!(".. target status {}", report.status),
    }
    println!(".... elapsed {:?}", report.elapsed);
    Ok(())
}
