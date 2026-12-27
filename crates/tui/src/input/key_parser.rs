//! `Symfony\Component\Tui\Input\KeyParser`: parses raw terminal input into
//! key identifiers, for legacy terminal sequences and the Kitty keyboard
//! protocol.
//!
//! The PCRE patterns of the PHP class are matched by hand: `\d` is an ASCII
//! digit, and `$` also matches before a final "\n", as in PCRE without the
//! `D` modifier.
//!
//! Upstream: symfony/tui Input/KeyParser.php

#![expect(
    clippy::disallowed_types,
    reason = "a KeyParser is shared like a PHP object: Keybindings of every widget hold the one of the Tui"
)]

use std::cell::Cell;
use std::rc::Rc;

use crate::{Exception, Result, php};

const MOD_SHIFT: i64 = 1;
const MOD_ALT: i64 = 2;
const MOD_CTRL: i64 = 4;
const MOD_SUPER: i64 = 8;
const MOD_HYPER: i64 = 16;
const MOD_META: i64 = 32;
/// Super, hyper and meta only exist in the CSI encodings, never in a legacy byte.
const MOD_CSI_ONLY: i64 = MOD_SUPER | MOD_HYPER | MOD_META;
/// Caps Lock + Num Lock.
const LOCK_MASK: i64 = 192;

/// `MODIFIER_NAMES`, in the order key ids are written, for example
/// `shift+ctrl+alt+super+a`.
const MODIFIER_NAMES: [(&str, i64); 6] = [
    ("shift", MOD_SHIFT),
    ("ctrl", MOD_CTRL),
    ("alt", MOD_ALT),
    ("super", MOD_SUPER),
    ("hyper", MOD_HYPER),
    ("meta", MOD_META),
];

/// `KEY_NAMES`: the named keys `matchesKey()` handles, besides the single
/// characters.
const KEY_NAMES: [&str; 30] = [
    "escape",
    "esc",
    "enter",
    "return",
    "tab",
    "space",
    "backspace",
    "insert",
    "delete",
    "clear",
    "home",
    "end",
    "page_up",
    "page_down",
    "up",
    "down",
    "left",
    "right",
    "f1",
    "f2",
    "f3",
    "f4",
    "f5",
    "f6",
    "f7",
    "f8",
    "f9",
    "f10",
    "f11",
    "f12",
];

const CP_ESCAPE: i64 = 27;
const CP_TAB: i64 = 9;
const CP_ENTER: i64 = 13;
const CP_SPACE: i64 = 32;
const CP_BACKSPACE: i64 = 127;
const CP_KP_ENTER: i64 = 57414;

const CP_UP: i64 = -1;
const CP_DOWN: i64 = -2;
const CP_RIGHT: i64 = -3;
const CP_LEFT: i64 = -4;

const CP_DELETE: i64 = -10;
const CP_INSERT: i64 = -11;
const CP_PAGE_UP: i64 = -12;
const CP_PAGE_DOWN: i64 = -13;
const CP_HOME: i64 = -14;
const CP_END: i64 = -15;

/// `FUNCTION_KEY_CODEPOINTS`: f1 is -20, down to -31 for f12.
const FUNCTION_KEYS: [&str; 12] = [
    "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12",
];
const CP_F1: i64 = -20;

/// `LEGACY_FUNCTION_KEY_CODES`, f1 to f12.
const LEGACY_FUNCTION_KEY_CODES: [i64; 12] = [11, 12, 13, 14, 15, 17, 18, 19, 20, 21, 23, 24];

/// `LEGACY_FUNCTION_KEY_LETTERS`, f1 to f4.
const LEGACY_FUNCTION_KEY_LETTERS: [u8; 4] = *b"PQRS";

const SYMBOL_KEYS: &[u8] = b"`-=[]\\;',./!@#$%^&*()_+|~{}:\"<>?";

/// The symbols that Shift types on a US layout.
const SHIFTED_SYMBOL_KEYS: &[u8] = b"~!@#$%^&*()_+|{}:\"<>?";

/// The type of a key event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyEventType {
    /// `EVENT_PRESS` (1).
    Press = 1,
    /// `EVENT_REPEAT` (2).
    Repeat = 2,
    /// `EVENT_RELEASE` (3).
    Release = 3,
}

/// What `KeyParser::parse()` returns: `array{key, modifiers, event_type}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedKey {
    /// The key identifier, such as `ctrl+a`.
    pub key: Vec<u8>,
    /// The modifiers of the key identifier.
    pub modifiers: Vec<Vec<u8>>,
    /// Press, repeat or release.
    pub event_type: KeyEventType,
}

/// What `parseKittySequence()` returns.
#[derive(Debug, Clone, Copy)]
struct KittyKey {
    codepoint: i64,
    modifier: i64,
    event_type: KeyEventType,
    shifted_symbol: Option<i64>,
}

/// `KeyParser`. Clones share their state, as copies of a PHP object handle
/// do, so a parser handed to several `Keybindings` switches the Kitty
/// protocol for all of them.
#[derive(Debug, Clone, Default)]
pub struct KeyParser {
    kitty_protocol_active: Rc<Cell<bool>>,
}

/// A match of `csi()`.
struct Csi<'a> {
    number: &'a [u8],
    groups: Vec<Option<&'a [u8]>>,
    last: u8,
}

/// The groups of `csi_modified()`: modifiers, event type and final byte.
type Modified<'a> = (&'a [u8], Option<&'a [u8]>, u8);

/// PCRE's `$`: the end of the subject, or before a final "\n".
fn dollar(data: &[u8]) -> &[u8] {
    data.strip_suffix(b"\n").unwrap_or(data)
}

