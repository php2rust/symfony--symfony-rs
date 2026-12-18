//! `Symfony\Component\Tui\Widget\BracketedPasteTrait`: collects the text
//! a terminal sends between the bracketed-paste markers `ESC[200~` and
//! `ESC[201~`, across input chunks.
//!
//! Upstream: symfony/tui Widget/BracketedPasteTrait.php

use std::cell::RefCell;

/// The start marker.
const PASTE_START: &[u8] = b"\x1b[200~";

/// The end marker.
const PASTE_END: &[u8] = b"\x1b[201~";

/// `BracketedPasteTrait::MAX_PASTE_BYTES`: a paste larger than this is
/// dropped.
pub const MAX_PASTE_BYTES: usize = 16 * 1024 * 1024;

/// `BracketedPasteTrait::PASTE_OVERFLOW_MESSAGE`: returned in place of a
/// paste over the limit.
pub const PASTE_OVERFLOW_MESSAGE: &[u8] = b"[paste exceeded 16 MiB limit]";

/// `$inPaste` and `$pasteOverflowed`: whether a paste is open, and whether
/// it went over the limit.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Paste {
    #[default]
    Closed,
    Open,
    Overflowed,
}

/// The state of a paste in progress.
#[derive(Debug, Default)]
struct PasteState {
    paste: Paste,
    paste_buffer: Vec<u8>,
    paste_end_marker_buffer: Vec<u8>,
}

/// `BracketedPasteTrait`: the state a widget holds, behind a cell, as the
/// widget's methods take `&self`.
#[derive(Debug, Default)]
pub struct BracketedPasteTrait {
    state: RefCell<PasteState>,
}

/// `strpos($haystack, $needle)`.
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

impl BracketedPasteTrait {
    /// `isBufferingPaste()`: whether a paste is open.
    #[must_use]
    pub fn is_buffering_paste(&self) -> bool {
        self.state.borrow().paste != Paste::Closed
    }

    /// `processBracketedPaste()`: take the paste bytes out of `data`.
    ///
    /// Returns the pasted text once its end marker arrives (or the overflow
    /// notice when it went over the limit), else `None`. `data` keeps the
    /// bytes before the start marker and after the end marker: the input
    /// that is not part of the paste.
    pub fn process_bracketed_paste(&self, data: &mut Vec<u8>) -> Option<Vec<u8>> {
        let mut state = self.state.borrow_mut();
        let mut prefix = Vec::new();

        if state.paste == Paste::Closed {
            let start = find(data, PASTE_START)?;
            prefix = data[..start].to_vec();
            data.drain(..start + PASTE_START.len());
            state.paste = Paste::Open;
            state.paste_buffer.clear();
            state.paste_end_marker_buffer.clear();
        }

        // A partial end marker held back from the previous chunk.
        if !state.paste_end_marker_buffer.is_empty() {
            let mut held = std::mem::take(&mut state.paste_end_marker_buffer);
            held.append(data);
            *data = held;
        }

        if let Some(end_index) = find(data, PASTE_END) {
            let pasted_text = if state.paste == Paste::Overflowed {
                None
            } else {
                state.paste_buffer.extend_from_slice(&data[..end_index]);
                Some(std::mem::take(&mut state.paste_buffer))
            };
            state.paste = Paste::Closed;
            state.paste_buffer.clear();
            state.paste_end_marker_buffer.clear();
            prefix.extend_from_slice(&data[end_index + PASTE_END.len()..]);
            *data = prefix;

            return pasted_text;
        }

        // The chunk may end with the start of the end marker: hold it back
        // for the next chunk.
        let hold = (1..=PASTE_END.len().saturating_sub(1).min(data.len()))
            .rev()
            .find(|&n| PASTE_END.starts_with(&data[data.len() - n..]))
            .unwrap_or(0);

        let chunk_end = data.len() - hold;
        state.paste_end_marker_buffer = data[chunk_end..].to_vec();
        data.truncate(chunk_end);
        let chunk = std::mem::replace(data, prefix);

        if state.paste == Paste::Overflowed {
            return None;
        }

        state.paste_buffer.extend_from_slice(&chunk);

        // Cap reached without an end marker: discard the content and stop
        // accumulating, as a defense against unbounded buffering from a
        // missing/spoofed end marker. Returns a visible overflow notice in
        // place of the partial content so the caller can show the user why
        // their paste did not land. The paste stays open, because the terminal
        // is still sending it and the rest of it must not be handled as key
        // input.
        if state.paste_buffer.len() > MAX_PASTE_BYTES {
            state.paste_buffer.clear();
            state.paste = Paste::Overflowed;
            return Some(PASTE_OVERFLOW_MESSAGE.to_vec());
        }

        None
    }
}
