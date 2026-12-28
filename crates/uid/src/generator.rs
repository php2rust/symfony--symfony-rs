//! The generators of new UIDs and the state PHP keeps in static
//! properties between calls: `UuidV1::generate()`,
//! `UuidV4::__construct()`, `UuidV6::generate()`, `UuidV7::generate()`
//! and `Ulid::generate()`, and their `createBoundaries()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/uid UuidV1.php UuidV4.php UuidV6.php UuidV7.php Ulid.php

use std::cell::RefCell;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use sha2::Digest as _;

use crate::abstract_uid::{base_convert, bin2hex, substr, to_crockford, zero_pad};
use crate::binary_util::{self, TIME_OFFSET_INT};
use crate::exception::{Error, Result};
use crate::random;
use crate::uuid::Uuid;

// PHP keeps this state in static properties, one copy per PHP process;
// here each thread is such a process, so that tests that run at the same
// time do not share their sequences.

/// `UuidV4::__construct()` without an argument.
pub fn v4() -> String {
    let mut uuid = bin2hex(&random::bytes(18)).into_bytes();
    for i in [8, 13, 18, 23] {
        uuid[i] = b'-';
    }
    uuid[14] = b'4';
    uuid[19] = match uuid[19] {
        b'0' | b'4' | b'8' | b'c' => b'8',
        b'1' | b'5' | b'9' | b'd' => b'9',
        b'2' | b'6' | b'a' | b'e' => b'a',
        b'3' | b'7' | b'b' | b'f' => b'b',
        other => other,
    };
    String::from_utf8_lossy(&uuid).into_owned()
}

/// The statics of `UuidV1`.
struct V1State {
    /// `$pid`: the process that drew the clock sequences and the node.
    pid: Option<u32>,
    /// `$time`: the timestamp of the last UUID.
    time: i64,
    /// `$clock`: the clock at the last UUID, in ticks of 100 ns.
    clock: i64,
    /// `$seq`, of UUIDs for the current time.
    seq: u32,
    /// `$clockSeq`, of UUIDs for a given time.
    clock_seq: u32,
    node: String,
}

thread_local! {
    static V1: RefCell<V1State> = const { RefCell::new(V1State {
    pid: None,
    time: 0,
    clock: 0,
    seq: 0,
    clock_seq: 0,
    node: String::new(),
}) };
}

impl V1State {
    /// Each process draws its own clock sequences and node, forks included,
    /// so that they never collide. The multicast bit of the node tells that
    /// it is not a MAC address.
    fn draw(&mut self, pid: u32) {
        let seq = || random::int(0, 0x3fff) | 0x8000;
        self.pid = Some(pid);
        self.seq = seq();
        self.clock_seq = loop {
            let candidate = seq();
            if candidate != self.seq {
                break candidate;
            }
        };
        self.node = format!(
            "{:06x}{:06x}",
            random::int(0, 0xff_ffff) | 0x01_0000,
            random::int(0, 0xff_ffff)
        );
    }
}

/// The current time in ticks of 100 ns since 1582-10-15.
pub fn current_tick() -> i64 {
    let (seconds, micros) = random::microtime();
    seconds * 10_000_000 + i64::from(micros) * 10 + TIME_OFFSET_INT
}

/// `UuidV1::generate($time, $node)`.
///
/// # Errors
///
/// `InvalidArgumentException` for a date before 1582-10-15.
pub fn v1(time: Option<&DateTimeImmutable>, node: Option<&Uuid>) -> Result<String> {
    use crate::abstract_uid::AbstractUid as _;

    let tick = time.is_none().then(current_tick);

    V1.with_borrow_mut(|state| {
        // Forking takes much longer than 10 µs, so the process id is checked
        // only when the clock moved further than that since the last call.
        if tick.is_none_or(|tick| (tick - state.clock).abs() > 100) {
            let pid = std::process::id();
            if state.pid != Some(pid) {
                state.draw(pid);
            }
        }

        let (time, seq) = if let Some(time) = time {
            let seq = node.map_or_else(
                || format!("{:04x}", state.clock_seq),
                |node| substr(node.uid(), 19, 4).to_owned(),
            );
            (binary_util::date_time_to_hex(time)?, seq)
        } else {
            // The timestamp moves 100 ns past the previous one when the clock
            // did not move, or when it went backwards
            let tick = tick.unwrap_or_default();
            state.clock = tick;
            state.time = tick.max(state.time + 1);
            (format!("{:016x}", state.time), format!("{:04x}", state.seq))
        };
        let node = node.map_or(state.node.as_str(), |node| &node.uid()[24..]);

        Ok(format!(
            "{}-{}-1{}-{seq}-{node}",
            &time[8..],
            substr(&time, 4, 4),
            substr(&time, 1, 3),
        ))
    })
}