/// The first match of `^\x1b\[(\d+)` followed by optional `(?:<sep>(\d*))?`
/// or `(?:<sep>(\d+))?` groups (`fields`: the separator, and whether the
/// digits may be empty) and one byte of `finals`, in PCRE's order of trying.
/// Returns the leading number, each group (`None` when it did not take part
/// or is empty, which the PHP code treats alike) and the final byte.
fn csi<'a>(data: &'a [u8], fields: &[(u8, bool)], finals: &[u8]) -> Option<Csi<'a>> {
    let (&last, body) = dollar(data).strip_prefix(b"\x1b[")?.split_last()?;
    if !finals.contains(&last) {
        return None;
    }
    let first_len = body.iter().take_while(|b| b.is_ascii_digit()).count();
    if first_len == 0 {
        return None;
    }
    let mut groups = Vec::with_capacity(fields.len());
    optional_fields(&body[first_len..], fields, &mut groups).then_some(Csi {
        number: &body[..first_len],
        groups,
        last,
    })
}

fn optional_fields<'a>(
    rest: &'a [u8],
    fields: &[(u8, bool)],
    groups: &mut Vec<Option<&'a [u8]>>,
) -> bool {
    let Some((&(separator, may_be_empty), others)) = fields.split_first() else {
        return rest.is_empty();
    };
    if let Some((&first, after)) = rest.split_first()
        && first == separator
    {
        // A digit run is followed by a separator or the final byte, so it is always taken whole
        let len = after.iter().take_while(|b| b.is_ascii_digit()).count();
        if len > 0 || may_be_empty {
            groups.push((len > 0).then_some(&after[..len]));
            if optional_fields(&after[len..], others, groups) {
                return true;
            }
            groups.pop();
        }
    }
    groups.push(None);
    if optional_fields(rest, others, groups) {
        return true;
    }
    groups.pop();
    false
}

/// `^\x1b\[[\d;:]*:<event>[u~ABCDHFPQRS]$`.
fn is_event(data: &[u8], event: u8) -> bool {
    if data.windows(6).any(|w| w == b"\x1b[200~") {
        return false;
    }
    let Some(body) = dollar(data).strip_prefix(b"\x1b[") else {
        return false;
    };
    match body {
        [params @ .., b':', e, last] => {
            *e == event
                && b"u~ABCDHFPQRS".contains(last)
                && params
                    .iter()
                    .all(|b| b.is_ascii_digit() || *b == b';' || *b == b':')
        }
        _ => false,
    }
}

/// `MODIFY_OTHER_KEYS_PATTERN`: `^\x1b\[27;(\d+);(\d+)~$`, as (modifiers, codepoint).
fn modify_other_keys(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let csi = csi(data, &[(b';', false), (b';', false)], b"~")?;
    (csi.number == b"27").then_some((csi.groups[0]?, csi.groups[1]?))
}

/// The groups of the Kitty pattern.
struct KittyFields<'a> {
    codepoint: &'a [u8],
    shifted_key: Option<&'a [u8]>,
    base_layout_key: Option<&'a [u8]>,
    modifiers: Option<&'a [u8]>,
    event_type: Option<&'a [u8]>,
}

/// `^\x1b\[(\d+)(?::(\d*))?(?::(\d+))?(?:;(\d+))?(?::(\d+))?u$`, as groups 1 to 5.
fn kitty_u(data: &[u8]) -> Option<KittyFields<'_>> {
    let csi = csi(
        data,
        &[(b':', true), (b':', false), (b';', false), (b':', false)],
        b"u",
    )?;
    let [shifted_key, base_layout_key, modifiers, event_type] = csi.groups[..] else {
        return None;
    };
    Some(KittyFields {
        codepoint: csi.number,
        shifted_key,
        base_layout_key,
        modifiers,
        event_type,
    })
}

/// `^\x1b\[1;(\d+)(?::(\d+))?([<finals>])$`, as (modifiers, event type, final byte).
fn csi_modified<'a>(data: &'a [u8], finals: &[u8]) -> Option<Modified<'a>> {
    let csi = csi(data, &[(b';', false), (b':', false)], finals)?;
    (csi.number == b"1").then_some((csi.groups[0]?, csi.groups[1], csi.last))
}

/// `self::KEYPAD_CODEPOINTS[$codepoint] ?? $codepoint`: the Kitty protocol
/// reports keypad keys with codepoints of their own.
fn keypad(codepoint: i64) -> i64 {
    match codepoint {
        57399..=57408 => codepoint - 57399 + 48, // 0 to 9
        57409 => 46,                             // .
        57410 => 47,                             // /
        57411 => 42,                             // *
        57412 => 45,                             // -
        57413 => 43,                             // +
        57415 => 61,                             // =
        57416 => 44,                             // ,
        57417 => CP_LEFT,
        57418 => CP_RIGHT,
        57419 => CP_UP,
        57420 => CP_DOWN,
        57421 => CP_PAGE_UP,
        57422 => CP_PAGE_DOWN,
        57423 => CP_HOME,
        57424 => CP_END,
        57425 => CP_INSERT,
        57426 => CP_DELETE,
        _ => codepoint,
    }
}

/// `parseEventType()`.
fn parse_event_type(event_type: Option<&[u8]>) -> KeyEventType {
    match event_type.map(php::php_int) {
        Some(2) => KeyEventType::Repeat,
        Some(3) => KeyEventType::Release,
        _ => KeyEventType::Press,
    }
}

/// `unshiftLetter()`: key ids name letters in lowercase, while xterm reports
/// the uppercase letter that Shift types.
fn unshift_letter(codepoint: i64, modifier: i64) -> i64 {
    if modifier & MOD_SHIFT != 0 && (65..=90).contains(&codepoint) {
        codepoint + 32
    } else {
        codepoint
    }
}

/// `isNonLatinLetterOrDigit()`: some scripts, like Thai, also have keys for
/// vowel signs, which are marks.
fn is_non_latin_letter_or_digit(codepoint: i64) -> bool {
    codepoint > 127
        && u32::try_from(codepoint)
            .ok()
            .and_then(char::from_u32)
            .is_some_and(php::is_non_latin_letter_or_digit)
}

