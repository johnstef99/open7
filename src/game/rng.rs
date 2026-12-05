use rand::Rng as _;

pub trait Rng {
    fn next_int(&mut self, bound: usize) -> usize;
}

/// Production randomness from the OS-seeded cryptographic thread RNG.
#[derive(Default)]
pub struct SecureRng;

impl Rng for SecureRng {
    fn next_int(&mut self, bound: usize) -> usize {
        rand::rng().random_range(0..bound)
    }
}

/// Deterministic mulberry32 generator for tests and replays.
pub struct SeededRng(u32);

impl SeededRng {
    pub fn new(seed: u32) -> Self {
        SeededRng(if seed == 0 { 0x9e37_79b9 } else { seed })
    }
}

impl Rng for SeededRng {
    fn next_int(&mut self, bound: usize) -> usize {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        let x = f64::from(t ^ (t >> 14)) / 4_294_967_296.0;

        (x * bound as f64) as usize
    }
}

pub fn shuffle<T>(items: &mut [T], rng: &mut dyn Rng) {
    for i in (1..items.len()).rev() {
        let j = rng.next_int(i + 1);
        items.swap(i, j);
    }
}