/// `UuidV6::generate($time, $node)`.
///
/// # Errors
///
/// `InvalidArgumentException` for a date before 1582-10-15.
pub fn v6(time: Option<&DateTimeImmutable>, node: Option<&Uuid>) -> Result<String> {
    let v1 = v1(time, node)?;
    Ok(format!(
        "{}{}{}-{}-6{}{}",
        substr(&v1, 15, 3),
        substr(&v1, 9, 4),
        substr(&v1, 0, 1),
        substr(&v1, 1, 4),
        substr(&v1, 5, 3),
        &v1[18..]
    ))
}

/// The lowest and highest `UUIDv6` of a time (now for `None`), for
/// `UuidV6::createBoundaries()`.
///
/// # Errors
///
/// `InvalidArgumentException` for a date before 1582-10-15.
pub fn v6_boundaries(time: Option<&DateTimeImmutable>) -> Result<[String; 2]> {
    let time = match time {
        Some(time) => binary_util::date_time_to_hex(time)?,
        None => format!("{:016x}", current_tick()),
    };
    let time = format!(
        "{}-{}-6{}",
        substr(&time, 1, 8),
        substr(&time, 9, 4),
        substr(&time, 13, 3)
    );
    Ok([
        format!("{time}-8000-000000000000"),
        format!("{time}-bfff-ffffffffffff"),
    ])
}

/// The milliseconds since 1970 of a date, or of now.
fn milliseconds(at: Option<&DateTimeImmutable>) -> Result<i64> {
    let Some(at) = at else {
        let (seconds, micros) = random::microtime();
        return Ok(seconds * 1000 + i64::from(micros / 1000));
    };
    at.format("Uv")
        .parse::<i64>()
        .ok()
        .filter(|&t| t >= 0)
        .ok_or_else(|| Error::invalid_argument("The timestamp must be positive.", None))
}

/// The lowest and highest `UUIDv7` of a millisecond (now for `None`), for
/// `UuidV7::createBoundaries()`.
///
/// # Errors
///
/// `InvalidArgumentException` for a date before 1970.
pub fn v7_boundaries(time: Option<&DateTimeImmutable>) -> Result<[String; 2]> {
    let time = format!("{:012x}", milliseconds(time)?);
    let time = format!("{}-{}", &time[..8], &time[8..]);
    Ok([
        format!("{time}-7000-8000-000000000000"),
        format!("{time}-7fff-bfff-ffffffffffff"),
    ])
}

/// The lowest and highest ULID of a millisecond (now for `None`), for
/// `Ulid::createBoundaries()`.
///
/// # Errors
///
/// `InvalidArgumentException` for a date before 1970.
pub fn ulid_boundaries(time: Option<&DateTimeImmutable>) -> Result<[String; 2]> {
    let time = timestamp_to_base32(milliseconds(time)?);
    Ok([
        format!("{time}0000000000000000"),
        format!("{time}ZZZZZZZZZZZZZZZZ"),
    ])
}

/// `Ulid::timestampToBase32($time)`.
fn timestamp_to_base32(time: i64) -> String {
    to_crockford(&zero_pad(&base_convert(&time.to_string(), 10, 32), 10))
}

