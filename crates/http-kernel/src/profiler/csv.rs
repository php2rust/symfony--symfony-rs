//! PHP's `str_getcsv()` and `fputcsv()` with the `,` delimiter, the `"`
//! enclosure and the `\` escape character, as `FileProfilerStorage` calls
//! them for its `index.csv`. Written from the PHP manual and from PHP
//! 8.4.27's answers (the cases of `tests/profiler_csv_test.rs`); no PHP
//! source code.
//!
//! What was observed:
//!
//! - `str_getcsv('')` is `[null]`.
//! - Fields are split at the delimiter. A field whose first byte after
//!   leading C whitespace is the enclosure is enclosed: a doubled enclosure
//!   is one enclosure, the escape character is kept with the byte after it
//!   (an enclosure after it does not close the field), the next lone
//!   enclosure closes the field, and the bytes after it up to the delimiter
//!   are appended as they are. An enclosure open at the end keeps what it
//!   has.
//! - Another field is its bytes without one trailing `\r\n`, `\n` or `\r`.
//! - `fputcsv()` encloses a field that holds the delimiter, the enclosure,
//!   the escape character, `\n`, `\r`, `\t` or a space; each enclosure is
//!   doubled unless it follows an escape character. The line ends with
//!   `\n`.
//!
//! Upstream: none

const DELIMITER: u8 = b',';
const ENCLOSURE: u8 = b'"';
const ESCAPE: u8 = b'\\';

/// C's `isspace()` in the C locale.
const fn is_c_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\x0B' | b'\x0C' | b'\r')
}

/// The length of `bytes` without one trailing `\r\n`, `\n` or `\r`.
fn without_line_end(bytes: &[u8]) -> usize {
    if bytes.ends_with(b"\r\n") {
        bytes.len() - 2
    } else if bytes.ends_with(b"\n") || bytes.ends_with(b"\r") {
        bytes.len() - 1
    } else {
        bytes.len()
    }
}

/// `str_getcsv($line, ',', '"', '\\')`: the fields, `None` for PHP's
/// `null`.
pub fn str_getcsv(line: &[u8]) -> Vec<Option<Vec<u8>>> {
    let limit = without_line_end(line);
    let mut fields = Vec::new();
    let mut at = 0;
    let mut first = true;
    loop {
        if at < limit {
            let blank = line[at..limit]
                .iter()
                .take_while(|&&b| b != DELIMITER && is_c_space(b))
                .count();
            if at + blank < limit && line[at + blank] == ENCLOSURE {
                at += blank;
            }
        }
        if first && at == limit {
            fields.push(None);
            break;
        }
        first = false;

        let mut field = Vec::new();
        if at < limit && line[at] == ENCLOSURE {
            at += 1;
            loop {
                if at >= limit {
                    // An open enclosure keeps the rest, line end included.
                    field.extend_from_slice(&line[limit..]);
                    break;
                }
                let byte = line[at];
                if byte == ESCAPE {
                    field.push(byte);
                    at += 1;
                    if at < limit {
                        field.push(line[at]);
                        at += 1;
                    }
                } else if byte == ENCLOSURE {
                    if line.get(at + 1) == Some(&ENCLOSURE) && at + 1 < limit {
                        field.push(ENCLOSURE);
                        at += 2;
                    } else {
                        at += 1;
                        break;
                    }
                } else {
                    field.push(byte);
                    at += 1;
                }
            }
            while at < limit && line[at] != DELIMITER {
                field.push(line[at]);
                at += 1;
            }
        } else {
            let start = at;
            while at < limit && line[at] != DELIMITER {
                at += 1;
            }
            field.extend_from_slice(&line[start..at]);
        }
        fields.push(Some(field));
        if at < limit {
            // The delimiter.
            at += 1;
        } else {
            break;
        }
    }
    fields
}

/// `fputcsv($handle, $fields, ',', '"', '\\')`: the bytes written, for
/// fields already converted to strings.
pub fn fputcsv(fields: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, field) in fields.iter().enumerate() {
        if i > 0 {
            out.push(DELIMITER);
        }
        let enclose = field.iter().any(|&b| {
            b == DELIMITER
                || b == ENCLOSURE
                || b == ESCAPE
                || matches!(b, b'\n' | b'\r' | b'\t' | b' ')
        });
        if enclose {
            out.push(ENCLOSURE);
            let mut escaped = false;
            for &byte in field {
                if byte == ESCAPE {
                    escaped = true;
                } else if !escaped && byte == ENCLOSURE {
                    out.push(ENCLOSURE);
                } else {
                    escaped = false;
                }
                out.push(byte);
            }
            out.push(ENCLOSURE);
        } else {
            out.extend_from_slice(field);
        }
    }
    out.push(b'\n');
    out
}
