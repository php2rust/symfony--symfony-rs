//! A binary `OpenPGP` key (RFC 9580, section 4.2). libmagic has rules for it
//! that follow the lengths of the packets, which `pure-magic` does not do.
//!
//! Upstream: none

const PUBLIC_KEY: u8 = 6;
const SECRET_KEY: u8 = 5;
/// The packets that follow a key: signature, secret subkey, user id, public
/// subkey, user attribute.
const PARTS_OF_A_KEY: [u8; 5] = [2, 7, 13, 14, 17];

/// Whether the bytes start with a key and two other packets of a
/// certificate, and more bytes follow.
pub(super) fn is_key(bytes: &[u8]) -> bool {
    after_key(bytes).is_some_and(|rest| !rest.is_empty())
}

fn after_key(bytes: &[u8]) -> Option<&[u8]> {
    let (tag, key, mut rest) = packet(bytes)?;
    let version = key.first()?;
    if ![PUBLIC_KEY, SECRET_KEY].contains(&tag) || !(2..8).contains(version) {
        return None;
    }
    for _ in 0..2 {
        let (tag, _, next) = packet(rest)?;
        PARTS_OF_A_KEY.contains(&tag).then_some(())?;
        rest = next;
    }
    Some(rest)
}

/// The tag and the content of the first packet, and what follows it.
fn packet(bytes: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&header, rest) = bytes.split_first()?;
    let number = |bytes: &[u8]| {
        bytes
            .iter()
            .fold(0_usize, |number, byte| number << 8 | usize::from(*byte))
    };
    let (tag, length, rest) = match header {
        0xc0.. => {
            let (&first, rest) = rest.split_first()?;
            let (length, rest) = match first {
                0..192 => (usize::from(first), rest),
                192..224 => {
                    let (&second, rest) = rest.split_first()?;
                    let length = (usize::from(first) - 192) << 8;
                    (length + usize::from(second) + 192, rest)
                }
                255 => {
                    let (length, rest) = rest.split_at_checked(4)?;
                    (number(length), rest)
                }
                _ => return None,
            };
            (header & 0x3f, length, rest)
        }
        0x80..0xc0 => {
            let size = match header & 3 {
                0 => 1,
                1 => 2,
                2 => 4,
                _ => return None,
            };
            let (length, rest) = rest.split_at_checked(size)?;
            (header >> 2 & 0xf, number(length), rest)
        }
        _ => return None,
    };
    let (content, rest) = rest.split_at_checked(length)?;
    Some((tag, content, rest))
}
