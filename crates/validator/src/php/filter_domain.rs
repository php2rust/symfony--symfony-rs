//! `filter_var($s, FILTER_VALIDATE_DOMAIN)` with and without
//! `FILTER_FLAG_HOSTNAME`, which php-value's `filter_var()` does not
//! support. Written from the PHP manual and checked against the answers
//! of PHP 8.4.27 (`scripts/record.sh validator-filter-domain` ->
//! `tests/data/filter_domain.json`):
//!
//! - One trailing dot is ignored. The rest is at most 253 bytes, does not
//!   start with a dot, has no empty label and no label longer than 63
//!   bytes. Any other byte is allowed (`''` passes).
//! - With `FILTER_FLAG_HOSTNAME`, labels are ASCII letters, digits and
//!   `-`, and start and end with a letter or digit. A `-` is allowed just
//!   before the ignored trailing dot (`a.b-.` passes).
//!
//! Upstream: none

/// `false !== filter_var($domain, FILTER_VALIDATE_DOMAIN, $hostname ?
/// FILTER_FLAG_HOSTNAME : 0)`.
pub fn validate_domain(domain: &[u8], hostname: bool) -> bool {
    // PHP reads the byte after the string as NUL
    let at = |i: usize| domain.get(i).copied().unwrap_or(0);

    // Ignore trailing dot
    let end = if domain.last() == Some(&b'.') {
        domain.len() - 1
    } else {
        domain.len()
    };

    // The total length cannot exceed 253 characters (final dot not
    // included)
    if end > 253 {
        return false;
    }

    // First char must be alphanumeric
    if at(0) == b'.' || (hostname && !at(0).is_ascii_alphanumeric()) {
        return false;
    }

    let mut label_length = 1;
    for i in 0..end {
        if at(i) == b'.' {
            // The first and the last character of a label must be
            // alphanumeric
            if at(i + 1) == b'.'
                || (hostname
                    && (!at(i.wrapping_sub(1)).is_ascii_alphanumeric()
                        || !at(i + 1).is_ascii_alphanumeric()))
            {
                return false;
            }
            // Reset label length counter
            label_length = 1;
        } else {
            if label_length > 63
                || (hostname && (at(i) != b'-' || at(i + 1) == 0) && !at(i).is_ascii_alphanumeric())
            {
                return false;
            }
            label_length += 1;
        }
    }
    true
}
