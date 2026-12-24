//! Port of Symfony\Component\VarDumper\Test\VarDumperTestTrait.php: the
//! dump of a value as `CliDumper` writes it without colors, to compare
//! with an expected text.
//!
//! A test holds a `VarDumperTestTrait` in place of using the trait. The
//! flags read from the `DUMP_LIGHT_ARRAY`, `DUMP_STRING_LENGTH` and
//! `DUMP_COMMA_SEPARATOR` environment variables when none are set, as
//! upstream. `assertDumpMatchesFormat()` takes PHPUnit's
//! `assertStringMatchesFormat()` placeholders.
//!
//! Upstream: symfony/var-dumper Test/VarDumperTestTrait.php

use std::env;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpString, Value};

use crate::VarCloner;
use crate::cloner::abstract_cloner::CasterFn;
use crate::dumper::abstract_dumper::DataDumperInterface;
use crate::dumper::cli_dumper::CliDumper;

/// `VarDumperTestTrait`: its `$varDumperConfig`.
#[derive(Default)]
pub struct VarDumperTestTrait {
    casters: Vec<(String, CasterFn)>,
    flags: Option<i64>,
}

impl VarDumperTestTrait {
    /// A trait with no casters and no flags.
    pub fn new() -> Self {
        Self::default()
    }

    /// `setUpVarDumper($casters, $flags)`.
    pub fn set_up_var_dumper(&mut self, casters: Vec<(String, CasterFn)>, flags: Option<i64>) {
        self.casters = casters;
        self.flags = flags;
    }

    /// `$varDumperConfig['flags']`.
    pub const fn flags(&self) -> Option<i64> {
        self.flags
    }

    /// `$varDumperConfig['casters']`.
    pub fn casters(&self) -> &[(String, CasterFn)] {
        &self.casters
    }

    /// `tearDownVarDumper()`.
    pub fn tear_down_var_dumper(&mut self) {
        self.casters = Vec::new();
        self.flags = None;
    }

    /// `assertDumpEquals($expected, $data, $filter, $message)`: an expected
    /// value that is not a string is dumped first.
    ///
    /// # Panics
    ///
    /// When the dumps differ.
    pub fn assert_dump_equals(&self, expected: &Value, data: &Value, filter: i64, message: &str) {
        let expected = self.prepare_expectation(expected, filter);
        let actual = self.get_dump(data, None, filter).unwrap_or_default();
        assert!(
            expected == actual,
            "{message}\nFailed asserting that two strings are identical.\n--- expected\n{}\n--- actual\n{}",
            String::from_utf8_lossy(expected.as_bytes()),
            String::from_utf8_lossy(actual.as_bytes()),
        );
    }

    /// `assertDumpMatchesFormat($expected, $data, $filter, $message)`.
    ///
    /// # Panics
    ///
    /// When the dump does not match the format.
    pub fn assert_dump_matches_format(
        &self,
        expected: &Value,
        data: &Value,
        filter: i64,
        message: &str,
    ) {
        let expected = self.prepare_expectation(expected, filter);
        let actual = self.get_dump(data, None, filter).unwrap_or_default();
        assert!(
            string_matches_format(expected.as_bytes(), actual.as_bytes()),
            "{message}\nFailed asserting that string matches format.\n--- format\n{}\n--- actual\n{}",
            String::from_utf8_lossy(expected.as_bytes()),
            String::from_utf8_lossy(actual.as_bytes()),
        );
    }

