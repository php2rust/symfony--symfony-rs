//! Port of Symfony\Component\Emoji\EmojiTransliterator.php.
//!
//! `EmojiTransliterator` extends ext-intl's `\Transliterator`. Its
//! `transliterate()` with offsets lets ICU find the slice (a
//! `[:any:]* > <cookie>` rule); the port does the same on UTF-16 offsets
//! and gives ext-intl's errors, as recorded from ICU 72.1.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/emoji EmojiTransliterator.php

use std::sync::{Arc, Mutex, PoisonError};
use std::{fmt, fs};

use crate::map::Map;

/// ICU's `U_INVALID_ID`, the code of the `IntlException` of `create()`.
const U_INVALID_ID: i64 = 65569;

/// `QUICK_CHECK`: a string without these bytes has no emoji.
const QUICK_CHECK: &[u8] = b"\xA9\xAE\xE2\xE3\xF0";

/// `REVERSEABLE_IDS`.
const REVERSEABLE_IDS: [(&str, &str); 8] = [
    ("emoji-github", "github-emoji"),
    ("emoji-gitlab", "gitlab-emoji"),
    ("emoji-slack", "slack-emoji"),
    ("emoji-text", "text-emoji"),
    ("github-emoji", "emoji-github"),
    ("gitlab-emoji", "emoji-gitlab"),
    ("slack-emoji", "emoji-slack"),
    ("text-emoji", "emoji-text"),
];

/// PHP's `\IntlException`: message and code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntlException {
    /// `getMessage()`.
    pub message: String,
    /// `getCode()`.
    pub code: i64,
}

impl fmt::Display for IntlException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for IntlException {}

/// An ext-intl error of `transliterate()`: with `intl.use_exceptions`
/// off it returns `false` and sets `intl_get_error_code()` and
/// `intl_get_error_message()`; on, it throws [`IntlError::exception`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntlError {
    /// `intl_get_error_code()`: the ICU error code.
    pub code: i64,
    /// The ICU error name (`U_ILLEGAL_ARGUMENT_ERROR`).
    pub name: &'static str,
    /// The message, without the error name.
    pub message: String,
}

impl IntlError {
    fn illegal_argument(message: String) -> Self {
        Self {
            code: 1,
            name: "U_ILLEGAL_ARGUMENT_ERROR",
            message,
        }
    }

    fn invalid_char(message: &str) -> Self {
        Self {
            code: 10,
            name: "U_INVALID_CHAR_FOUND",
            message: message.to_owned(),
        }
    }

    /// `intl_get_error_message()`.
    #[must_use]
    pub fn error_message(&self) -> String {
        format!("{}: {}", self.message, self.name)
    }

    /// The `IntlException` thrown when `intl.use_exceptions` is on.
    #[must_use]
    pub fn exception(&self) -> IntlException {
        IntlException {
            message: self.message.clone(),
            code: 0,
        }
    }
}

/// What `transliterate()` fails with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransliterateError {
    /// A `\ValueError` (bad `$start` or `$end`).
    Value(String),
    /// An ext-intl error (`false`, or an `IntlException`).
    Intl(IntlError),
}

impl fmt::Display for TransliterateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Value(message) => f.write_str(message),
            Self::Intl(error) => f.write_str(&error.error_message()),
        }
    }
}

impl std::error::Error for TransliterateError {}

/// `EmojiTransliterator`.
#[derive(Debug)]
pub struct EmojiTransliterator {
    id: String,
    map: Arc<Map>,
    /// The error state of upstream's `$this->transliterator` (code,
    /// message); `None` until `transliterate()` first takes the ICU path.
    state: Mutex<Option<(i64, String)>>,
}

impl Clone for EmojiTransliterator {
    fn clone(&self) -> Self {
        Self {
            id: self.id.clone(),
            map: Arc::clone(&self.map),
            state: Mutex::new(self.state().clone()),
        }
    }
}

impl EmojiTransliterator {
    /// `Transliterator::FORWARD`.
    pub const FORWARD: i64 = 0;
    /// `Transliterator::REVERSE`.
    pub const REVERSE: i64 = 1;

