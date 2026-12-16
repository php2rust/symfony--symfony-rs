//! PHP's default random engine as `shuffle()` draws from it: the
//! Mersenne Twister MT19937 (Matsumoto and Nishimura's published
//! algorithm: 624 words, `init_genrand()` seeding, tempering), seeded by
//! `mt_srand()`/`srand()`. Written from the algorithm's paper and the PHP
//! manual, and checked against PHP 8.4.27's answers (probed in the
//! `php:8.4.27-cli-bookworm` image); no PHP source code.
//!
//! What was observed:
//!
//! - `mt_rand()` is the tempered 32-bit word shifted right by one bit
//!   (seed 2 gives 936291924, then 397460743).
//! - `shuffle()` walks the list from the end: for each position `n`
//!   from the last down to 1 it swaps `n` with a draw in `[0, n]`. A draw
//!   in `[0, max]` is the 32-bit word masked when `max + 1` is a power of
//!   two, else the word modulo `max + 1`, drawing again while the word
//!   lies in the uneven tail above the last whole multiple.
//! - Without a seed, the engine seeds itself at random.
//!
//! The state is per thread, as each PHP request has its own.
//!
//! Upstream: none

use std::cell::RefCell;
use std::hash::{BuildHasher, Hasher};

const N: usize = 624;
const M: usize = 397;

struct Mt {
    state: [u32; N],
    next: usize,
}

impl Mt {
    fn seeded(seed: u32) -> Self {
        let mut state = [0_u32; N];
        state[0] = seed;
        for i in 1..N {
            let previous = state[i - 1];
            // `i` < 624 always fits in a u32
            let index = u32::try_from(i).unwrap_or_default();
            state[i] = 1_812_433_253_u32
                .wrapping_mul(previous ^ (previous >> 30))
                .wrapping_add(index);
        }
        let mut mt = Self { state, next: N };
        mt.reload();
        mt
    }

    fn reload(&mut self) {
        for i in 0..N {
            let upper = self.state[i] & 0x8000_0000;
            let lower = self.state[(i + 1) % N] & 0x7fff_ffff;
            let mixed = upper | lower;
            let mut value = self.state[(i + M) % N] ^ (mixed >> 1);
            if mixed & 1 != 0 {
                value ^= 0x9908_b0df;
            }
            self.state[i] = value;
        }
        self.next = 0;
    }

    /// The next tempered 32-bit word.
    fn generate(&mut self) -> u32 {
        if self.next >= N {
            self.reload();
        }
        let mut y = self.state[self.next];
        self.next += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^ (y >> 18)
    }

    /// A draw in `[0, max]`.
    fn range(&mut self, max: u32) -> u32 {
        let result = self.generate();
        if max == u32::MAX {
            return result;
        }
        let size = max + 1;
        if size.is_power_of_two() {
            return result & (size - 1);
        }
        let limit = u32::MAX - (u32::MAX % size) - 1;
        let mut result = result;
        while result > limit {
            result = self.generate();
        }
        result % size
    }
}

thread_local! {
    static ENGINE: RefCell<Option<Mt>> = const { RefCell::new(None) };
}

/// Runs `f` on this thread's engine, seeding it at random first when
/// nothing seeded it.
fn with_engine<T>(f: impl FnOnce(&mut Mt) -> T) -> T {
    ENGINE.with(|engine| {
        let mut engine = engine.borrow_mut();
        let mt = engine.get_or_insert_with(|| {
            let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
            hasher.write_u8(0);
            // the low 32 bits of a random hash
            Mt::seeded(u32::try_from(hasher.finish() & 0xffff_ffff).unwrap_or_default())
        });
        f(mt)
    })
}

/// `mt_srand($seed)` (and `srand($seed)`, its alias): PHP takes the low
/// 32 bits of the seed.
pub fn mt_srand(seed: i64) {
    let seed = u32::try_from(seed & 0xffff_ffff).unwrap_or_default();
    ENGINE.with(|engine| *engine.borrow_mut() = Some(Mt::seeded(seed)));
}

/// `mt_rand()`.
pub fn mt_rand() -> i64 {
    i64::from(with_engine(Mt::generate) >> 1)
}

/// `shuffle()`'s swaps on `values`.
pub(crate) fn shuffle<T>(values: &mut [T]) {
    with_engine(|mt| {
        for n in (1..values.len()).rev() {
            let max = u32::try_from(n).unwrap_or(u32::MAX);
            let j = usize::try_from(mt.range(max)).unwrap_or_default();
            values.swap(n, j);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{mt_rand, mt_srand, shuffle};

    /// PHP 8.4.27: `mt_srand($seed); mt_rand(); mt_rand();`.
    #[test]
    fn mt_rand_matches_php() {
        for (seed, first, second) in [
            (1, 895_547_922, 2_141_438_069),
            (2, 936_291_924, 397_460_743),
            (42, 804_318_771, 1_710_563_033),
        ] {
            mt_srand(seed);
            assert_eq!((first, second), (mt_rand(), mt_rand()), "seed {seed}");
        }
    }

    /// PHP 8.4.27: `srand($seed); shuffle($list);`.
    #[test]
    fn shuffle_matches_php() {
        for (seed, list, expected) in [
            (1, 10, vec![0, 8, 2, 7, 6, 1, 3, 4, 9, 5]),
            (1, 7, vec![3, 2, 1, 6, 4, 5, 0]),
            (2, 10, vec![3, 0, 1, 7, 4, 9, 2, 5, 6, 8]),
            (2, 7, vec![5, 4, 6, 0, 1, 3, 2]),
            (42, 10, vec![1, 3, 9, 7, 6, 0, 8, 4, 5, 2]),
            (42, 7, vec![3, 4, 0, 2, 6, 5, 1]),
        ] {
            mt_srand(seed);
            let mut values: Vec<i32> = (0..list).collect();
            shuffle(&mut values);
            assert_eq!(expected, values, "seed {seed}, {list} values");
        }
    }
}
