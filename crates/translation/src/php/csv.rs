//! PHP's `fgetcsv()` and `fputcsv()` with an empty escape character, as
//! `CsvFileLoader` and `CsvFileDumper` call them. A copy of
//! symfony-serializer's `php::csv` (written there from the PHP manual and
//! from PHP 8.4.27's answers, recorded by
//! `oracle/recorders/serializer_csv.php`); no PHP source code.
//!
//! What was observed:
//!
//! - A record is read up to and including the next `\n` (a lone `\r` does
//!   not end it); one trailing `\r\n`, `\n` or `\r` is its line end. A
//!   record that is only a line end is `[null]`; no more bytes is `false`.
//! - Fields are split at the delimiter. A field whose first byte after
//!   leading C whitespace (space, `\t`, `\n`, `\v`, `\f`, `\r`) is the
//!   enclosure is enclosed: a doubled enclosure is one enclosure, the next
//!   lone one closes it, and the bytes after it up to the delimiter are
//!   appended as they are. An enclosure open at the end of the record goes
//!   on in the next record, the line end kept; at the end of the data the
//!   field keeps what it has (with the last line end).
//! - Another field is its bytes, leading whitespace kept, without one
//!   trailing `\r\n`, `\n` or `\r`.
//! - `fputcsv()` writes each field as its string; a field that holds the
//!   delimiter, the enclosure, `\n`, `\r`, `\t` or a space is enclosed,
//!   with each enclosure doubled. The fields are joined by the delimiter
//!   and the end of line follows.
//!
//! Upstream: none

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

/// A `php://temp` stream that holds `data`, read record by record with
/// [`CsvReader::fgetcsv`].
#[derive(Debug)]
pub struct CsvReader<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> CsvReader<'a> {
    pub const fn new(data: &'a [u8]) -> Self {
        Self { data, position: 0 }
    }

    /// `fseek($handle, $offset)`.
    pub fn seek(&mut self, offset: usize) {
        self.position = offset.min(self.data.len());
    }

    /// The bytes up to and including the next `\n`, `None` at the end.
    fn read_line(&mut self) -> Option<&'a [u8]> {
        let rest = self.data.get(self.position..).filter(|r| !r.is_empty())?;
        let length = rest
            .iter()
            .position(|&b| b == b'\n')
            .map_or(rest.len(), |i| i + 1);
        self.position += length;
        Some(&rest[..length])
    }

    /// `fgetcsv($handle, 0, $delimiter, $enclosure, '')`: the fields (a
    /// field is `None` for PHP's `null`), `None` for `false`.
    pub fn fgetcsv(&mut self, delimiter: u8, enclosure: u8) -> Option<Vec<Option<Vec<u8>>>> {
        let mut buffer = self.read_line()?;
        let mut limit = without_line_end(buffer);
        let mut fields = Vec::new();
        let mut at = 0;
        let mut first = true;
        loop {
            if at < limit {
                let blank = buffer[at..]
                    .iter()
                    .take_while(|&&b| b != delimiter && is_c_space(b))
                    .count();
                if at + blank < limit && buffer[at + blank] == enclosure {
                    at += blank;
                }
            }
            if first && at == limit {
                fields.push(None);
                break;
            }
            first = false;

            let mut field = Vec::new();
            if at < limit && buffer[at] == enclosure {
                at += 1;
                // Whether the last byte was an enclosure inside the field.
                let mut closing = false;
                loop {
                    if at >= limit {
                        if closing {
                            break;
                        }
                        field.extend_from_slice(&buffer[limit..]);
                        let Some(next) = self.read_line() else {
                            at = limit;
                            break;
                        };
                        buffer = next;
                        limit = without_line_end(buffer);
                        at = 0;
                        continue;
                    }
                    let byte = buffer[at];
                    if closing {
                        if byte != enclosure {
                            break;
                        }
                        field.push(enclosure);
                        closing = false;
                    } else if byte == enclosure {
                        closing = true;
                    } else {
                        field.push(byte);
                    }
                    at += 1;
                }
                while at < limit && buffer[at] != delimiter {
                    field.push(buffer[at]);
                    at += 1;
                }
            } else {
                let start = at;
                while at < limit && buffer[at] != delimiter {
                    at += 1;
                }
                let bytes = &buffer[start..at];
                field.extend_from_slice(&bytes[..without_line_end(bytes)]);
            }
            fields.push(Some(field));
            if at < limit {
                // The delimiter.
                at += 1;
            } else {
                break;
            }
        }
        Some(fields)
    }
}

/// `fputcsv($handle, $fields, $delimiter, $enclosure, '', $eol)`: the
/// bytes written, for fields already converted to strings.
pub fn fputcsv(fields: &[Vec<u8>], delimiter: u8, enclosure: u8, eol: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, field) in fields.iter().enumerate() {
        if i > 0 {
            out.push(delimiter);
        }
        let enclose = field.iter().any(|&b| {
            b == delimiter || b == enclosure || matches!(b, b'\n' | b'\r' | b'\t' | b' ')
        });
        if enclose {
            out.push(enclosure);
            for &byte in field {
                if byte == enclosure {
                    out.push(enclosure);
                }
                out.push(byte);
            }
            out.push(enclosure);
        } else {
            out.extend_from_slice(field);
        }
    }
    out.extend_from_slice(eol);
    out
}

/// `fputcsv($handle, $fields, $delimiter, $enclosure, $escape)` with an
/// escape character and PHP's "\n" line ending: a field holding the
/// escape character is enclosed too, and an enclosure right after an
/// escape character is not doubled.
pub fn fputcsv_escaped(fields: &[Vec<u8>], delimiter: u8, enclosure: u8, escape: u8) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, field) in fields.iter().enumerate() {
        if i > 0 {
            out.push(delimiter);
        }
        let enclose = field.iter().any(|&b| {
            b == delimiter
                || b == enclosure
                || b == escape
                || matches!(b, b'\n' | b'\r' | b'\t' | b' ')
        });
        if enclose {
            out.push(enclosure);
            let mut escaped = false;
            for &byte in field {
                if byte == escape {
                    escaped = true;
                } else if !escaped && byte == enclosure {
                    out.push(enclosure);
                } else {
                    escaped = false;
                }
                out.push(byte);
            }
            out.push(enclosure);
        } else {
            out.extend_from_slice(field);
        }
    }
    out.push(b'\n');
    out
}
