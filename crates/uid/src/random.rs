//! PHP's `random_bytes()`, `random_int()` and `microtime(false)` for the
//! generators: the OS CSPRNG (`getrandom`) and the system clock (or the
//! clock a test mocks with `php2rs_compatibility_tools::value::clock`).
//!
//! Upstream: none

use std::time::{SystemTime, UNIX_EPOCH};

/// `random_bytes($length)`.
///
/// # Panics
///
/// When the OS has no random source, as PHP's `Random\RandomException`
/// stops the script.
pub fn bytes(length: usize) -> Vec<u8> {
    let mut out = vec![0; length];
    #[expect(
        clippy::expect_used,
        reason = "PHP throws Random\\RandomException when the OS has no CSPRNG; nothing can go on"
    )]
    getrandom::fill(&mut out).expect("the OS random source");
    out
}

/// `random_int($min, $max)`, uniform, for `0 <= min <= max <= u32::MAX`.
pub fn int(min: u32, max: u32) -> u32 {
    let span = u64::from(max - min) + 1;
    // the largest multiple of span below 2^32: draws above it are redrawn
    let limit = (1_u64 << 32) - (1_u64 << 32) % span;
    loop {
        let b = bytes(4);
        let draw = u64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        if draw < limit {
            return min + u32::try_from(draw % span).unwrap_or(0);
        }
    }
}

/// `microtime(false)` as (seconds, microseconds).
pub fn microtime() -> (i64, u32) {
    if php2rs_compatibility_tools::value::clock::is_mocked() {
        let now = php2rs_compatibility_tools::value::clock::microtime();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the mocked clock is a float of seconds, as ClockMock's"
        )]
        let (seconds, micros) = (
            now.floor() as i64,
            ((now - now.floor()) * 1_000_000.0).round() as u32,
        );
        return (seconds, micros.min(999_999));
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or((0, 0), |elapsed| {
            (
                i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX),
                elapsed.subsec_micros(),
            )
        })
}
