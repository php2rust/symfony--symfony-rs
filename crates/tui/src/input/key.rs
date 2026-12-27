//! `Symfony\Component\Tui\Input\Key`: constants and helpers for key
//! identifiers.
//!
//! Upstream: symfony/tui Input/Key.php

// Special keys
/// `Key::ESCAPE`.
pub const ESCAPE: &str = "escape";
/// `Key::ENTER`.
pub const ENTER: &str = "enter";
/// `Key::TAB`.
pub const TAB: &str = "tab";
/// `Key::SPACE`.
pub const SPACE: &str = "space";
/// `Key::BACKSPACE`.
pub const BACKSPACE: &str = "backspace";
/// `Key::DELETE`.
pub const DELETE: &str = "delete";
/// `Key::INSERT`.
pub const INSERT: &str = "insert";
/// `Key::HOME`.
pub const HOME: &str = "home";
/// `Key::END`.
pub const END: &str = "end";
/// `Key::PAGE_UP`.
pub const PAGE_UP: &str = "page_up";
/// `Key::PAGE_DOWN`.
pub const PAGE_DOWN: &str = "page_down";

// Arrow keys
/// `Key::UP`.
pub const UP: &str = "up";
/// `Key::DOWN`.
pub const DOWN: &str = "down";
/// `Key::LEFT`.
pub const LEFT: &str = "left";
/// `Key::RIGHT`.
pub const RIGHT: &str = "right";

// Function keys
/// `Key::F1`.
pub const F1: &str = "f1";
/// `Key::F2`.
pub const F2: &str = "f2";
/// `Key::F3`.
pub const F3: &str = "f3";
/// `Key::F4`.
pub const F4: &str = "f4";
/// `Key::F5`.
pub const F5: &str = "f5";
/// `Key::F6`.
pub const F6: &str = "f6";
/// `Key::F7`.
pub const F7: &str = "f7";
/// `Key::F8`.
pub const F8: &str = "f8";
/// `Key::F9`.
pub const F9: &str = "f9";
/// `Key::F10`.
pub const F10: &str = "f10";
/// `Key::F11`.
pub const F11: &str = "f11";
/// `Key::F12`.
pub const F12: &str = "f12";

/// `Key::LABELS`.
const LABELS: [(&str, &str); 15] = [
    (ESCAPE, "Esc"),
    (ENTER, "↵"),
    (TAB, "Tab"),
    (SPACE, "Space"),
    (BACKSPACE, "⌫"),
    (DELETE, "Del"),
    (INSERT, "Ins"),
    (HOME, "Home"),
    (END, "End"),
    (PAGE_UP, "⇞"),
    (PAGE_DOWN, "⇟"),
    (UP, "▲"),
    (DOWN, "▼"),
    (LEFT, "◀"),
    (RIGHT, "▶"),
];

/// `self::LABELS[$key] ?? null`.
fn special_label(key: &str) -> Option<&'static str> {
    LABELS
        .iter()
        .find_map(|(name, label)| (*name == key).then_some(*label))
}

/// `$prefix.strtolower($key)`: PHP's `strtolower()` only changes ASCII.
fn with_prefix(prefix: &str, key: &str) -> String {
    format!("{prefix}{}", key.to_ascii_lowercase())
}

/// `Key::ctrl()`.
#[must_use]
pub fn ctrl(key: &str) -> String {
    with_prefix("ctrl+", key)
}

/// `Key::shift()`.
#[must_use]
pub fn shift(key: &str) -> String {
    with_prefix("shift+", key)
}

/// `Key::alt()`.
#[must_use]
pub fn alt(key: &str) -> String {
    with_prefix("alt+", key)
}

/// `Key::super()`.
#[must_use]
pub fn super_(key: &str) -> String {
    with_prefix("super+", key)
}

/// `Key::ctrlShift()`.
#[must_use]
pub fn ctrl_shift(key: &str) -> String {
    with_prefix("ctrl+shift+", key)
}

/// `Key::ctrlAlt()`.
#[must_use]
pub fn ctrl_alt(key: &str) -> String {
    with_prefix("ctrl+alt+", key)
}

/// `Key::shiftAlt()`.
#[must_use]
pub fn shift_alt(key: &str) -> String {
    with_prefix("shift+alt+", key)
}

/// `Key::ctrlShiftAlt()`.
#[must_use]
pub fn ctrl_shift_alt(key: &str) -> String {
    with_prefix("ctrl+shift+alt+", key)
}

/// `Key::label()`: a human-readable display label for a key identifier,
/// for example "▲" for [`UP`] or "Ctrl+C" for `ctrl("c")`.
#[must_use]
pub fn label(key: &str) -> String {
    if let Some(label) = special_label(key) {
        return label.to_owned();
    }

    key.split('+')
        .map(|part| match part {
            "ctrl" => "Ctrl".to_owned(),
            "shift" => "Shift".to_owned(),
            "alt" => "Alt".to_owned(),
            "super" => "Super".to_owned(),
            "hyper" => "Hyper".to_owned(),
            "meta" => "Meta".to_owned(),
            _ => special_label(part).map_or_else(|| part.to_uppercase(), str::to_owned),
        })
        .collect::<Vec<_>>()
        .join("+")
}
