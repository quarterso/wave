//! Maps for numbers of our own making. The standard ones guard against keys picked by an attacker, which costs most of
//! the time here, where a part has millions of corners.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

#[derive(Default, Clone, Copy)]
pub struct Mix(u64);

impl Hasher for Mix {
    fn finish(&self) -> u64 {
        // The high bits are the well mixed ones, and a map looks at the low ones too.
        self.0 ^ (self.0 >> 32)
    }
    fn write(&mut self, b: &[u8]) {
        b.iter().for_each(|x| self.write_u64(*x as u64));
    }
    fn write_u32(&mut self, x: u32) {
        self.write_u64(x as u64);
    }
    fn write_usize(&mut self, x: usize) {
        self.write_u64(x as u64);
    }
    fn write_u64(&mut self, x: u64) {
        self.0 = (self.0.rotate_left(23) ^ x).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

pub type Map<K, V> = HashMap<K, V, BuildHasherDefault<Mix>>;
pub type Set<K> = HashSet<K, BuildHasherDefault<Mix>>;

pub fn map<K, V>(room: usize) -> Map<K, V> {
    Map::with_capacity_and_hasher(room, Default::default())
}