/// `keyNameFromChar()`.
fn key_name_from_char(codepoint: i64) -> Option<Vec<u8>> {
    let byte = u8::try_from(codepoint).ok()?;
    (byte.is_ascii_digit() || byte.is_ascii_lowercase() || SYMBOL_KEYS.contains(&byte))
        .then(|| vec![byte])
}

/// The codepoint of the function key at `index` in `FUNCTION_KEYS`.
fn function_key_codepoint(index: usize) -> i64 {
    CP_F1 - i64::try_from(index).unwrap_or_default()
}

/// The index of a function key in `FUNCTION_KEYS`, from its codepoint.
fn function_key_index(codepoint: i64) -> Option<usize> {
    CP_F1
        .checked_sub(codepoint)
        .and_then(|index| usize::try_from(index).ok())
        .filter(|index| *index < FUNCTION_KEYS.len())
}

/// `keyNameFromCodepoint()`.
fn key_name_from_codepoint(codepoint: i64) -> Option<Vec<u8>> {
    let name = match codepoint {
        CP_ESCAPE => "escape",
        CP_TAB => "tab",
        CP_ENTER | CP_KP_ENTER => "enter",
        CP_SPACE => "space",
        CP_BACKSPACE => "backspace",
        CP_DELETE => "delete",
        CP_INSERT => "insert",
        CP_HOME => "home",
        CP_END => "end",
        CP_PAGE_UP => "page_up",
        CP_PAGE_DOWN => "page_down",
        CP_UP => "up",
        CP_DOWN => "down",
        CP_LEFT => "left",
        CP_RIGHT => "right",
        _ => match function_key_index(codepoint) {
            Some(index) => FUNCTION_KEYS[index],
            None => return key_name_from_char(codepoint),
        },
    };
    Some(name.as_bytes().to_vec())
}

/// `modsFromFlags()`: `None` when a modifier is set that has no key id.
fn mods_from_flags(modifier: i64) -> Option<Vec<&'static str>> {
    let effective = modifier & !LOCK_MASK;
    if effective & !(MOD_SHIFT | MOD_ALT | MOD_CTRL | MOD_CSI_ONLY) != 0 {
        return None;
    }
    Some(
        MODIFIER_NAMES
            .iter()
            .filter(|(_, bit)| effective & bit != 0)
            .map(|(name, _)| *name)
            .collect(),
    )
}

/// `LEGACY_SEQUENCE_KEY_IDS`.
fn legacy_sequence_key_id(data: &[u8]) -> Option<&'static str> {
    Some(match data {
        b"\x1bOA" => "up",
        b"\x1bOB" => "down",
        b"\x1bOC" => "right",
        b"\x1bOD" => "left",
        b"\x1bOH" => "home",
        b"\x1bOF" => "end",
        b"\x1b[E" | b"\x1bOE" => "clear",
        b"\x1bOe" => "ctrl+clear",
        b"\x1b[e" => "shift+clear",
        b"\x1b[2~" => "insert",
        b"\x1b[2$" => "shift+insert",
        b"\x1b[2^" => "ctrl+insert",
        b"\x1b[3$" => "shift+delete",
        b"\x1b[3^" => "ctrl+delete",
        b"\x1b[[5~" => "page_up",
        b"\x1b[[6~" => "page_down",
        b"\x1b[a" => "shift+up",
        b"\x1b[b" => "shift+down",
        b"\x1b[c" => "shift+right",
        b"\x1b[d" => "shift+left",
        b"\x1bOa" => "ctrl+up",
        b"\x1bOb" => "ctrl+down",
        b"\x1bOc" => "ctrl+right",
        b"\x1bOd" => "ctrl+left",
        b"\x1b[5$" => "shift+page_up",
        b"\x1b[6$" => "shift+page_down",
        b"\x1b[7$" => "shift+home",
        b"\x1b[8$" => "shift+end",
        b"\x1b[5^" => "ctrl+page_up",
        b"\x1b[6^" => "ctrl+page_down",
        b"\x1b[7^" => "ctrl+home",
        b"\x1b[8^" => "ctrl+end",
        b"\x1bOP" | b"\x1b[11~" | b"\x1b[[A" | b"\x1b[P" => "f1",
        b"\x1bOQ" | b"\x1b[12~" | b"\x1b[[B" | b"\x1b[Q" => "f2",
        b"\x1bOR" | b"\x1b[13~" | b"\x1b[[C" => "f3",
        b"\x1bOS" | b"\x1b[14~" | b"\x1b[[D" | b"\x1b[S" => "f4",
        b"\x1b[[E" | b"\x1b[15~" => "f5",
        b"\x1b[17~" => "f6",
        b"\x1b[18~" => "f7",
        b"\x1b[19~" => "f8",
        b"\x1b[20~" => "f9",
        b"\x1b[21~" => "f10",
        b"\x1b[23~" => "f11",
        b"\x1b[24~" => "f12",
        b"\x1bb" => "alt+left",
        b"\x1bf" => "alt+right",
        b"\x1bp" => "alt+up",
        b"\x1bn" => "alt+down",
        _ => return None,
    })
}

