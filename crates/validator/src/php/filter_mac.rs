//! Port of PHP's `filter_var($mac, FILTER_VALIDATE_MAC)` without the
//! `separator` option (ext/filter `php_filter_validate_mac()`). php-value's
//! `filter_var()` does not have this filter yet.
//!
//! Upstream: none

/// `false !== filter_var($mac, FILTER_VALIDATE_MAC)`: six groups of two
/// hex digits split by `:` or `-`, or three groups of four hex digits split
/// by `.`. The input is not trimmed.
pub fn validate_mac(mac: &[u8]) -> bool {
    let (tokens, length, separator) = match mac.len() {
        14 => (3, 4, b'.'),
        17 if mac[2] == b'-' => (6, 2, b'-'),
        17 if mac[2] == b':' => (6, 2, b':'),
        _ => return false,
    };

    (0..tokens).all(|i| {
        let offset = i * (length + 1);
        (i == tokens - 1 || mac[offset + length] == separator)
            && mac[offset..offset + length]
                .iter()
                .all(u8::is_ascii_hexdigit)
    })
}
