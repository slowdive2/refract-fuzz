//! Crash recipe records
//!
//!  FUZZ LOOP (fuzz.rs)
//!
//!    seed ──┐
//!           │   for every (byte_index, bit_index):
//!           │
//!           │   flip_bit(seed, byte_index, bit_index)   ┐ seed is mutated in place
//!           │   outcome = run_once(seed)                │ target sees mutated bytes
//!           │   flip_bit(seed, byte_index, bit_index)   ┘ xor again restores the seed
//!           │
//!           │   if outcome != Exited(0):
//!           │       crash_log.write_all(CrashRecord { bit_index, outcome }.encode_record())
//!           │
//!           │   after the sweep: crash_log.write_all(encode_end(executions))
//!           ▼
//!
//!  ENCODE  (CrashRecord::encode_record)
//!
//!    CrashRecord { bit_index, outcome: Signaled(6) }
//!
//!    0      1      2      4             8                          16
//!    ┌──────┬──────┬──────┬─────────────┬──────────────────────────┐
//!    │ tag  │ kind │ rsvd │ value (i32) │ payload (u64)            │   16 bytes, little-endian
//!    └──────┴──────┴──────┴─────────────┴──────────────────────────┘
//!      tag      mode: 0 = BitFlip, future modes count up, 0xFF = end marker
//!      kind     1 = Exited, 2 = Signaled, 3 = TimedOut (0 in the end marker)
//!      rsvd     zero, room for future flags
//!      value    exit code or signal number (0 for TimedOut)
//!      payload  BitFlip: bit_index. End marker: number of executions.
//!
//!    end marker: written once the sweep completes. A log without one was
//!    killed partway, so a missing record does not mean Exited(0) there.
//!
//!    payload for BitFlip:
//!      bit_index = byte_index << 3 | bit_index(0..7)
//!      ┌──────────────────────────────────────────┬─────┐
//!      │            byte_index (61 bits)          │ bit │
//!      └──────────────────────────────────────────┴─────┘
//!                                                   3 bits
//!
//!  ON DISK  (one run directory)
//!
//!    crashes/run_<unix-ms>/
//!      header        format version, timeout ms, target path (text, written once)
//!      seed          original input bytes, stored ONCE
//!      crashes.log   [rec 0][rec 1]...[end]      flat array, 16 bytes each
//!                     ▲
//!                     record N lives at byte offset N * 16, no parsing to seek
//!
//!  DECODE + REPLAY  (CrashRecord::decode_record)
//!
//!    crashes.log[N*16 .. N*16+16]
//!            │
//!            ├─ bytes[0]       must be 0 (BitFlip)
//!            ├─ bytes[1], [4..8] ─► outcome
//!            └─ bytes[8..16]   ─► bit_index
//!            │
//!            ▼
//!    seed = read(run_<id>/seed)
//!    flip_bit(seed, bit_index >> 3, bit_index & 7)   same function the fuzz loop used,
//!    run_once(seed)  ─► should reproduce outcome     so replay can't drift
//!
//!  INVARIANTS
//!    * flip_bit() is the single definition of the BitFlip mutation
//!    * a record is written (one write syscall) before the next run starts
 
use std::io;

use crate::executor::Outcome;

pub const RECORD_LEN: usize = 16;
pub const END_TAG: u8 = 0xFF;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrashRecord {
    pub bit_index: u64, // byte_index << 3 | bit
    pub outcome: Outcome,
}

impl CrashRecord {
    /// [tag:1][kind:1][reserved:2][value:4 LE][payload:8 LE]
    pub fn encode_record(self) -> [u8; RECORD_LEN] {
        let (kind, value) = match self.outcome {
            Outcome::Exited(code) => (1, code),
            Outcome::Signaled(signal) => (2, signal),
            Outcome::TimedOut => (3, 0),
        };
        encode(0, kind, value, self.bit_index)
    }

    pub fn decode_record(bytes: &[u8; RECORD_LEN]) -> io::Result<CrashRecord> {
        let value = i32::from_le_bytes(bytes[4..8].try_into().unwrap());
        let outcome = match (bytes[0], bytes[1], bytes[2..4] == [0, 0]) {
            (0, 1, true) => Outcome::Exited(value),
            (0, 2, true) => Outcome::Signaled(value),
            (0, 3, true) => Outcome::TimedOut,
            _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "bad crash record")),
        };
        Ok(CrashRecord { bit_index: u64::from_le_bytes(bytes[8..].try_into().unwrap()), outcome })
    }
}

/// End marker: tag 0xFF, payload = number of executions in the completed sweep.
pub fn encode_end(executions: u64) -> [u8; RECORD_LEN] {
    encode(END_TAG, 0, 0, executions)
}

fn encode(tag: u8, kind: u8, value: i32, payload: u64) -> [u8; RECORD_LEN] {
    let mut out = [0u8; RECORD_LEN];
    out[0] = tag;
    out[1] = kind;
    out[4..8].copy_from_slice(&value.to_le_bytes());
    out[8..].copy_from_slice(&payload.to_le_bytes());
    out
}
 
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fuzz::{run_once, single_bit_flips}, mutation::flip_bit};
    use std::{path::Path, time::Duration};
 
    #[test]
    fn record_round_trips() {
        for outcome in [Outcome::Exited(6), Outcome::Signaled(6), Outcome::TimedOut] {
            let record = CrashRecord { bit_index: u64::MAX, outcome };
            assert_eq!(CrashRecord::decode_record(&record.encode_record()).unwrap(), record);
        }
        assert!(CrashRecord::decode_record(&encode_end(8)).is_err());
    }
 
    #[test]
    fn abort_crashes_are_logged_and_replay() {
        let target = Path::new("./tests/targets/target/debug/abort");
        let timeout = Duration::from_secs(5);
        let mut seed = vec![0x41];
        let mut log = Vec::new();
        single_bit_flips(target, &mut seed, timeout, &mut log).unwrap();
        assert_eq!(log.len(), 9 * RECORD_LEN);
        assert_eq!(log[8 * RECORD_LEN..], encode_end(8));
 
        for chunk in log[..8 * RECORD_LEN].chunks_exact(RECORD_LEN) {
            let record = CrashRecord::decode_record(chunk.try_into().unwrap()).unwrap();
            let mut input = seed.clone();
            flip_bit(&mut input, (record.bit_index >> 3) as usize, (record.bit_index & 7) as u8);
            assert_eq!(run_once(target, &input, timeout).unwrap(), record.outcome);
        }
    }
}
 