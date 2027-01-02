//! Port of Symfony\Component\Console\Helper\Helper.php's static functions
//! `width()`, `length()`, `substr()`, `removeDecoration()`,
//! `formatTime()` and `formatMemory()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Helper/Helper.php

use symfony_string::{AbstractString, UnicodeString};

use crate::exception::Result;
use crate::formatter::output_formatter::OutputFormatter;

pub struct Helper;

/// `formatTime()`'s `static $timeFormats`.
const TIME_FORMATS: [(i64, &str); 5] = [
    (1, "ms"),
    (1000, "s"),
    (60_000, "min"),
    (3_600_000, "h"),
    (86_400_000, "d"),
];

impl Helper {
    /// `formatTime($secs, $precision)`.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "PHP's (int) cast of a float truncates"
    )]
    pub fn format_time(secs: f64, precision: usize) -> String {
        let mut ms = (secs * 1000.0) as i64;

        if 0 == ms {
            return "< 1 ms".to_owned();
        }

        // `$times`, keyed by the index of the format.
        let mut times: Vec<(usize, String)> = Vec::new();
        for (index, (unit, name)) in TIME_FORMATS.iter().enumerate() {
            let milli_seconds = match TIME_FORMATS.get(index + 1) {
                Some((next, _)) => ms % next,
                None => ms,
            };

            if let Some(old) = index.checked_sub(precision) {
                times.retain(|(key, _)| *key != old);
            }

            if 0 == milli_seconds {
                continue;
            }

            // The division is exact: the smaller units were taken off.
            let unit_count = milli_seconds / unit;
            times.push((index, format!("{unit_count} {name}")));

            if ms == milli_seconds {
                break;
            }

            ms -= milli_seconds;
        }

        times
            .into_iter()
            .rev()
            .map(|(_, time)| time)
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// `formatMemory($memory)`.
    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP's int / int division gives a float"
    )]
    pub fn format_memory(memory: i64) -> String {
        if memory < 0 && memory != i64::MIN {
            return format!("-{}", Self::format_memory(-memory));
        }

        if memory >= 1024 * 1024 * 1024 {
            return format!("{:.1} GiB", memory as f64 / 1024.0 / 1024.0 / 1024.0);
        }

        if memory >= 1024 * 1024 {
            return format!("{:.1} MiB", memory as f64 / 1024.0 / 1024.0);
        }

        if memory >= 1024 {
            // %d of a float: truncated
            return format!("{} KiB", memory / 1024);
        }

        format!("{memory} B")
    }

    /// `width($string)`: terminal columns; each run of control characters
    /// counts as one.
    pub fn width(string: &str) -> usize {
        if string.is_empty() {
            return 0;
        }
        if string.bytes().all(|b| (0x20..=0x7e).contains(&b)) {
            return string.len();
        }
        // preg_replace('/[\p{Cc}\x7F]++/u', '', $string, -1, $count)
        let mut clean = String::with_capacity(string.len());
        let mut runs = 0;
        let mut in_run = false;
        for c in string.chars() {
            if matches!(c, '\u{0}'..='\u{1F}' | '\u{7F}'..='\u{9F}') {
                if !in_run {
                    runs += 1;
                    in_run = true;
                }
            } else {
                in_run = false;
                clean.push(c);
            }
        }
        UnicodeString::new(&clean).width(false) + runs
    }

    /// `length($string)`: graphemes.
    pub fn length(string: &str) -> usize {
        UnicodeString::new(string).length()
    }

    /// `substr($string, $from, $length)`: by graphemes.
    pub fn substr(string: &str, from: i64, length: Option<i64>) -> String {
        UnicodeString::new(string).slice(from, length).into_string()
    }

    /// `substrToWidth($string, $width)`: the beginning of the string that
    /// fits in `width` columns.
    pub fn substr_to_width(string: &str, width: i64) -> String {
        let fits = |substring: &str| {
            i64::try_from(Self::width(substring)).is_ok_and(|columns| columns <= width)
        };
        let substring = Self::substr(string, 0, Some(width));

        if width <= 0 || fits(&substring) {
            return substring;
        }

        // the width grows with the length: search the longest beginning that fits
        let mut min = 0;
        let mut max = width - 1;
        while min < max {
            let length = i64::midpoint(min, max + 1);
            if fits(&Self::substr(string, 0, Some(length))) {
                min = length;
            } else {
                max = length - 1;
            }
        }

        Self::substr(string, 0, Some(min))
    }

    /// The string without SGR sequences and terminal hyperlinks.
    pub(crate) fn remove_ansi_sequences(string: &str) -> String {
        remove_hyperlinks(&remove_sgr(string))
    }

    /// `removeDecoration($formatter, $string)`: style tags, SGR sequences
    /// and terminal hyperlinks removed.
    #[expect(clippy::similar_names, reason = "names as in the PHP source")]
    pub fn remove_decoration(formatter: &mut OutputFormatter, string: &str) -> Result<String> {
        if !string.contains(['<', '\x1b', '\0']) && !string.contains("\\>") {
            return Ok(string.to_owned());
        }
        let decorated = formatter.is_decorated();
        formatter.set_decorated(false);
        let formatted = formatter.format(Some(string));
        formatter.set_decorated(decorated);
        let formatted = formatted?;
        Ok(Self::remove_ansi_sequences(&formatted))
    }
}

/// `preg_replace("/\033\[[^m]*m/", '', $string)`.
fn remove_sgr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find("\x1b[") {
        match rest[at + 2..].find('m') {
            Some(m) => {
                out.push_str(&rest[..at]);
                rest = &rest[at + 2 + m + 1..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

/// `preg_replace('/\033]8;[^;]*;[^\033]*\033\\\\/', '', $string)`.
fn remove_hyperlinks(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    'search: while let Some(at) = rest.find("\x1b]8;") {
        let body = &rest[at + 4..];
        if let Some(semi) = body.find(';')
            && let Some(esc) = body[semi + 1..].find('\x1b')
            && body[semi + 1 + esc..].starts_with("\x1b\\")
        {
            out.push_str(&rest[..at]);
            rest = &body[semi + 1 + esc + 2..];
            continue 'search;
        }
        // No match here: keep this ESC and look further on.
        out.push_str(&rest[..=at]);
        rest = &rest[at + 1..];
    }
    out.push_str(rest);
    out
}
