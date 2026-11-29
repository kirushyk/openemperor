//! Packing in DEFLATE, for the zlib stream the original's saved games carry: repeats found
//! over the last 32 KiB and written with the fixed Huffman codes, which any inflater reads.

/// How far back a repeat may be found, and how short and long one may be.
const WINDOW: usize = 32 * 1024;
const SHORTEST: usize = 3;
const LONGEST: usize = 258;
/// How many earlier places with the same three bytes are tried for each repeat.
const TRIES: usize = 64;
const HASH_BITS: u32 = 15;

/// Where each length code starts, for 257 on, and how many extra bits follow it.
const LENGTHS: [(u16, u8); 29] = [
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 0),
    (11, 1),
    (13, 1),
    (15, 1),
    (17, 1),
    (19, 2),
    (23, 2),
    (27, 2),
    (31, 2),
    (35, 3),
    (43, 3),
    (51, 3),
    (59, 3),
    (67, 4),
    (83, 4),
    (99, 4),
    (115, 4),
    (131, 5),
    (163, 5),
    (195, 5),
    (227, 5),
    (258, 0),
];

/// Where each distance code starts, and how many extra bits follow it.
const DISTANCES: [(u16, u8); 30] = [
    (1, 0),
    (2, 0),
    (3, 0),
    (4, 0),
    (5, 1),
    (7, 1),
    (9, 2),
    (13, 2),
    (17, 3),
    (25, 3),
    (33, 4),
    (49, 4),
    (65, 5),
    (97, 5),
    (129, 6),
    (193, 6),
    (257, 7),
    (385, 7),
    (513, 8),
    (769, 8),
    (1025, 9),
    (1537, 9),
    (2049, 10),
    (3073, 10),
    (4097, 11),
    (6145, 11),
    (8193, 12),
    (12289, 12),
    (16385, 13),
    (24577, 13),
];

/// Bits written from the lowest up, as DEFLATE has them.
#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    held: u32,
    count: u32,
}

impl Bits {
    fn put(&mut self, value: u32, bits: u32) {
        self.held |= value << self.count;
        self.count += bits;
        while self.count >= 8 {
            self.out.push(self.held as u8);
            self.held >>= 8;
            self.count -= 8;
        }
    }

    /// A Huffman code, which goes highest bit first.
    fn code(&mut self, code: u32, bits: u32) {
        self.put(code.reverse_bits() >> (32 - bits), bits);
    }

    /// A literal or length symbol by the fixed codes.
    fn symbol(&mut self, symbol: u16) {
        let symbol = u32::from(symbol);
        match symbol {
            0..=143 => self.code(0x30 + symbol, 8),
            144..=255 => self.code(0x190 + symbol - 144, 9),
            256..=279 => self.code(symbol - 256, 7),
            _ => self.code(0xc0 + symbol - 280, 8),
        }
    }

    fn repeat(&mut self, length: usize, distance: usize) {
        let code = LENGTHS
            .iter()
            .rposition(|&(from, _)| usize::from(from) <= length)
            .unwrap_or(0);
        let (from, extra) = LENGTHS[code];
        self.symbol(257 + code as u16);
        self.put((length - usize::from(from)) as u32, u32::from(extra));
        let code = DISTANCES
            .iter()
            .rposition(|&(from, _)| usize::from(from) <= distance)
            .unwrap_or(0);
        let (from, extra) = DISTANCES[code];
        self.code(code as u32, 5);
        self.put((distance - usize::from(from)) as u32, u32::from(extra));
    }

    fn finish(mut self) -> Vec<u8> {
        if self.count > 0 {
            self.out.push(self.held as u8);
        }
        self.out
    }
}

fn hash(data: &[u8], at: usize) -> usize {
    let three = u32::from(data[at]) | u32::from(data[at + 1]) << 8 | u32::from(data[at + 2]) << 16;
    (three.wrapping_mul(0x9e37_79b1) >> (32 - HASH_BITS)) as usize
}

/// The bytes packed as one final DEFLATE block of the fixed codes.
pub fn deflate(data: &[u8]) -> Vec<u8> {
    let mut bits = Bits::default();
    // The last block, packed with the fixed codes.
    bits.put(1, 1);
    bits.put(1, 2);
    let mut head = vec![usize::MAX; 1 << HASH_BITS];
    let mut earlier = vec![usize::MAX; data.len()];
    let mut at = 0;
    let remember = |at: usize, head: &mut [usize], earlier: &mut [usize]| {
        if at + SHORTEST <= data.len() {
            let key = hash(data, at);
            earlier[at] = head[key];
            head[key] = at;
        }
    };
    while at < data.len() {
        let mut best = (0, 0);
        if at + SHORTEST <= data.len() {
            let most = LONGEST.min(data.len() - at);
            let mut from = head[hash(data, at)];
            for _ in 0..TRIES {
                if from == usize::MAX || at - from > WINDOW {
                    break;
                }
                let length = (0..most)
                    .take_while(|&n| data[from + n] == data[at + n])
                    .count();
                if length > best.0 {
                    best = (length, at - from);
                    if length == most {
                        break;
                    }
                }
                from = earlier[from];
            }
        }
        if best.0 >= SHORTEST {
            bits.repeat(best.0, best.1);
            for n in at..at + best.0 {
                remember(n, &mut head, &mut earlier);
            }
            at += best.0;
        } else {
            bits.symbol(u16::from(data[at]));
            remember(at, &mut head, &mut earlier);
            at += 1;
        }
    }
    bits.symbol(256);
    bits.finish()
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in data.chunks(5552) {
        for &byte in chunk {
            a += u32::from(byte);
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    b << 16 | a
}

/// The bytes as a zlib stream: its header, the DEFLATE block and the Adler-32 sum.
pub fn zlib(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    out.extend(deflate(data));
    out.extend(adler32(data).to_be_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_packed_unpacks_to_the_same_bytes() {
        let mut data: Vec<u8> = b"Fremen, Fremen, Fremen: the spice must flow. ".repeat(40);
        data.extend((0..5000u32).map(|n| (n * 7919 % 251) as u8));
        data.extend(std::iter::repeat_n(0, 1000));
        for sample in [&data[..], b"", b"a", b"ab", b"abcabcabcabc"] {
            let packed = zlib(sample);
            assert_eq!(
                crate::inflate::unzlib(&packed).as_deref(),
                Some(sample),
                "{} bytes",
                sample.len()
            );
        }
        assert!(zlib(&data).len() < data.len() / 2, "repeats are packed");
    }
}
