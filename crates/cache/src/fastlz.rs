//! `FastLZ`, the compression ext-memcached uses by default
//! (`memcached.compression_type=fastlz`): the format and match finder of
//! `FastLZ` 0.1 (Ariya Hidayat, MIT licence), which the extension bundles.
//! Level 1 below 64 KiB, level 2 from there, as `fastlz_compress()`
//! chooses. The bytes are checked against values PHP 8.4.27 with
//! php-memcached 3.4.0 stored (`tests/data/memcached.json`).
//!
//! Upstream: none

/// Literal runs: at most 32 bytes.
const MAX_COPY: usize = 32;
/// Level 1 matches: at most 264 bytes.
const MAX_LEN: usize = 264;
const HASH_LOG: u32 = 13;
const HASH_SIZE: usize = 1 << HASH_LOG;
const HASH_MASK: u32 = (1 << HASH_LOG) - 1;

/// The low byte of a count or distance.
const fn byte(value: usize) -> u8 {
    value.to_le_bytes()[0]
}

/// `FASTLZ_READU16`: little-endian.
fn read_u16(data: &[u8], at: usize) -> u32 {
    u32::from(data[at]) | (u32::from(data[at + 1]) << 8)
}

/// `HASH_FUNCTION(v, p)`.
fn hash(data: &[u8], at: usize) -> usize {
    let v = read_u16(data, at);
    let v = v ^ read_u16(data, at + 1) ^ (v >> (16 - HASH_LOG));
    (v & HASH_MASK) as usize
}

/// `fastlz_compress()`: level 1 below 65,536 bytes, level 2 from there.
pub fn compress(input: &[u8]) -> Vec<u8> {
    compress_level(input, if input.len() < 65_536 { 1 } else { 2 })
}

/// `fastlz_compress_level()`.
#[expect(
    clippy::too_many_lines,
    reason = "one loop of FastLZ's compressor, kept whole to match its output"
)]
pub fn compress_level(input: &[u8], level: u8) -> Vec<u8> {
    let length = input.len();
    let mut op: Vec<u8> = Vec::with_capacity(length + length / 16 + 8);
    if length < 4 {
        if length > 0 {
            op.push(byte(length - 1));
            op.extend_from_slice(input);
        }
        return op;
    }
    let (max_distance, max_far) = if level == 2 {
        (8191_usize, 65_535 + 8191 - 1)
    } else {
        (8192_usize, 8192)
    };
    let ip_bound = length - 2;
    let ip_limit = length.saturating_sub(12);
    let mut htab = vec![0_usize; HASH_SIZE];
    let mut ip = 0;
    let mut copy: usize = 2;
    op.push(byte(MAX_COPY - 1));
    op.push(input[0]);
    op.push(input[1]);
    ip += 2;

    while ip < ip_limit {
        let anchor = ip;
        let mut len: usize = 3;
        let mut distance;
        let mut reference;
        let matched = 'find: {
            if level == 2
                && input[ip] == input[ip - 1]
                && read_u16(input, ip - 1) == read_u16(input, ip + 1)
            {
                distance = 1;
                reference = anchor - 1 + 3;
                break 'find true;
            }
            let hval = hash(input, ip);
            reference = htab[hval];
            distance = anchor - reference;
            htab[hval] = anchor;
            if distance == 0 || distance >= max_far {
                break 'find false;
            }
            for _ in 0..3 {
                let same = input[reference] == input[ip];
                reference += 1;
                ip += 1;
                if !same {
                    break 'find false;
                }
            }
            if level == 2 && distance >= max_distance {
                for _ in 0..2 {
                    let same = input[ip] == input[reference];
                    ip += 1;
                    reference += 1;
                    if !same {
                        break 'find false;
                    }
                }
                len += 2;
            }
            true
        };

        if !matched {
            op.push(input[anchor]);
            ip = anchor + 1;
            copy += 1;
            if copy == MAX_COPY {
                copy = 0;
                op.push(byte(MAX_COPY - 1));
            }
            continue;
        }

        ip = anchor + len;
        distance -= 1;
        if distance == 0 {
            // A run of one byte.
            let x = input[ip - 1];
            while ip < ip_bound {
                let same = input[reference] == x;
                reference += 1;
                if !same {
                    break;
                }
                ip += 1;
            }
        } else {
            let mut stop = false;
            for _ in 0..8 {
                let same = input[reference] == input[ip];
                reference += 1;
                ip += 1;
                if !same {
                    stop = true;
                    break;
                }
            }
            if !stop {
                while ip < ip_bound {
                    let same = input[reference] == input[ip];
                    reference += 1;
                    ip += 1;
                    if !same {
                        break;
                    }
                }
            }
        }

        // The pending literal run gets its count, or its count byte goes.
        if copy > 0 {
            let at = op.len() - copy - 1;
            op[at] = byte(copy - 1);
        } else {
            op.pop();
        }
        copy = 0;

        ip -= 3;
        let mut len = ip - anchor;
        if level == 2 {
            if distance < max_distance {
                if len < 7 {
                    op.push(byte((len << 5) + (distance >> 8)));
                } else {
                    op.push(byte((7 << 5) + (distance >> 8)));
                    len -= 7;
                    while len >= 255 {
                        op.push(255);
                        len -= 255;
                    }
                    op.push(byte(len));
                }
                op.push(byte(distance & 255));
            } else {
                let far = distance - max_distance;
                if len < 7 {
                    op.push(byte((len << 5) + 31));
                } else {
                    op.push(byte((7 << 5) + 31));
                    len -= 7;
                    while len >= 255 {
                        op.push(255);
                        len -= 255;
                    }
                    op.push(byte(len));
                }
                op.push(255);
                op.push(byte(far >> 8));
                op.push(byte(far & 255));
            }
        } else {
            while len > MAX_LEN - 2 {
                op.push(byte((7 << 5) + (distance >> 8)));
                op.push(byte(MAX_LEN - 2 - 7 - 2));
                op.push(byte(distance & 255));
                len -= MAX_LEN - 2;
            }
            if len < 7 {
                op.push(byte((len << 5) + (distance >> 8)));
            } else {
                op.push(byte((7 << 5) + (distance >> 8)));
                op.push(byte(len - 7));
            }
            op.push(byte(distance & 255));
        }

        // The hash at the match's end.
        htab[hash(input, ip)] = ip;
        ip += 1;
        htab[hash(input, ip)] = ip;
        ip += 1;

        op.push(byte(MAX_COPY - 1));
    }

    // What is left, as literals.
    while ip <= ip_bound + 1 {
        op.push(input[ip]);
        ip += 1;
        copy += 1;
        if copy == MAX_COPY {
            copy = 0;
            op.push(byte(MAX_COPY - 1));
        }
    }
    if copy > 0 {
        let at = op.len() - copy - 1;
        op[at] = byte(copy - 1);
    } else {
        op.pop();
    }
    if level == 2 {
        op[0] |= 1 << 5;
    }
    op
}

