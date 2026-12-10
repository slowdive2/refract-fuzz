pub(crate) fn flip_bit(seed: &mut [u8], byte_index: usize, bit_index: u8) {
    seed[byte_index] ^= 1u8 << bit_index;
}