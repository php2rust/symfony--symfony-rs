//! Helpers shared by the tests: PHPUnit's string assertions on bytes.
//!
//! Upstream: none

/// `str_contains($haystack, $needle)`.
pub fn contains(haystack: impl AsRef<[u8]>, needle: impl AsRef<[u8]>) -> bool {
    let (haystack, needle) = (haystack.as_ref(), needle.as_ref());
    needle.is_empty() || haystack.windows(needle.len()).any(|w| w == needle)
}

/// `substr_count($haystack, $needle)`.
pub fn count(haystack: impl AsRef<[u8]>, needle: impl AsRef<[u8]>) -> usize {
    let (haystack, needle) = (haystack.as_ref(), needle.as_ref());
    let mut n = 0;
    let mut i = 0;
    while i + needle.len() <= haystack.len() {
        if &haystack[i..i + needle.len()] == needle {
            n += 1;
            i += needle.len();
        } else {
            i += 1;
        }
    }
    n
}

/// `strpos($haystack, $needle)`.
pub fn position(haystack: impl AsRef<[u8]>, needle: impl AsRef<[u8]>) -> Option<usize> {
    let (haystack, needle) = (haystack.as_ref(), needle.as_ref());
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// The bytes as text, for assertion messages.
pub fn show(bytes: impl AsRef<[u8]>) -> String {
    String::from_utf8_lossy(bytes.as_ref()).into_owned()
}

/// `assertStringContainsString($needle, $haystack)`.
#[track_caller]
pub fn assert_contains(needle: impl AsRef<[u8]>, haystack: impl AsRef<[u8]>) {
    assert!(
        contains(haystack.as_ref(), needle.as_ref()),
        "{:?} does not contain {:?}",
        show(haystack),
        show(needle)
    );
}

/// `assertStringNotContainsString($needle, $haystack)`.
#[track_caller]
pub fn assert_not_contains(needle: impl AsRef<[u8]>, haystack: impl AsRef<[u8]>) {
    assert!(
        !contains(haystack.as_ref(), needle.as_ref()),
        "{:?} contains {:?}",
        show(haystack),
        show(needle)
    );
}

/// Concatenates byte strings, for PHP strings that mix `\x..` bytes and
/// `\u{..}` characters.
pub fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// A byte string as the oracle recorders write it: a JSON string, or
/// `{"hex": "..."}` when it is not valid UTF-8.
pub fn recorded(value: &serde_json::Value) -> Vec<u8> {
    if let Some(s) = value.as_str() {
        return s.as_bytes().to_vec();
    }
    let hex = value["hex"].as_str().expect("a string or {\"hex\": ...}");
    (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).expect("hex"))
        .collect()
}