/// The statics of `UuidV7`.
#[derive(Default)]
struct V7State {
    time: Option<i64>,
    sub_ms: i64,
    rand: [u64; 2],
    seed: Option<Vec<u8>>,
    seed_parts: Vec<u64>,
    seed_index: usize,
}

thread_local! {
    static V7: RefCell<V7State> = const { RefCell::new(V7State {
    time: None,
    sub_ms: 0,
    rand: [0; 2],
    seed: None,
    seed_parts: Vec::new(),
    seed_index: 0,
}) };
}

/// The check of `$time > '281474976710655'` before `random_bytes()`.
fn check_48_bits(time: i64) -> Result<()> {
    if time > 0xffff_ffff_ffff {
        return Err(Error::invalid_argument(
            "The timestamp must fit in 48 bits.",
            None,
        ));
    }
    Ok(())
}

/// `unpack('L*', $bytes)`: little-endian 32-bit numbers.
fn unpack_l(bytes: &[u8]) -> Vec<u64> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u64::from(u32::from_le_bytes([c[0], c[1], c[2], c[3]])))
        .collect()
}

impl V7State {
    /// The `randomize:` label.
    fn randomize(&mut self, time: i64) -> Result<()> {
        check_48_bits(time)?;
        let bytes = if self.seed.is_some() {
            random::bytes(8)
        } else {
            let seed = random::bytes(16);
            self.seed = Some(seed.clone());
            seed
        };
        let r = unpack_l(&bytes);
        self.rand = [r[0], r[1]];
        self.time = Some(time);
        Ok(())
    }
}

/// The millisecond and sub-millisecond parts of a date (`format('Uu')`);
/// `None` for a date before 1970 (or one this port cannot read).
fn uu(time: &DateTimeImmutable) -> Option<(i64, i64)> {
    let uu: i64 = time.format("Uu").parse().ok()?;
    (uu >= 0).then_some((uu / 1000, uu % 1000))
}

/// `UuidV7::generate($time)`.
///
/// # Errors
///
/// `InvalidArgumentException` for a date before 1970, or one whose
/// milliseconds do not fit in 48 bits.
pub fn v7(at: Option<&DateTimeImmutable>) -> Result<String> {
    let (time, sub_ms) = match at {
        None => {
            let (seconds, micros) = random::microtime();
            (
                seconds * 1000 + i64::from(micros / 1000),
                i64::from(micros % 1000),
            )
        }
        Some(at) => uu(at)
            .ok_or_else(|| Error::invalid_argument("The timestamp must be positive.", None))?,
    };

    V7.with_borrow_mut(|state| v7_next(state, time, sub_ms, at.is_some()))
}

/// `UuidV7::generate()` after the date is read: the next UUID of `state`.
fn v7_next(state: &mut V7State, mut time: i64, mut sub_ms: i64, dated: bool) -> Result<String> {
    let newer = state.time.is_none_or(|last| time > last);
    if newer || (dated && state.time != Some(time)) {
        state.randomize(time)?;
    } else {
        'same: {
            if !dated && sub_ms < state.sub_ms {
                sub_ms = state.sub_ms;
            }
            if state.seed_index == 0 {
                let seed = sha2::Sha512::digest(state.seed.as_deref().unwrap_or_default()).to_vec();
                // $s is 1-based in PHP: index 0 is a placeholder
                let mut s = vec![0];
                s.extend(unpack_l(&seed));
                for k in [1, 4, 7, 10, 13] {
                    let part = (s[k] >> 8 & 0xff_0000)
                        | (s[k + 1] >> 16 & 0xff00)
                        | (s[k + 2] >> 24 & 0xff);
                    s.push(part);
                }
                state.seed = Some(seed);
                state.seed_parts = s;
                state.seed_index = 21;
            }
            let index = state.seed_index;
            state.seed_index -= 1;
            let mut carry = state.rand[1] + 1 + (state.seed_parts[index] & 0xff_ffff);
            state.rand[1] = carry & 0xffff_ffff;
            carry = state.rand[0] + (carry >> 32);
            state.rand[0] = carry & 0xffff_ffff;
            carry >>= 32;

            if carry != 0 && sub_ms <= state.sub_ms {
                std::thread::sleep(std::time::Duration::from_micros(1));
                sub_ms += 1;
                if sub_ms >= 1024 {
                    time = state.time.unwrap_or(time) + 1;
                    state.randomize(time)?;
                    break 'same;
                }
            }
            time = state.time.unwrap_or(time);
        }
    }
    state.sub_ms = sub_ms;

    let r1 = state.rand[0];
    let uuid = format!(
        "{time:012x}-{:04x}-{:04x}-{:04x}{:08x}",
        0x7000 | (sub_ms << 2) | i64::try_from(r1 >> 30).unwrap_or(0),
        0x8000 | (r1 >> 16 & 0x3fff),
        r1 & 0xffff,
        state.rand[1]
    );
    Ok(format!("{}-{}", &uuid[..8], &uuid[8..]))
}

