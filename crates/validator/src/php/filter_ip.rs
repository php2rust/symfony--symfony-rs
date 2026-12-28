//! `filter_var($ip, FILTER_VALIDATE_IP, $flags)` with the family flags and
//! `FILTER_FLAG_NO_PRIV_RANGE` / `FILTER_FLAG_NO_RES_RANGE`, which
//! php-value's `filter_var()` does not support. The same ranges as
//! symfony-http-client's `internal::filter_ip`; both can move to
//! php-value.
//!
//! With `FILTER_FLAG_NO_RES_RANGE`, PHP 8.4 also rejects every IPv6
//! address written with a dotted IPv4 part (`::123.45.67.178`), whatever
//! its range.
//!
//! The ranges are the ones PHP 8.4 rejects, recorded with
//! `scripts/record.sh validator-filter-ip` (`tests/data/filter_ip.json`).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::filter::{
    FILTER_FLAG_IPV4, FILTER_FLAG_IPV6, FILTER_FLAG_NO_PRIV_RANGE, FILTER_FLAG_NO_RES_RANGE,
};
use php2rs_compatibility_tools::value::net;

/// IPv4 ranges of `FILTER_FLAG_NO_PRIV_RANGE`, as (address, prefix bits).
const PRIVATE_V4: [([u8; 4], u32); 3] = [
    ([10, 0, 0, 0], 8),
    ([172, 16, 0, 0], 12),
    ([192, 168, 0, 0], 16),
];
/// IPv4 ranges of `FILTER_FLAG_NO_RES_RANGE`.
const RESERVED_V4: [([u8; 4], u32); 4] = [
    ([0, 0, 0, 0], 8),
    ([127, 0, 0, 0], 8),
    ([169, 254, 0, 0], 16),
    ([240, 0, 0, 0], 4),
];
/// IPv6 ranges of `FILTER_FLAG_NO_PRIV_RANGE`.
const PRIVATE_V6: [(u128, u32); 1] = [(0xfc00 << 112, 7)];
/// IPv6 ranges of `FILTER_FLAG_NO_RES_RANGE`.
const RESERVED_V6: [(u128, u32); 4] = [(0, 128), (1, 128), (0xffff << 32, 96), (0xfe80 << 112, 10)];

/// `false !== filter_var($ip, FILTER_VALIDATE_IP, $flags)`.
pub fn validate_ip(ip: &[u8], flags: i64) -> bool {
    let v4 = 0 != flags & FILTER_FLAG_IPV4;
    let v6 = 0 != flags & FILTER_FLAG_IPV6;
    if !net::validate_ip(ip, v4, v6) {
        return false;
    }
    let Ok(Some(packed)) = net::inet_pton(ip) else {
        return false;
    };
    let no_private = 0 != flags & FILTER_FLAG_NO_PRIV_RANGE;
    let no_reserved = 0 != flags & FILTER_FLAG_NO_RES_RANGE;
    if no_reserved && ip.contains(&b':') && ip.contains(&b'.') {
        return false;
    }

    let (address, width, private, reserved) =
        if let Ok(bytes) = <[u8; 4]>::try_from(packed.as_slice()) {
            let to = |ranges: &[([u8; 4], u32)]| -> Vec<(u128, u32)> {
                ranges
                    .iter()
                    .map(|&(base, bits)| (u128::from(u32::from_be_bytes(base)), bits))
                    .collect()
            };
            (
                u128::from(u32::from_be_bytes(bytes)),
                32,
                to(&PRIVATE_V4),
                to(&RESERVED_V4),
            )
        } else if let Ok(bytes) = <[u8; 16]>::try_from(packed.as_slice()) {
            (
                u128::from_be_bytes(bytes),
                128,
                PRIVATE_V6.to_vec(),
                RESERVED_V6.to_vec(),
            )
        } else {
            return false;
        };

    let matches = |ranges: &[(u128, u32)]| {
        ranges.iter().any(|&(base, bits)| {
            let shift = width - bits;
            address.checked_shr(shift).unwrap_or(0) == base.checked_shr(shift).unwrap_or(0)
        })
    };
    !(no_private && matches(&private) || no_reserved && matches(&reserved))
}
