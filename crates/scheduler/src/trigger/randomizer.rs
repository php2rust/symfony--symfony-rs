//! `new \Random\Randomizer(new \Random\Engine\Xoshiro256StarStar($seed))`
//! and its `getInt($min, $max)`, as `CronExpressionTrigger` uses them for
//! hashed expressions: a 32-byte seed read as four little-endian words,
//! the xoshiro256** step, and the range reduction of PHP's `getInt()` for
//! ranges of at most 2^32 values (the low 32 bits of a step, masked for a
//! power of two, otherwise rejected above the last whole multiple and
//! reduced modulo the range). Written from the PHP manual and the
//! algorithm's public description (Blackman and Vigna); checked against
//! the values the upstream tests expect.
//!
//! Upstream: none

/// The `Xoshiro256StarStar` engine.
#[derive(Debug, Clone)]
pub struct Xoshiro256StarStar {
    s: [u64; 4],
}

impl Xoshiro256StarStar {
    /// `new Xoshiro256StarStar($seed)` with a 32-byte string seed.
    pub fn from_seed(seed: &[u8; 32]) -> Self {
        let mut s = [0; 4];
        let (chunks, _) = seed.as_chunks::<8>();
        for (word, chunk) in s.iter_mut().zip(chunks) {
            *word = u64::from_le_bytes(*chunk);
        }
        Self { s }
    }

    /// One step: the next 64 bits.
    pub fn generate(&mut self) -> u64 {
        let s = &mut self.s;
        let result = s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        result
    }

    /// `$randomizer->getInt($min, $max)` for `max - min < 2^32`.
    pub fn get_int(&mut self, min: i64, max: i64) -> i64 {
        let umax = max.wrapping_sub(min).cast_unsigned();
        // The low 32 bits of each step.
        let draw = |engine: &mut Self| {
            u32::try_from(engine.generate() & u64::from(u32::MAX)).unwrap_or(u32::MAX)
        };
        let mut result = draw(self);
        let Ok(umax) = u32::try_from(umax) else {
            return min;
        };
        if umax == u32::MAX {
            return min.wrapping_add(i64::from(result));
        }
        let range = umax + 1;
        if range.is_power_of_two() {
            return min.wrapping_add(i64::from(result & (range - 1)));
        }
        let limit = u32::MAX - (u32::MAX % range) - 1;
        while result > limit {
            result = draw(self);
        }
        min.wrapping_add(i64::from(result % range))
    }
}
