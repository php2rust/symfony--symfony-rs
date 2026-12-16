//! The PHP string functions `FormRenderer::encodeCurrency()` calls for a
//! charset other than UTF-8: `htmlentities()` with the HTML 4.01 table and
//! `iconv()` from UTF-8.
//!
//! Upstream: none (PHP's `htmlentities()` and `iconv()`)

use std::collections::HashMap;
use std::sync::OnceLock;

/// The HTML 4.01 entity table, from PHP's `get_html_translation_table()`.
const ENTITIES: &str = include_str!("../resources/html401_entities.tsv");

fn entities() -> &'static HashMap<char, &'static str> {
    static TABLE: OnceLock<HashMap<char, &'static str>> = OnceLock::new();
    TABLE.get_or_init(|| {
        ENTITIES
            .lines()
            .filter(|line| !line.starts_with('#'))
            .filter_map(|line| {
                let (code, entity) = line.split_once('\t')?;
                let code = u32::from_str_radix(code, 16).ok()?;
                Some((char::from_u32(code)?, entity))
            })
            .collect()
    })
}

/// `htmlentities($string, ENT_QUOTES | ENT_SUBSTITUTE, 'UTF-8')`: every
/// character of the HTML 4.01 table as its entity, and invalid UTF-8 as
/// U+FFFD.
pub fn htmlentities(string: &[u8]) -> Vec<u8> {
    let table = entities();
    let mut out = String::with_capacity(string.len());
    for c in String::from_utf8_lossy(string).chars() {
        match table.get(&c) {
            Some(entity) => out.push_str(entity),
            None => out.push(c),
        }
    }
    out.into_bytes()
}

/// `iconv('UTF-8', $charset, $string)`: `None` (PHP's `false`) for a
/// charset it does not know or a character the charset cannot hold.
///
/// The charset is a WHATWG label (`encoding_rs`): `ISO-8859-1` is
/// windows-1252 there, which only differs in the C1 controls.
pub fn iconv_from_utf8(charset: &[u8], string: &[u8]) -> Option<Vec<u8>> {
    let encoding = encoding_rs::Encoding::for_label_no_replacement(charset)?;
    let text = std::str::from_utf8(string).ok()?;
    let mut encoder = encoding.output_encoding().new_encoder();
    let mut out =
        Vec::with_capacity(encoder.max_buffer_length_from_utf8_without_replacement(text.len())?);
    let (result, _) = encoder.encode_from_utf8_to_vec_without_replacement(text, &mut out, true);
    match result {
        encoding_rs::EncoderResult::InputEmpty => Some(out),
        _ => None,
    }
}