    /// The directory of the maps (upstream's `Resources/data`).
    #[must_use]
    pub const fn data_directory() -> &'static str {
        concat!(env!("CARGO_MANIFEST_DIR"), "/data")
    }

    /// `create($id, $direction)`.
    ///
    /// # Errors
    ///
    /// The `IntlException` of ext-intl when there is no map `$id` or no
    /// reverse map.
    pub fn create(id: &str, direction: i64) -> Result<Self, IntlException> {
        let mut id = id.to_ascii_lowercase();
        if reverse_of(&id).is_none() && !id.starts_with("emoji-") {
            id = format!("emoji-{id}");
        }
        if direction == Self::REVERSE {
            let Some(reverse) = reverse_of(&id) else {
                return Err(IntlException {
                    message: "transliterator_create_inverse: could not create inverse ICU transliterator: U_INVALID_ID".to_owned(),
                    code: U_INVALID_ID,
                });
            };
            reverse.clone_into(&mut id);
        }
        let path = format!("{}/{id}.tsv", Self::data_directory());
        let valid = id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"@_.-".contains(&b));
        if !valid || !fs::metadata(&path).is_ok_and(|m| m.is_file()) {
            return Err(IntlException {
                message: format!(
                    "transliterator_create: unable to open ICU transliterator with id \"{id}\": U_INVALID_ID"
                ),
                code: U_INVALID_ID,
            });
        }
        let map = Map::load(&path, &id).map_err(|e| IntlException {
            message: e.to_string(),
            code: 0,
        })?;
        Ok(Self {
            id,
            map,
            state: Mutex::new(None),
        })
    }

    /// `$id`.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// `createInverse()`.
    ///
    /// # Errors
    ///
    /// The `IntlException` of [`Self::create`].
    pub fn create_inverse(&self) -> Result<Self, IntlException> {
        Self::create(&self.id, Self::REVERSE)
    }

    /// `getErrorCode()`.
    #[must_use]
    pub fn get_error_code(&self) -> i64 {
        self.state().as_ref().map_or(0, |(code, _)| *code)
    }

    /// `getErrorMessage()`.
    #[must_use]
    pub fn get_error_message(&self) -> String {
        self.state()
            .as_ref()
            .map_or_else(String::new, |(_, message)| message.clone())
    }

    /// `listIDs()`: the ids of the maps, in `scandir()` order.
    #[must_use]
    pub fn list_ids() -> Vec<String> {
        let mut ids: Vec<String> = fs::read_dir(Self::data_directory())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                entry
                    .file_name()
                    .to_str()?
                    .strip_suffix(".tsv")
                    .map(str::to_owned)
            })
            .collect();
        ids.sort_unstable_by(|a, b| format!("{a}.php").cmp(&format!("{b}.php")));
        ids
    }

    /// `transliterate($string)` of a whole UTF-8 string, which cannot fail.
    #[must_use]
    pub fn transliterate_str(&self, string: &str) -> String {
        let out = self.replace(string.as_bytes());
        // The maps are UTF-8 and replace whole keys.
        String::from_utf8(out)
            .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
    }

    /// `transliterate($string, $start, $end)`; `$start` and `$end` count
    /// UTF-16 code units, as in ext-intl.
    ///
    /// A slice that splits a surrogate pair is extended to the whole
    /// character.
    ///
    /// # Errors
    ///
    /// The `\ValueError` of bad offsets; the ext-intl error of a string
    /// that is not UTF-8, or of offsets past the end.
    pub fn transliterate(
        &self,
        string: &[u8],
        start: i64,
        end: i64,
    ) -> Result<Vec<u8>, TransliterateError> {
        let utf8 = std::str::from_utf8(string).ok();
        if start == 0 && end == -1 && utf8.is_some() {
            return Ok(self.replace(string));
        }
        if end < -1 {
            return Err(TransliterateError::Value(
                "Transliterator::transliterate(): Argument #3 ($end) must be greater than or equal to -1".to_owned(),
            ));
        }
        if start < 0 {
            return Err(TransliterateError::Value(
                "Transliterator::transliterate(): Argument #2 ($start) must be greater than or equal to 0".to_owned(),
            ));
        }
        if end != -1 && start > end {
            return Err(TransliterateError::Value(
                "Transliterator::transliterate(): Argument #2 ($start) must be less than or equal to argument #3 ($end)".to_owned(),
            ));
        }
        let result = Self::slice(utf8, start, end).map(|slice| match slice {
            None => string.to_vec(),
            Some((from, to)) => {
                let mut out = string[..from].to_vec();
                out.extend(self.replace(&string[from..to]));
                out.extend_from_slice(&string[to..]);
                out
            }
        });
        *self.state() = Some(match &result {
            Ok(_) => (0, "U_ZERO_ERROR".to_owned()),
            Err(error) => (error.code, error.error_message()),
        });
        result.map_err(TransliterateError::Intl)
    }

    /// The byte range of the UTF-16 range `$start..$end` of `string`, or
    /// `None` when the range is empty. A range that splits a surrogate pair
    /// is extended to the whole characters it splits (ICU can loop forever
    /// on it).
    fn slice(
        string: Option<&str>,
        start: i64,
        end: i64,
    ) -> Result<Option<(usize, usize)>, IntlError> {
        let Some(string) = string else {
            return Err(IntlError::invalid_char(
                "String conversion of string to UTF-16 failed",
            ));
        };
        // Byte offset of each UTF-16 offset; `None` inside a surrogate pair.
        let mut offsets = Vec::with_capacity(string.len() + 1);
        for (i, c) in string.char_indices() {
            offsets.push(Some(i));
            if c.len_utf16() == 2 {
                offsets.push(None);
            }
        }
        offsets.push(Some(string.len()));
        let units = offsets.len() - 1;
        let start = usize::try_from(start).unwrap_or(usize::MAX);
        let end = if end == -1 {
            units
        } else {
            usize::try_from(end).unwrap_or(usize::MAX)
        };
        if start > units || end > units {
            return Err(IntlError::illegal_argument(format!(
                "transliterator_transliterate: Neither \"start\" nor the \"end\" arguments can exceed the number of UTF-16 code units (in this case, {units})"
            )));
        }
        if start == end {
            return Ok(None);
        }
        let from = offsets[start].or_else(|| offsets[start - 1]);
        let to = offsets[end].or_else(|| offsets[end + 1]);
        Ok(from.zip(to))
    }

    /// The quick check, then `strtr($string, $this->map)`.
    fn replace(&self, string: &[u8]) -> Vec<u8> {
        let quick_check: &[u8] = if self.map.first_key_is_short_code() {
            b":"
        } else {
            QUICK_CHECK
        };
        if string.iter().all(|b| !quick_check.contains(b)) {
            return string.to_vec();
        }
        // most maps leave out the variation selector (U+FE0F) that emoji
        // often contain
        if !self.map.first_key_is_short_code()
            && let Ok(string) = std::str::from_utf8(string)
            && string.contains('\u{FE0F}')
        {
            return self.map.strtr(self.unqualify(string).as_bytes());
        }
        self.map.strtr(string)
    }

    /// Removes the variation selectors of the emoji that the map knows
    /// without them only (upstream's `preg_replace_callback()`).
    fn unqualify(&self, string: &str) -> String {
        let mut out = String::with_capacity(string.len());
        let mut rest = string;
        while let Some(first) = rest.chars().next() {
            let length = if matches!(first, '\u{200D}' | '\u{FE0F}') {
                first.len_utf8()
            } else {
                sequence_length(rest, first)
            };
            let (sequence, tail) = rest.split_at(length);
            let emoji = sequence.replace('\u{FE0F}', "");
            if self.map.contains(&emoji) && !self.map.contains(sequence) {
                out.push_str(&emoji);
            } else {
                out.push_str(sequence);
            }
            rest = tail;
        }
        out
    }

    fn state(&self) -> std::sync::MutexGuard<'_, Option<(i64, String)>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The length of the emoji sequence at the start of `string`: its first
/// character, then up to 20 joined characters, variation selectors, keycaps
/// and skin tones.
fn sequence_length(string: &str, first: char) -> usize {
    let mut length = first.len_utf8();
    for _ in 0..20 {
        let mut next = string[length..].chars();
        length += match next.next() {
            Some(c @ ('\u{FE0F}' | '\u{20E3}' | '\u{1F3FB}'..='\u{1F3FF}')) => c.len_utf8(),
            Some(joiner @ '\u{200D}') => match next.next() {
                Some(c) if !matches!(c, '\u{200D}' | '\u{FE0F}') => {
                    joiner.len_utf8() + c.len_utf8()
                }
                _ => break,
            },
            _ => break,
        };
    }
    length
}

fn reverse_of(id: &str) -> Option<&'static str> {
    REVERSEABLE_IDS
        .iter()
        .find(|(from, _)| *from == id)
        .map(|(_, to)| *to)
}
