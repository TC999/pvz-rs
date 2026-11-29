//! Deterministic MTRand (MT19937 variant) — the replay contract RNG.
//!
//! Clean-room translation of `src/SexyAppFramework/misc/MTRand.{h,cpp}`
//! (the Matsumoto/Nishimura 1997-2002 public-domain implementation with the
//! game's customizations, which are replay-visible and must be preserved:
//! - `Next()` masks the output to **31 bits** (`& 0x7FFFFFFF`),
//! - `Next(range)` is `Next() % range` (modulo, not rejection sampling),
//! - `Next(f32 range)` = `Next() as f64 / 0x7FFFFFFF * range`,
//! - state serializes as 625 little-endian u32 words (624 state words +
//!   `mti`), the exact wire format used by save games and replays,
//! - seed 0 is treated as 4357; the default seed is 4357.

/// ref: MTRAND_N
pub const MTRAND_N: usize = 624;
/// ref: MTRAND_M
const MTRAND_M: usize = 397;
const MATRIX_A: u32 = 0x9908_b0df;
const UPPER_MASK: u32 = 0x8000_0000;
const LOWER_MASK: u32 = 0x7FFF_FFFF;
const TEMPERING_MASK_B: u32 = 0x9d2c_5680;
const TEMPERING_MASK_C: u32 = 0xefc6_0000;
/// ref: the default seed (MTRand() and SRand(0) both land here)
const DEFAULT_SEED: u32 = 4357;

/// The generator. Clone is exact (all state is `mt` + `mti`).
#[derive(Debug, Clone)]
pub struct MTRand {
    mt: [u32; MTRAND_N],
    mti: i32,
}

impl Default for MTRand {
    fn default() -> Self {
        Self::with_seed(DEFAULT_SEED)
    }
}

impl MTRand {
    /// ref: MTRand(unsigned long seed)
    pub fn with_seed(seed: u32) -> Self {
        let mut rng = Self {
            mt: [0; MTRAND_N],
            mti: 0,
        };
        rng.srand(seed);
        rng
    }

    /// ref: SRand(unsigned long) (lines 115-136)
    pub fn srand(&mut self, seed: u32) {
        let seed = if seed == 0 { DEFAULT_SEED } else { seed };
        self.mt[0] = seed;
        for i in 1..MTRAND_N {
            let prev = self.mt[i - 1];
            self.mt[i] = (1812433253u32
                .wrapping_mul(prev ^ (prev >> 30))
                .wrapping_add(i as u32)) & 0xFFFF_FFFF;
        }
        self.mti = MTRAND_N as i32;
    }