/// `LEGACY_KEY_SEQUENCES[$key]`.
fn legacy_key_sequences(key: &[u8]) -> &'static [&'static [u8]] {
    match key {
        b"up" => &[b"\x1b[A", b"\x1bOA"],
        b"down" => &[b"\x1b[B", b"\x1bOB"],
        b"right" => &[b"\x1b[C", b"\x1bOC"],
        b"left" => &[b"\x1b[D", b"\x1bOD"],
        b"home" => &[b"\x1b[H", b"\x1bOH", b"\x1b[1~", b"\x1b[7~"],
        b"end" => &[b"\x1b[F", b"\x1bOF", b"\x1b[4~", b"\x1b[8~"],
        b"insert" => &[b"\x1b[2~"],
        b"delete" => &[b"\x1b[3~"],
        b"page_up" => &[b"\x1b[5~", b"\x1b[[5~"],
        b"page_down" => &[b"\x1b[6~", b"\x1b[[6~"],
        b"clear" => &[b"\x1b[E", b"\x1bOE"],
        b"f1" => &[b"\x1bOP", b"\x1b[11~", b"\x1b[[A", b"\x1b[P"],
        b"f2" => &[b"\x1bOQ", b"\x1b[12~", b"\x1b[[B", b"\x1b[Q"],
        b"f3" => &[b"\x1bOR", b"\x1b[13~", b"\x1b[[C"],
        b"f4" => &[b"\x1bOS", b"\x1b[14~", b"\x1b[[D", b"\x1b[S"],
        b"f5" => &[b"\x1b[15~", b"\x1b[[E"],
        b"f6" => &[b"\x1b[17~"],
        b"f7" => &[b"\x1b[18~"],
        b"f8" => &[b"\x1b[19~"],
        b"f9" => &[b"\x1b[20~"],
        b"f10" => &[b"\x1b[21~"],
        b"f11" => &[b"\x1b[23~"],
        b"f12" => &[b"\x1b[24~"],
        _ => &[],
    }
}

/// `LEGACY_SHIFT_SEQUENCES[$key] ?? []`.
fn legacy_shift_sequences(key: &[u8]) -> &'static [&'static [u8]] {
    match key {
        b"up" => &[b"\x1b[a"],
        b"down" => &[b"\x1b[b"],
        b"right" => &[b"\x1b[c"],
        b"left" => &[b"\x1b[d"],
        b"clear" => &[b"\x1b[e"],
        b"insert" => &[b"\x1b[2$"],
        b"delete" => &[b"\x1b[3$"],
        b"page_up" => &[b"\x1b[5$"],
        b"page_down" => &[b"\x1b[6$"],
        b"home" => &[b"\x1b[7$"],
        b"end" => &[b"\x1b[8$"],
        _ => &[],
    }
}

/// `LEGACY_CTRL_SEQUENCES[$key] ?? []`.
fn legacy_ctrl_sequences(key: &[u8]) -> &'static [&'static [u8]] {
    match key {
        b"up" => &[b"\x1bOa"],
        b"down" => &[b"\x1bOb"],
        b"right" => &[b"\x1bOc"],
        b"left" => &[b"\x1bOd"],
        b"clear" => &[b"\x1bOe"],
        b"insert" => &[b"\x1b[2^"],
        b"delete" => &[b"\x1b[3^"],
        b"page_up" => &[b"\x1b[5^"],
        b"page_down" => &[b"\x1b[6^"],
        b"home" => &[b"\x1b[7^"],
        b"end" => &[b"\x1b[8^"],
        _ => &[],
    }
}

/// `matchesLegacySequence()`.
fn matches_legacy_sequence(data: &[u8], sequences: &[&[u8]]) -> bool {
    sequences.contains(&data)
}

/// `matchesLegacyModifierSequence()`.
fn matches_legacy_modifier_sequence(data: &[u8], key: &[u8], modifier: i64) -> bool {
    match modifier {
        MOD_SHIFT => matches_legacy_sequence(data, legacy_shift_sequences(key)),
        MOD_CTRL => matches_legacy_sequence(data, legacy_ctrl_sequences(key)),
        _ => false,
    }
}

/// `rawCtrlChar()`.
fn raw_ctrl_char(key: &[u8]) -> Option<u8> {
    let char = key.first()?.to_ascii_lowercase();
    match char {
        b'a'..=b'z' | b'[' | b'\\' | b']' | b'_' => Some(char & 0x1f),
        b'-' => Some(31),
        _ => None,
    }
}

/// What `parseKeyId()` returns.
struct KeyId {
    key: Vec<u8>,
    modifier: i64,
}

/// `isKeyName()`.
fn is_key_name(key: &[u8]) -> bool {
    if let [byte] = *key {
        return byte.is_ascii_lowercase() || byte.is_ascii_digit() || SYMBOL_KEYS.contains(&byte);
    }

    KEY_NAMES.iter().any(|name| name.as_bytes() == key)
}

/// `parseKeyId()`: `None` when the key id has no key, or names an unknown
/// modifier.
fn parse_key_id(key_id: &[u8]) -> Option<KeyId> {
    let lower = key_id.to_ascii_lowercase();
    let (key, parts): (Vec<u8>, Vec<&[u8]>) = if key_id == b"+" {
        // Special case: the '+' key itself, alone or behind modifiers
        (b"+".to_vec(), Vec::new())
    } else if let Some(mods) = lower.strip_suffix(b"++") {
        (b"+".to_vec(), mods.split(|b| *b == b'+').collect())
    } else {
        let mut parts: Vec<&[u8]> = lower.split(|b| *b == b'+').collect();
        let key = parts.pop().unwrap_or_default();
        if key.is_empty() {
            return None;
        }
        (key.to_vec(), parts)
    };
    let mut modifier = 0;
    for part in parts {
        // An unknown modifier must not match the bare key
        modifier |= MODIFIER_NAMES
            .iter()
            .find_map(|(name, bit)| (name.as_bytes() == part).then_some(*bit))?;
    }
    Some(KeyId { key, modifier })
}

impl KeyParser {
    /// `new KeyParser()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `setKittyProtocolActive()`.
    pub fn set_kitty_protocol_active(&self, active: bool) {
        self.kitty_protocol_active.set(active);
    }

    /// `isKittyProtocolActive()`.
    #[must_use]
    pub fn is_kitty_protocol_active(&self) -> bool {
        self.kitty_protocol_active.get()
    }

