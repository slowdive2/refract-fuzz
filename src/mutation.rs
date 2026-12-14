pub(crate) fn flip_bit(seed: &mut [u8], byte_index: usize, bit_index: u8) {
    seed[byte_index] ^= 1u8 << bit_index;
}

pub(crate) fn flip_nbits(seed: &mut [u8], byte_index: usize, num_bits: u8, bit_index: u8) {
    for i in 0..num_bits {
        let bit = bit_index + i;
        seed[byte_index + (bit/8) as usize] ^= 1 << (bit % 8);
    }
}

pub(crate) struct BitFlip {
    pub byte_index: usize,
    pub bit_index: u8,
    pub num_bits: u8
}

pub(crate) fn bit_flip_sweep(seed_len: usize, num_bits: u8) -> impl Iterator<Item = BitFlip> {
    let total_bits = seed_len * 8;
    let width = num_bits as usize;

    let count = if width == 0 || width > total_bits{
        0
    } else {
        total_bits - width + 1
    };

    (0..count).map(move |start_bit| BitFlip { 
        byte_index: start_bit/8,
        bit_index: (start_bit % 8) as u8, 
        num_bits
    })
}