/// `fastlz_decompress()`: the level is in the first byte. `None` when the
/// data is not `FastLZ` or does not give `max_out` bytes at most.
pub fn decompress(input: &[u8], max_out: usize) -> Option<Vec<u8>> {
    let Some(&first) = input.first() else {
        return Some(Vec::new());
    };
    let level = (first >> 5) + 1;
    if level > 2 {
        return None;
    }
    let mut out: Vec<u8> = Vec::with_capacity(max_out);
    let mut ip = 1;
    let mut ctrl = usize::from(first & 31);
    loop {
        if ctrl >= 32 {
            let mut len = (ctrl >> 5) - 1;
            let ofs = (ctrl & 31) << 8;
            let distance;
            if level == 1 {
                if len == 6 {
                    len += usize::from(*input.get(ip)?);
                    ip += 1;
                }
                distance = ofs + usize::from(*input.get(ip)?) + 1;
                ip += 1;
            } else {
                if len == 6 {
                    loop {
                        let code = *input.get(ip)?;
                        ip += 1;
                        len += usize::from(code);
                        if code != 255 {
                            break;
                        }
                    }
                }
                let code = *input.get(ip)?;
                ip += 1;
                if code == 255 && ofs == 31 << 8 {
                    let far =
                        (usize::from(*input.get(ip)?) << 8) | usize::from(*input.get(ip + 1)?);
                    ip += 2;
                    distance = far + 8191 + 1;
                } else {
                    distance = ofs + usize::from(code) + 1;
                }
            }
            let start = out.len().checked_sub(distance)?;
            if out.len() + len + 3 > max_out {
                return None;
            }
            for i in 0..len + 3 {
                out.push(out[start + i]);
            }
        } else {
            let count = ctrl + 1;
            let literal = input.get(ip..ip + count)?;
            if out.len() + count > max_out {
                return None;
            }
            out.extend_from_slice(literal);
            ip += count;
        }
        if ip >= input.len() {
            break;
        }
        ctrl = usize::from(input[ip]);
        ip += 1;
    }
    Some(out)
}
