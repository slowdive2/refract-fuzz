use std::{io::{self, Write}, path::Path, time::Duration};
 
use crate::{crash::{encode_end, CrashRecord}, executor::{run, Outcome}, mutation::flip_bit};
 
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
pub fn single_bit_flips(target: &Path, seed: &mut [u8], timeout: Duration, crash_log: &mut impl Write) -> io::Result<()> {
    for byte_index in 0..seed.len() {
        for bit_index in 0..8 {
            flip_bit(seed, byte_index, bit_index);
            let result = run_once(target, seed, timeout);
            flip_bit(seed, byte_index, bit_index); // yields original buffer so
                                                  // that we mutate 1 bit in place at a time

            // in the future, unique range: exitcode pairs for responsible bit flips will save lots of space
            let outcome = result?;
            if outcome != Outcome::Exited(0) {
                let record = CrashRecord { bit_index: (byte_index as u64) << 3 | bit_index as u64, outcome };
                crash_log.write_all(&record.encode_record())?;
            }
        }
    }
    crash_log.write_all(&encode_end(seed.len() as u64 * 8))
}
 
pub fn run_once(target: &Path, input: &[u8], timeout: Duration) -> io::Result<Outcome> {
    let report = run(target, input, timeout)?;
    match report.outcome {
        Outcome::Exited(code) => println!(".. target exited with code {code}"),
        Outcome::Signaled(signal) => println!(".. target terminated by signal {signal}"),
        Outcome::TimedOut => println!(".. target timed out"),
    }
    println!(".... elapsed {:?}", report.elapsed);
    Ok(report.outcome)
}
 