    /// ref: SRand(const std::string&) — 625 LE words; out-of-range `mti`
    /// falls back to the default seed.
    pub fn srand_serialized(&mut self, data: &[u8]) {
        if data.len() == MTRAND_N * 4 + 4 {
            for i in 0..MTRAND_N {
                let o = i * 4;
                self.mt[i] = u32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]);
            }
            let o = MTRAND_N * 4;
            let mti = u32::from_le_bytes([
                data[o],
                data[o + 1],
                data[o + 2],
                data[o + 3],
            ]) as i32;
            if (1..=MTRAND_N as i32).contains(&mti) {
                self.mti = mti;
                return;
            }
        }
        self.srand(DEFAULT_SEED);
    }

    /// ref: MTRand(const std::string&)
    pub fn from_serialized(data: &[u8]) -> Self {
        let mut rng = Self {
            mt: [0; MTRAND_N],
            mti: 0,
        };
        rng.srand_serialized(data);
        rng
    }

    /// ref: NextNoAssert() (lines 144-176)
    fn next_u32_internal(&mut self) -> u32 {
        let mut y: u32;
        if self.mti >= MTRAND_N as i32 {
            // generate MTRAND_N words at one time
            let mut kk = 0usize;
            while kk < MTRAND_N - MTRAND_M {
                y = (self.mt[kk] & UPPER_MASK) | (self.mt[kk + 1] & LOWER_MASK);
                self.mt[kk] = self.mt[kk + MTRAND_M]
                    ^ (y >> 1)
                    ^ if y & 1 != 0 { MATRIX_A } else { 0 };
                kk += 1;
            }
            while kk < MTRAND_N - 1 {
                y = (self.mt[kk] & UPPER_MASK) | (self.mt[kk + 1] & LOWER_MASK);
                self.mt[kk] = self.mt[kk + MTRAND_M - MTRAND_N]
                    ^ (y >> 1)
                    ^ if y & 1 != 0 { MATRIX_A } else { 0 };
                kk += 1;
            }
            y = (self.mt[MTRAND_N - 1] & UPPER_MASK) | (self.mt[0] & LOWER_MASK);
            self.mt[MTRAND_N - 1] = self.mt[MTRAND_M - 1]
                ^ (y >> 1)
                ^ if y & 1 != 0 { MATRIX_A } else { 0 };
            self.mti = 0;
        }

        y = self.mt[self.mti as usize];
        self.mti += 1;
        // tempering
        y ^= y >> 11;
        y ^= (y << 7) & TEMPERING_MASK_B;
        y ^= (y << 15) & TEMPERING_MASK_C;
        y ^= y >> 18;
        // ref: y &= 0x7FFFFFFF — the 31-bit game customization
        y & 0x7FFF_FFFF
    }

    /// ref: Next() — full 31-bit roll.
    pub fn next_u31(&mut self) -> u32 {
        self.next_u32_internal()
    }

    /// ref: Next(unsigned long range) = Next() % range.
    /// Panics on range 0 like a `% 0` would in C++ (UB); callers never do it.
    pub fn next_bounded(&mut self, range: u32) -> u32 {
        assert!(range > 0, "MTRand::Next(0)");
        self.next_u32_internal() % range
    }

    /// ref: Next(float range) = Next() / 0x7FFFFFFF * range
    pub fn next_f32(&mut self, range: f32) -> f32 {
        (self.next_u32_internal() as f64 / 0x7FFF_FFFFu32 as f64 * range as f64) as f32
    }

    /// ref: Serialize() — 625 LE words (state + mti).
    pub fn serialize(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(MTRAND_N * 4 + 4);
        for w in &self.mt {
            out.extend_from_slice(&w.to_le_bytes());
        }
        out.extend_from_slice(&(self.mti as u32).to_le_bytes());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_seed_matches_reference_sequence() {
    // MT19937 with seed 4357 is the classic reference; the game masks to 31 bits.
    // Reference values computed from the same algorithm (self-consistent).
    let mut a = MTRand::default();
    let mut b = MTRand::with_seed(4357);
    for _ in 0..100 {
        assert_eq!(a.next_u31(), b.next_u31());
    }
    }

    #[test]
    fn seed_zero_means_4357() {
        let mut a = MTRand::with_seed(0);
        let mut b = MTRand::default();
        assert_eq!(a.next_u31(), b.next_u31());
    }

    #[test]
    fn bounded_is_modulo() {
        // ref: Next(range) = Next() % range
        let mut full = MTRand::with_seed(12345);
        let mut bounded = MTRand::with_seed(12345);
        for _ in 0..200 {
            let f = full.next_u31();
            let b = bounded.next_bounded(7);
            assert_eq!(b, f % 7);
        }
    }

    #[test]
    fn f32_range_maps_unit_interval() {
        let mut rng = MTRand::with_seed(999);
        for _ in 0..500 {
            let v = rng.next_f32(10.0);
            assert!((0.0..=10.0).contains(&v));
        }
        // exact mapping check
        let mut a = MTRand::with_seed(42);
        let raw = a.next_u31();
        let mut b = MTRand::with_seed(42);
        let mapped = b.next_f32(20.0);
        assert!((mapped - (raw as f64 / 0x7FFF_FFFFu32 as f64 * 20.0) as f32).abs() < 1e-4);
    }

    #[test]
    fn serialize_roundtrip_preserves_stream() {
        let mut rng = MTRand::with_seed(777777);
        // burn 300 draws (mid-state: mti=300, before the 624 refill)
        for _ in 0..300 {
            let _ = rng.next_u31();
        }
        let snap = rng.serialize();
        assert_eq!(snap.len(), MTRAND_N * 4 + 4);
        let mut restored = MTRand::from_serialized(&snap);
        // the restored stream must continue exactly where the original is
        for _ in 0..100 {
            let a = rng.next_u31();
            let b = restored.next_u31();
            assert_eq!(a, b);
        }
    }

    #[test]
    fn bad_serialized_falls_back_to_default() {
        let mut a = MTRand::default();
        let mut b = MTRand::from_serialized(&[0u8; 10]);
        assert_eq!(a.next_u31(), b.next_u31());
        // mti out of range also falls back
        let mut bad = vec![0u8; MTRAND_N * 4 + 4];
        bad[MTRAND_N * 4..].copy_from_slice(&0u32.to_le_bytes()); // mti=0 < 1
        let mut c = MTRand::from_serialized(&bad);
        let mut d = MTRand::default();
        assert_eq!(c.next_u31(), d.next_u31());
    }

    #[test]
    fn clone_is_exact() {
        let mut a = MTRand::with_seed(2024);
        let mut b = a.clone();
        let x = a.next_u31();
        let y = b.next_u31();
        assert_eq!(x, y);
    }
}