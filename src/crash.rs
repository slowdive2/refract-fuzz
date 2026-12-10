//! Crash recipe records
//!
//!  FUZZ LOOP (fuzz.rs)
//!
//!    seed ──┐
//!           │   for every (byte_index, bit_index):
//!           │
//!           │   flip_bit(seed, byte_index, bit_index)   ┐ seed is mutated in place
//!           │   signal = run_once(seed)                 │ target sees mutated bytes
//!           │   flip_bit(seed, byte_index, bit_index)   ┘ xor again restores the seed
//!           │
//!           │   if signal is Some(s):
//!           │       crash_log.write_all(CrashRecord { bit_index, outcome: s }.encode_record())
//!           ▼
//!
//!  ENCODE  (CrashRecord::encode_record)
//!
//!    CrashRecord { bit_index, outcome: 6 }
//!            │                       │
//!     mode tag ─► 0 (BitFlip)        │
//!     bit_index ─► payload (48 bits) │
//!            │                       │
//!            ▼                       ▼
//!    ┌────┬────┬────┬────┬────┬────┬────┬────┐
//!    │ 00 │ 06 │ p0 │ p1 │ p2 │ p3 │ p4 │ p5 │   8 bytes, written to crashes.log
//!    └────┴────┴────┴────┴────┴────┴────┴────┘
//!      ▲    ▲    └──── payload, little-endian ────┘
//!      │    └── outcome   1..=127 = signal, 0xFF = timeout
//!      └─────── mode tag  0 = BitFlip, future modes count up
//!
//!    payload for BitFlip:
//!      bit_index = byte_index << 3 | bit_index(0..7)
//!      ┌──────────────────────────────────────────┬─────┐
//!      │            byte_index (45 bits)          │ bit │
//!      └──────────────────────────────────────────┴─────┘
//!                                                   3 bits
//!
//!  ON DISK  (one run directory)
//!
//!    crashes/run_<unix-ms>/
//!      header        format version, timeout ms, target path (text, written once)
//!      seed          original input bytes, stored ONCE
//!      crashes.log   [rec 0][rec 1][rec 2]...   flat array, 8 bytes each
//!                     ▲
//!                     record N lives at byte offset N * 8, no parsing to seek
//!
//!  DECODE + REPLAY  (CrashRecord::decode_record)
//!
//!    crashes.log[N*8 .. N*8+8]
//!            │
//!            ├─ bytes[0]     must be 0 (BitFlip)
//!            ├─ bytes[1]   ─► outcome
//!            └─ bytes[2..8] widened to u64 ─► bit_index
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
 
pub const RECORD_LEN: usize = 8;
 
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrashRecord {
    pub bit_index: u64, // byte_index << 3 | bit, low 48 bits stored
    pub outcome: u8,    // 1..=127 signal, 0xFF timeout
}
 
impl CrashRecord {
    /// [mode_tag:1][outcome:1][payload:6 little-endian]
    pub fn encode_record(self) -> [u8; RECORD_LEN] {
        let mut out = self.bit_index.to_le_bytes();
        out.copy_within(0..6, 2);
        out[0] = 0;
        out[1] = self.outcome;
        out
    }
 
    pub fn decode_record(bytes: &[u8; RECORD_LEN]) -> io::Result<CrashRecord> {
        if bytes[0] != 0 || !matches!(bytes[1], 1..=127 | 0xFF) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "bad crash record"));
        }
        let mut widened = [0u8; 8];
        widened[..6].copy_from_slice(&bytes[2..]);
        Ok(CrashRecord { bit_index: u64::from_le_bytes(widened), outcome: bytes[1] })
    }
}
 
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fuzz::{run_once, single_bit_flips}, mutation::flip_bit};
    use std::{path::Path, time::Duration};
 
    #[test]
    fn record_round_trips() {
        let record = CrashRecord { bit_index: (1 << 48) - 1, outcome: 6 };
        let bytes = record.encode_record();
        assert_eq!(bytes[..2], [0, 6]);
        assert_eq!(CrashRecord::decode_record(&bytes).unwrap(), record);
    }
 
    #[test]
    fn abort_crashes_are_logged_and_replay() {
        let target = Path::new("./tests/targets/target/debug/abort");
        let timeout = Duration::from_secs(5);
        let mut seed = vec![0x41];
        let mut log = Vec::new();
        single_bit_flips(target, &mut seed, timeout, &mut log).unwrap();
        assert_eq!(log.len(), 8 * RECORD_LEN);
 
        for chunk in log.chunks_exact(RECORD_LEN) {
            let record = CrashRecord::decode_record(chunk.try_into().unwrap()).unwrap();
            let mut input = seed.clone();
            flip_bit(&mut input, (record.bit_index >> 3) as usize, (record.bit_index & 7) as u8);
            assert_eq!(run_once(target, &input, timeout).unwrap(), Some(record.outcome as i32));
        }
    }
}
 