/// The statics of `Ulid`.
#[derive(Default)]
struct UlidState {
    time: Option<i64>,
    rand: [u32; 4],
}

thread_local! {
    static ULID: RefCell<UlidState> = const { RefCell::new(UlidState {
    time: None,
    rand: [0; 4],
}) };
}

impl UlidState {
    /// The `randomize:` label.
    fn randomize(&mut self, time: i64) -> Result<()> {
        check_48_bits(time)?;
        let b = random::bytes(10);
        let n = |i: usize| u32::from(u16::from_be_bytes([b[2 * i], b[2 * i + 1]]));
        let mut r5 = n(4);
        let mut rand = [0; 4];
        for (i, slot) in rand.iter_mut().enumerate() {
            r5 <<= 4;
            *slot = n(i) | (r5 & 0xf_0000);
        }
        self.rand = rand;
        self.time = Some(time);
        Ok(())
    }
}

/// `Ulid::generate($time)`.
///
/// # Errors
///
/// `InvalidArgumentException` for a date before 1970, or one whose
/// milliseconds do not fit in 48 bits.
pub fn ulid(at: Option<&DateTimeImmutable>) -> Result<String> {
    let time = milliseconds(at)?;
    ULID.with_borrow_mut(|state| ulid_next(state, time, at.is_some()))
}

/// `Ulid::generate()` after the date is read: the next ULID of `state`.
fn ulid_next(state: &mut UlidState, time: i64, dated: bool) -> Result<String> {
    let newer = state.time.is_none_or(|last| time > last);
    if newer || (dated && state.time != Some(time)) {
        state.randomize(time)?;
    } else if state.rand == [0xf_ffff; 4] {
        let next = state.time.unwrap_or(time) + 1;
        state.randomize(next)?;
    } else {
        let mut i = 3;
        while i > 0 && state.rand[i] == 0xf_ffff {
            state.rand[i] = 0;
            i -= 1;
        }
        state.rand[i] += 1;
    }
    let time = state.time.unwrap_or(time);

    let part = |n: u32| zero_pad(&base_convert(&n.to_string(), 10, 32), 4);
    let ulid = timestamp_to_base32(time)
        + &to_crockford(&format!(
            "{}{}{}{}",
            part(state.rand[0]),
            part(state.rand[1]),
            part(state.rand[2]),
            part(state.rand[3])
        ));
    Ok(ulid)
}

/// `hex2bin()` of 32 hex digits, for the node checks.
#[cfg(test)]
fn bytes_of(hex: &str) -> Vec<u8> {
    crate::abstract_uid::hex2bin(hex).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v4_has_version_and_variant() {
        let uuid = v4();
        assert_eq!(b'4', uuid.as_bytes()[14]);
        assert!(matches!(uuid.as_bytes()[19], b'8' | b'9' | b'a' | b'b'));
        assert_eq!(16, bytes_of(&uuid.replace('-', "")).len());
    }

    #[test]
    fn ulid_is_monotonic() {
        let a = ulid(None).unwrap_or_default();
        let b = ulid(None).unwrap_or_default();
        assert!(a < b);
    }
}