    /// Parse raw input and return the key identifier.
    #[must_use]
    pub fn parse(&self, data: &[u8]) -> Option<ParsedKey> {
        let (key, event_type) = self.parse_key(data)?;
        let modifiers = if let Some(mods) = key.strip_suffix(b"++") {
            // The '+' key behind modifiers, so only the modifiers are split off
            mods.split(|b| *b == b'+').map(<[u8]>::to_vec).collect()
        } else if key != b"+" && key.contains(&b'+') {
            let mut parts: Vec<Vec<u8>> = key.split(|b| *b == b'+').map(<[u8]>::to_vec).collect();
            parts.pop();
            parts
        } else {
            Vec::new()
        };
        Some(ParsedKey {
            key,
            modifiers,
            event_type,
        })
    }

    /// Check if input matches a key identifier.
    #[must_use]
    pub fn matches(&self, data: &[u8], key_id: &str) -> bool {
        !self.is_key_release(data) && self.matches_key(data, key_id.as_bytes())
    }

    /// `validateKeyId()` (internal upstream).
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when the key id has no key, names an
    /// unknown modifier or an unknown key.
    #[expect(clippy::unused_self, reason = "a method upstream")]
    pub fn validate_key_id(&self, key_id: &str) -> Result<()> {
        let Some(parsed) = parse_key_id(key_id.as_bytes()) else {
            return Err(Exception::InvalidArgument(format!(
                "Invalid key id \"{key_id}\": expected a key, optionally preceded by modifiers among \"{}\".",
                MODIFIER_NAMES.map(|(name, _)| name).join("\", \"")
            )));
        };

        if !is_key_name(&parsed.key) {
            return Err(Exception::InvalidArgument(format!(
                "Invalid key id \"{key_id}\": \"{}\" is not a key name, expected one of \"{}\", a letter, a digit or a symbol.",
                String::from_utf8_lossy(&parsed.key),
                KEY_NAMES.join("\", \"")
            )));
        }

        Ok(())
    }

    /// Return the text typed by a key event in the Kitty protocol or in
    /// xterm's modifyOtherKeys format, if any.
    ///
    /// Some terminals report keys that type text as escape sequences, like
    /// the digits and operators of the keypad or shifted letters.
    #[must_use]
    #[expect(clippy::unused_self, reason = "a method upstream")]
    pub fn decode_printable(&self, data: &[u8]) -> Option<String> {
        let (codepoint, shifted_key, modifiers, event_type) =
            if let Some((modifiers, codepoint)) = modify_other_keys(data) {
                // Same fields as in the Kitty format, without a shifted key as the code point is already the shifted one
                (codepoint, None, Some(modifiers), None)
            } else {
                let kitty = kitty_u(data)?;
                (
                    kitty.codepoint,
                    kitty.shifted_key,
                    kitty.modifiers,
                    kitty.event_type,
                )
            };

        let modifier = modifiers.map_or(1, php::php_int) - 1;
        // Only plain or shifted keys type text
        if modifier & !LOCK_MASK & !MOD_SHIFT != 0
            || parse_event_type(event_type) == KeyEventType::Release
        {
            return None;
        }

        let codepoint = keypad(match shifted_key {
            Some(shifted_key) if modifier & MOD_SHIFT != 0 => php::php_int(shifted_key),
            _ => php::php_int(codepoint),
        });

        // Control characters and the private use area of functional keys type nothing
        if codepoint < 32
            || (127..160).contains(&codepoint)
            || (57344..=63743).contains(&codepoint)
            || codepoint > 0x10_ffff
        {
            return None;
        }

        u32::try_from(codepoint)
            .ok()
            .and_then(char::from_u32)
            .map(String::from)
    }

    /// `isKeyRelease()`.
    #[must_use]
    #[expect(clippy::unused_self, reason = "a method upstream")]
    pub fn is_key_release(&self, data: &[u8]) -> bool {
        is_event(data, b'3')
    }

    /// `isKeyRepeat()`.
    #[must_use]
    #[expect(clippy::unused_self, reason = "a method upstream")]
    pub fn is_key_repeat(&self, data: &[u8]) -> bool {
        is_event(data, b'2')
    }