    /// `getDump($data, $key, $filter)`: `None` when `key` is not a child.
    pub fn get_dump(&self, data: &Value, key: Option<&Key>, filter: i64) -> Option<PhpString> {
        let flags = self.flags.unwrap_or_else(|| {
            let set = |name: &str| env::var(name).is_ok_and(|v| !v.is_empty() && v != "0");
            let mut flags = 0;
            if set("DUMP_LIGHT_ARRAY") {
                flags |= CliDumper::DUMP_LIGHT_ARRAY;
            }
            if set("DUMP_STRING_LENGTH") {
                flags |= CliDumper::DUMP_STRING_LENGTH;
            }
            if set("DUMP_COMMA_SEPARATOR") {
                flags |= CliDumper::DUMP_COMMA_SEPARATOR;
            }
            flags
        });

        let mut cloner = VarCloner::default();
        cloner.add_casters(self.casters.iter().cloned());
        cloner.set_max_items(-1);
        let mut dumper = CliDumper::new(None, None, flags);
        dumper.set_colors(false);
        let mut data = cloner
            .clone_var_filtered(data, filter)
            .with_ref_handles(false);
        if let Some(key) = key {
            data = data.seek(key)?;
        }
        let dump = dumper.dump(&data, true).ok().flatten().unwrap_or_default();
        Some(rtrim(dump.as_bytes()))
    }

    fn prepare_expectation(&self, expected: &Value, filter: i64) -> PhpString {
        match expected {
            Value::String(s) => rtrim(s.as_bytes()),
            other => self.get_dump(other, None, filter).unwrap_or_default(),
        }
    }
}

/// `rtrim()`: without trailing spaces, tabs, new lines, `\0` and `\x0B`.
fn rtrim(s: &[u8]) -> PhpString {
    let end = s
        .iter()
        .rposition(|b| !matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b))
        .map_or(0, |i| i + 1);
    PhpString::from(s.get(..end).unwrap_or_default().to_vec())
}

/// PHPUnit's `assertStringMatchesFormat()` test: `%s` `%S` `%a` `%A` `%w`
/// `%i` `%d` `%x` `%f` `%c` `%e` `%%`.
pub fn string_matches_format(format: &[u8], actual: &[u8]) -> bool {
    let mut format = format;
    let mut actual = actual;
    // literal bytes in a loop; a placeholder tries each length it can take
    loop {
        match format {
            // `$` without `/D` also matches before a final line break
            [] => return actual.is_empty() || actual == b"\n",
            [b'%', c @ (b's' | b'S' | b'a' | b'A' | b'w'), tail @ ..] => {
                let min = usize::from(matches!(c, b's' | b'a'));
                let allowed = |b: u8| match c {
                    b's' | b'S' => b != b'\n' && b != b'\r',
                    b'w' => b.is_ascii_whitespace(),
                    _ => true,
                };
                return (min..=actual.len())
                    .take_while(|n| *n == 0 || actual.get(n - 1).is_some_and(|b| allowed(*b)))
                    .filter(|n| *n >= min)
                    .any(|n| string_matches_format(tail, actual.get(n..).unwrap_or_default()));
            }
            [b'%', c @ (b'i' | b'd' | b'x' | b'f'), tail @ ..] => {
                let start = usize::from(*c == b'i' && matches!(actual.first(), Some(b'+' | b'-')));
                let allowed = |b: u8| match c {
                    b'x' => b.is_ascii_hexdigit(),
                    b'f' => b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'-' | b'+'),
                    _ => b.is_ascii_digit(),
                };
                return (start + 1..=actual.len())
                    .take_while(|n| actual.get(n - 1).is_some_and(|b| allowed(*b)))
                    .any(|n| string_matches_format(tail, actual.get(n..).unwrap_or_default()));
            }
            [b'%', c @ (b'%' | b'e' | b'c'), tail @ ..] => {
                let ok = match c {
                    b'%' => actual.first() == Some(&b'%'),
                    b'e' => actual.first() == Some(&b'/'),
                    _ => !actual.is_empty(),
                };
                if !ok {
                    return false;
                }
                format = tail;
                actual = actual.get(1..).unwrap_or_default();
            }
            [b, tail @ ..] => {
                if actual.first() != Some(b) {
                    return false;
                }
                format = tail;
                actual = actual.get(1..).unwrap_or_default();
            }
        }
    }
}