    /// `parseKey()`: the key identifier and event type.
    #[expect(clippy::too_many_lines, reason = "mirrors the PHP method")]
    fn parse_key(&self, data: &[u8]) -> Option<(Vec<u8>, KeyEventType)> {
        if data.is_empty() {
            return None;
        }
        let kitty_active = self.is_kitty_protocol_active();

        if kitty_active
            || (data.starts_with(b"\x1b[")
                && (data.ends_with(b"u") || data.contains(&b':') || data.contains(&b';')))
        {
            let mut kitty = self.parse_kitty_sequence(data);
            if let Some(kitty) = &mut kitty
                && let Some(shifted_symbol) = kitty.shifted_symbol
            {
                kitty.codepoint = shifted_symbol;
                kitty.modifier &= !MOD_SHIFT;
            }
            if let Some(kitty) = kitty
                && let Some(key_name) = key_name_from_codepoint(kitty.codepoint)
            {
                let mods = mods_from_flags(kitty.modifier)?;
                let mut key = Vec::new();
                for m in mods {
                    key.extend_from_slice(m.as_bytes());
                    key.push(b'+');
                }
                key.extend_from_slice(&key_name);
                return Some((key, kitty.event_type));
            }
        }

        let press = |key: &[u8]| Some((key.to_vec(), KeyEventType::Press));

        if kitty_active && (data == b"\x1b\r" || data == b"\n") {
            return press(b"shift+enter");
        }

        if let Some(key) = legacy_sequence_key_id(data) {
            return press(key.as_bytes());
        }

        let matched: Option<&[u8]> = match data {
            b"\x1b" => Some(b"escape"),
            b"\x1c" => Some(b"ctrl+\\"),
            b"\x1d" => Some(b"ctrl+]"),
            b"\x1f" => Some(b"ctrl+-"),
            b"\x1b\x1b" => Some(b"ctrl+alt+["),
            b"\x1b\x1c" => Some(b"ctrl+alt+\\"),
            b"\x1b\x1d" => Some(b"ctrl+alt+]"),
            b"\x1b\x1f" => Some(b"ctrl+alt+-"),
            b"\t" => Some(b"tab"),
            b"\r" | b"\x1bOM" => Some(b"enter"),
            b"\x00" => Some(b"ctrl+space"),
            b" " => Some(b"space"),
            b"\x7f" | b"\x08" => Some(b"backspace"),
            b"\x1b[Z" => Some(b"shift+tab"),
            b"\x1b\x7f" | b"\x1b\x08" => Some(b"alt+backspace"),
            b"\x1b[A" => Some(b"up"),
            b"\x1b[B" => Some(b"down"),
            b"\x1b[C" => Some(b"right"),
            b"\x1b[D" => Some(b"left"),
            b"\x1b[H" => Some(b"home"),
            b"\x1b[F" => Some(b"end"),
            b"\x1b[3~" => Some(b"delete"),
            b"\x1b[5~" => Some(b"page_up"),
            b"\x1b[6~" => Some(b"page_down"),
            _ => None,
        };
        if let Some(key) = matched {
            return press(key);
        }

        if !kitty_active && data == b"\n" {
            return press(b"enter");
        }
        if !kitty_active {
            let matched: Option<&[u8]> = match data {
                b"\x1b\r" => Some(b"alt+enter"),
                b"\x1b " => Some(b"alt+space"),
                b"\x1bB" => Some(b"alt+left"),
                b"\x1bF" => Some(b"alt+right"),
                _ => None,
            };
            if let Some(key) = matched {
                return press(key);
            }

            if let [0x1b, code] = *data {
                if (1..=26).contains(&code) {
                    return press(&[b"ctrl+alt+".as_slice(), &[code + 96]].concat());
                }
                if code.is_ascii_digit() || code.is_ascii_lowercase() || SYMBOL_KEYS.contains(&code)
                {
                    return press(&[b"alt+".as_slice(), &[code]].concat());
                }
                if code.is_ascii_uppercase() {
                    return press(
                        &[b"shift+alt+".as_slice(), &[code.to_ascii_lowercase()]].concat(),
                    );
                }
            }
        }

        if let [code] = *data {
            if (1..=26).contains(&code) {
                return press(&[b"ctrl+".as_slice(), &[code + 96]].concat());
            }
            if (32..=126).contains(&code) {
                return press(data);
            }
        }

        if data.len() > 1 && !data.starts_with(b"\x1b") {
            return press(data);
        }

        None
    }

    /// `parseKittySequence()`.
    fn parse_kitty_sequence(&self, data: &[u8]) -> Option<KittyKey> {
        if let Some((modifiers, codepoint)) = modify_other_keys(data) {
            let modifier = php::php_int(modifiers) - 1;
            let codepoint = php::php_int(codepoint);

            return Some(KittyKey {
                codepoint: unshift_letter(codepoint, modifier),
                modifier,
                event_type: KeyEventType::Press,
                // Some terminals report the unshifted key instead, so only symbols known to need Shift are taken for the typed one
                shifted_symbol: (modifier & MOD_SHIFT != 0
                    && u8::try_from(codepoint)
                        .is_ok_and(|byte| byte < 128 && SHIFTED_SYMBOL_KEYS.contains(&byte)))
                .then_some(codepoint),
            });
        }

        // Format: ESC [ codepoint[:shifted_key[:base_layout_key]] [;modifiers[:event_type]] u
        // Keys are resolved from the codepoint (logical key) and the symbol it types with Shift, so that Ctrl+W means Ctrl+W on every Latin layout.
        // Only a letter or a digit of another script, which no key id can name, is resolved from the base_layout_key (US QWERTY physical position).
        if let Some(kitty) = kitty_u(data) {
            let mut codepoint = keypad(php::php_int(kitty.codepoint));
            let modifier = kitty.modifiers.map_or(1, php::php_int) - 1;
            let event_type = parse_event_type(kitty.event_type);
            let shifted_key = kitty.shifted_key.map_or(0, php::php_int);

            // Without another modifier than Shift, the key types its own letter
            let base_layout_key = kitty.base_layout_key.map_or(0, php::php_int);
            if modifier & !LOCK_MASK & !MOD_SHIFT != 0
                && key_name_from_char(base_layout_key).is_some()
                && is_non_latin_letter_or_digit(codepoint)
            {
                codepoint = base_layout_key;
            }

            return Some(KittyKey {
                codepoint: unshift_letter(codepoint, modifier),
                modifier,
                event_type,
                // Letters are named with Shift, as "shift+a"
                shifted_symbol: (modifier & MOD_SHIFT != 0
                    && !(97..=122).contains(&shifted_key)
                    && key_name_from_char(shifted_key).is_some())
                .then_some(shifted_key),
            });
        }

        if let Some((modifiers, event_type, last)) = csi_modified(data, b"ABCD") {
            let codepoint = match last {
                b'A' => CP_UP,
                b'B' => CP_DOWN,
                b'C' => CP_RIGHT,
                _ => CP_LEFT,
            };
            return Some(KittyKey {
                codepoint,
                modifier: php::php_int(modifiers) - 1,
                event_type: parse_event_type(event_type),
                shifted_symbol: None,
            });
        }

        if let Some(csi) = csi(data, &[(b';', false), (b':', false)], b"~") {
            let key_num = php::php_int(csi.number);
            let modifier = csi.groups[0].map_or(1, php::php_int) - 1;
            let event_type = parse_event_type(csi.groups[1]);
            let codepoint = match key_num {
                2 => Some(CP_INSERT),
                3 => Some(CP_DELETE),
                5 => Some(CP_PAGE_UP),
                6 => Some(CP_PAGE_DOWN),
                7 => Some(CP_HOME),
                8 => Some(CP_END),
                _ => LEGACY_FUNCTION_KEY_CODES
                    .iter()
                    .position(|code| *code == key_num)
                    .map(function_key_codepoint),
            };
            if let Some(codepoint) = codepoint {
                return Some(KittyKey {
                    codepoint,
                    modifier,
                    event_type,
                    shifted_symbol: None,
                });
            }
        }

        // Kitty sends F3 as CSI 13~ because CSI 1;<mod> R is also a cursor position report
        if let Some((modifiers, event_type, last)) = csi_modified(data, b"PQRS")
            && (last != b'R' || !self.is_kitty_protocol_active())
            && let Some(index) = LEGACY_FUNCTION_KEY_LETTERS.iter().position(|l| *l == last)
        {
            return Some(KittyKey {
                codepoint: function_key_codepoint(index),
                modifier: php::php_int(modifiers) - 1,
                event_type: parse_event_type(event_type),
                shifted_symbol: None,
            });
        }

        let (modifiers, event_type, last) = csi_modified(data, b"HF")?;
        Some(KittyKey {
            codepoint: if last == b'H' { CP_HOME } else { CP_END },
            modifier: php::php_int(modifiers) - 1,
            event_type: parse_event_type(event_type),
            shifted_symbol: None,
        })
    }

    /// `matchesKittySequence()`.
    fn matches_kitty_sequence(
        &self,
        data: &[u8],
        expected_codepoint: i64,
        expected_modifier: i64,
    ) -> bool {
        let Some(parsed) = self.parse_kitty_sequence(data) else {
            return false;
        };

        let actual_mod = parsed.modifier & !LOCK_MASK;
        let expected_mod = expected_modifier & !LOCK_MASK;

        if actual_mod == expected_mod && parsed.codepoint == expected_codepoint {
            return true;
        }

        // Shift is part of typing the symbol, so "ctrl++" is Ctrl+Shift+= on a US layout
        parsed.shifted_symbol == Some(expected_codepoint) && actual_mod & !MOD_SHIFT == expected_mod
    }

    /// The `insert`, `delete`, `home`, `end`, `page_up` and `page_down` cases of `matchesKey()`.
    fn matches_functional(&self, data: &[u8], key: &[u8], codepoint: i64, modifier: i64) -> bool {
        if modifier == 0 {
            return matches_legacy_sequence(data, legacy_key_sequences(key))
                || self.matches_kitty_sequence(data, codepoint, 0);
        }
        matches_legacy_modifier_sequence(data, key, modifier)
            || self.matches_kitty_sequence(data, codepoint, modifier)
    }

    /// `matchesCsiOnlyKey()`: a key behind super, hyper or meta, which no
    /// legacy encoding can carry.
    fn matches_csi_only_key(&self, data: &[u8], key: &[u8], modifier: i64) -> bool {
        let codepoint = match key {
            b"escape" | b"esc" => CP_ESCAPE,
            b"tab" => CP_TAB,
            b"enter" | b"return" => CP_ENTER,
            b"space" => CP_SPACE,
            b"backspace" => CP_BACKSPACE,
            b"delete" => CP_DELETE,
            b"insert" => CP_INSERT,
            b"page_up" => CP_PAGE_UP,
            b"page_down" => CP_PAGE_DOWN,
            b"home" => CP_HOME,
            b"end" => CP_END,
            b"up" => CP_UP,
            b"down" => CP_DOWN,
            b"left" => CP_LEFT,
            b"right" => CP_RIGHT,
            _ => {
                // Only a key that parse() can name, so that "super+kp_enter" matches nothing, as "kp_enter" does
                if let Some(index) = FUNCTION_KEYS.iter().position(|name| name.as_bytes() == key) {
                    function_key_codepoint(index)
                } else if let [byte] = *key
                    && key_name_from_char(i64::from(byte)).is_some()
                {
                    i64::from(byte)
                } else {
                    return false;
                }
            }
        };

        self.matches_kitty_sequence(data, codepoint, modifier)
            || (codepoint == CP_ENTER && self.matches_kitty_sequence(data, CP_KP_ENTER, modifier))
    }

    /// `matchesKey()`.
    #[expect(
        clippy::too_many_lines,
        reason = "mirrors the switch of the PHP method"
    )]
    fn matches_key(&self, data: &[u8], key_id: &[u8]) -> bool {
        let Some(KeyId { key, modifier }) = parse_key_id(key_id) else {
            return false;
        };
        let kitty_active = self.is_kitty_protocol_active();
        let ctrl = modifier & MOD_CTRL != 0;
        let shift = modifier & MOD_SHIFT != 0;
        let alt = modifier & MOD_ALT != 0;

        if modifier & MOD_CSI_ONLY != 0 {
            return self.matches_csi_only_key(data, &key, modifier);
        }

        let only_alt = alt && !ctrl && !shift;
        let only_ctrl = ctrl && !alt && !shift;
        let only_shift = shift && !ctrl && !alt;

        match key.as_slice() {
            b"escape" | b"esc" => {
                if modifier != 0 {
                    // No legacy byte carries a modified escape: "\x1b\x1b" is also two escape presses
                    return self.matches_kitty_sequence(data, CP_ESCAPE, modifier);
                }
                return data == b"\x1b" || self.matches_kitty_sequence(data, CP_ESCAPE, 0);
            }
            b"space" => {
                if !kitty_active {
                    if only_ctrl && data == b"\x00" {
                        return true;
                    }
                    if only_alt && data == b"\x1b " {
                        return true;
                    }
                }
                if modifier == 0 {
                    return data == b" " || self.matches_kitty_sequence(data, CP_SPACE, 0);
                }
                return self.matches_kitty_sequence(data, CP_SPACE, modifier);
            }
            b"tab" => {
                if only_shift {
                    return data == b"\x1b[Z"
                        || self.matches_kitty_sequence(data, CP_TAB, MOD_SHIFT);
                }
                if modifier == 0 {
                    return data == b"\t" || self.matches_kitty_sequence(data, CP_TAB, 0);
                }
                return self.matches_kitty_sequence(data, CP_TAB, modifier);
            }
            b"enter" | b"return" => {
                if only_shift {
                    if self.matches_kitty_sequence(data, CP_ENTER, MOD_SHIFT)
                        || self.matches_kitty_sequence(data, CP_KP_ENTER, MOD_SHIFT)
                    {
                        return true;
                    }
                    return kitty_active && (data == b"\x1b\r" || data == b"\n");
                }
                if only_alt {
                    if self.matches_kitty_sequence(data, CP_ENTER, MOD_ALT)
                        || self.matches_kitty_sequence(data, CP_KP_ENTER, MOD_ALT)
                    {
                        return true;
                    }
                    return !kitty_active && data == b"\x1b\r";
                }
                if modifier == 0 {
                    return data == b"\r"
                        || (!kitty_active && data == b"\n")
                        || data == b"\x1bOM"
                        || self.matches_kitty_sequence(data, CP_ENTER, 0)
                        || self.matches_kitty_sequence(data, CP_KP_ENTER, 0);
                }
                return self.matches_kitty_sequence(data, CP_ENTER, modifier)
                    || self.matches_kitty_sequence(data, CP_KP_ENTER, modifier);
            }
            b"backspace" => {
                if only_alt {
                    if data == b"\x1b\x7f" || data == b"\x1b\x08" {
                        return true;
                    }
                    return self.matches_kitty_sequence(data, CP_BACKSPACE, MOD_ALT);
                }
                if modifier == 0 {
                    return data == b"\x7f"
                        || data == b"\x08"
                        || self.matches_kitty_sequence(data, CP_BACKSPACE, 0);
                }
                return self.matches_kitty_sequence(data, CP_BACKSPACE, modifier);
            }
            b"insert" => return self.matches_functional(data, &key, CP_INSERT, modifier),
            b"delete" => return self.matches_functional(data, &key, CP_DELETE, modifier),
            b"clear" => {
                if modifier == 0 {
                    return matches_legacy_sequence(data, legacy_key_sequences(&key));
                }
                return matches_legacy_modifier_sequence(data, &key, modifier);
            }
            b"home" => return self.matches_functional(data, &key, CP_HOME, modifier),
            b"end" => return self.matches_functional(data, &key, CP_END, modifier),
            b"page_up" => return self.matches_functional(data, &key, CP_PAGE_UP, modifier),
            b"page_down" => return self.matches_functional(data, &key, CP_PAGE_DOWN, modifier),
            b"up" => {
                if only_alt {
                    return data == b"\x1bp" || self.matches_kitty_sequence(data, CP_UP, MOD_ALT);
                }
                return self.matches_functional(data, &key, CP_UP, modifier);
            }
            b"down" => {
                if only_alt {
                    return data == b"\x1bn" || self.matches_kitty_sequence(data, CP_DOWN, MOD_ALT);
                }
                return self.matches_functional(data, &key, CP_DOWN, modifier);
            }
            b"left" | b"right" => {
                let (codepoint, csi_alt, legacy_alt, esc_alt, csi_ctrl): (
                    i64,
                    &[u8],
                    &[u8],
                    &[u8],
                    &[u8],
                ) = if key == b"left" {
                    (CP_LEFT, b"\x1b[1;3D", b"\x1bB", b"\x1bb", b"\x1b[1;5D")
                } else {
                    (CP_RIGHT, b"\x1b[1;3C", b"\x1bF", b"\x1bf", b"\x1b[1;5C")
                };
                if only_alt {
                    return data == csi_alt
                        || (!kitty_active && data == legacy_alt)
                        || data == esc_alt
                        || self.matches_kitty_sequence(data, codepoint, MOD_ALT);
                }
                if only_ctrl {
                    return data == csi_ctrl
                        || matches_legacy_modifier_sequence(data, &key, MOD_CTRL)
                        || self.matches_kitty_sequence(data, codepoint, MOD_CTRL);
                }
                return self.matches_functional(data, &key, codepoint, modifier);
            }
            _ => {}
        }

        if let Some(index) = FUNCTION_KEYS.iter().position(|name| name.as_bytes() == key) {
            let codepoint = function_key_codepoint(index);
            if modifier == 0 {
                return matches_legacy_sequence(data, legacy_key_sequences(&key))
                    || self.matches_kitty_sequence(data, codepoint, 0);
            }
            return self.matches_kitty_sequence(data, codepoint, modifier);
        }

        let [byte] = *key.as_slice() else {
            return false;
        };
        if !is_key_name(&key) {
            return false;
        }
        let codepoint = i64::from(byte);
        let raw_ctrl = raw_ctrl_char(&key);

        if ctrl && alt && !shift && !kitty_active && raw_ctrl.is_some_and(|raw| data == [0x1b, raw])
        {
            return true;
        }

        if only_alt && !kitty_active && data == [0x1b, byte] {
            return true;
        }

        if alt
            && shift
            && !ctrl
            && !kitty_active
            && byte.is_ascii_lowercase()
            && data == [0x1b, byte.to_ascii_uppercase()]
        {
            return true;
        }

        if only_ctrl {
            if raw_ctrl.is_some_and(|raw| data == [raw]) {
                return true;
            }
            return self.matches_kitty_sequence(data, codepoint, MOD_CTRL);
        }

        if ctrl && shift && !alt {
            return self.matches_kitty_sequence(data, codepoint, MOD_SHIFT + MOD_CTRL);
        }

        if only_shift {
            // Only letters have a layout independent shifted byte; the
            // shifted form of a digit or a symbol depends on the layout.
            if byte.is_ascii_lowercase() && data == [byte.to_ascii_uppercase()] {
                return true;
            }
            return self.matches_kitty_sequence(data, codepoint, MOD_SHIFT);
        }

        if modifier != 0 {
            return self.matches_kitty_sequence(data, codepoint, modifier);
        }

        data == key || self.matches_kitty_sequence(data, codepoint, 0)
    }
}
