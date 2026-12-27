//! Port of `Symfony\Component\Tui\Input\StdinBuffer`: buffers and splits
//! batched stdin input into individual sequences, so components receive
//! single key events. Also handles bracketed paste mode.
//!
//! Upstream: symfony/tui Input/StdinBuffer.php

#![expect(
    clippy::disallowed_types,
    reason = "the buffer shares the event dispatcher of its terminal"
)]

use std::fmt;
use std::rc::Rc;

use crate::event::{EventDispatcher, PasteCompletedEvent, PasteStartedEvent};

const MAX_PASTE_BYTES: usize = 16 * 1024 * 1024;
const MAX_PENDING_BYTES: usize = 1024 * 1024;
const PASTE_OVERFLOW_MESSAGE: &[u8] = b"[paste exceeded 16 MiB limit]";
const PASTE_START: &[u8] = b"\x1b[200~";
const PASTE_END: &[u8] = b"\x1b[201~";

/// A callback taking one sequence or one paste.
type Callback = Box<dyn FnMut(&[u8])>;

/// `StdinBuffer`.
#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the two flags of the PHP class"
)]
pub struct StdinBuffer {
    buffer: Vec<u8>,
    on_data: Option<Callback>,
    on_paste: Option<Callback>,
    in_paste: bool,
    paste_overflowed: bool,
    paste_buffer: Vec<u8>,
    event_dispatcher: Option<Rc<EventDispatcher>>,
}

impl fmt::Debug for StdinBuffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StdinBuffer")
            .field("buffer", &self.buffer)
            .field("in_paste", &self.in_paste)
            .field("paste_overflowed", &self.paste_overflowed)
            .field("paste_buffer_len", &self.paste_buffer.len())
            .finish_non_exhaustive()
    }
}

impl StdinBuffer {
    /// `new StdinBuffer()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `new StdinBuffer($eventDispatcher)`.
    #[must_use]
    pub fn with_event_dispatcher(event_dispatcher: Rc<EventDispatcher>) -> Self {
        Self {
            event_dispatcher: Some(event_dispatcher),
            ..Self::default()
        }
    }

    /// Sets the callback for individual key sequences.
    pub fn on_data(&mut self, callback: impl FnMut(&[u8]) + 'static) {
        self.on_data = Some(Box::new(callback));
    }

    /// Sets the callback for paste content.
    pub fn on_paste(&mut self, callback: impl FnMut(&[u8]) + 'static) {
        self.on_paste = Some(Box::new(callback));
    }

    fn emit_data(&mut self, sequence: &[u8]) {
        if let Some(on_data) = &mut self.on_data {
            on_data(sequence);
        }
    }

    fn emit_paste(&mut self, content: &[u8]) {
        if let Some(on_paste) = &mut self.on_paste {
            on_paste(content);
        }
    }

    /// `completePaste()`.
    fn complete_paste(&mut self, content: Option<&[u8]>) {
        if let Some(content) = content {
            self.emit_paste(content);
        }
        if let Some(event_dispatcher) = &self.event_dispatcher {
            event_dispatcher.dispatch(&mut PasteCompletedEvent);
        }
    }

    /// Processes incoming data and emits individual sequences.
    pub fn process(&mut self, data: &[u8]) {
        // Handle high-byte meta encoding: some terminals (e.g. macOS Terminal.app
        // with "Use Option as Meta key") send Alt+key as a single byte with the
        // high bit set (byte | 0x80) instead of the standard ESC + key sequence.
        // Convert single high bytes to ESC + (byte & 0x7F) to normalize input.
        // A byte that goes into an open paste, or that continues a UTF-8 character started by a previous read, is kept as is.
        if let [byte] = *data
            && byte > 127
            && !self.in_paste
            && !self.continues_utf8_character(byte)
        {
            self.buffer.extend_from_slice(&[0x1b, byte - 128]);
        } else {
            self.buffer.extend_from_slice(data);
        }

        while !self.buffer.is_empty() {
            // Drop a CSI sequence that has parameters, other than a key of rxvt, when a byte that cannot be part of it comes next: its end got lost, and this byte starts another input
            if !self.in_paste
                && let Some(lost) = lost_csi_sequence(&self.buffer)
            {
                self.buffer.drain(..lost);
            }

            // Check for bracketed paste start. While a paste is running the
            // marker is content, not a new paste: the end marker is the only
            // thing that closes it.
            if !self.in_paste && self.buffer.starts_with(PASTE_START) {
                self.in_paste = true;
                self.paste_buffer.clear();
                self.buffer.drain(..PASTE_START.len());
                if let Some(event_dispatcher) = &self.event_dispatcher {
                    event_dispatcher.dispatch(&mut PasteStartedEvent);
                }
                continue;
            }

            // If in paste mode, accumulate until end marker
            if self.in_paste {
                if let Some(end_pos) = find(&self.buffer, PASTE_END) {
                    let content = if self.paste_overflowed {
                        None
                    } else {
                        self.paste_buffer.extend_from_slice(&self.buffer[..end_pos]);
                        Some(std::mem::take(&mut self.paste_buffer))
                    };

                    self.buffer.drain(..end_pos + PASTE_END.len());
                    self.in_paste = false;
                    self.paste_overflowed = false;
                    self.paste_buffer.clear();

                    self.complete_paste(content.as_deref());
                } else {
                    // Still waiting for the end marker. A read can split it, so
                    // hold back a trailing part of it instead of moving it into
                    // the content, where it can no longer close the paste.
                    let hold = (1..=self.buffer.len().min(5))
                        .rev()
                        .find(|&n| PASTE_END.starts_with(&self.buffer[self.buffer.len() - n..]))
                        .unwrap_or(0);

                    let chunk: Vec<u8> = self.buffer.drain(..self.buffer.len() - hold).collect();

                    if !self.paste_overflowed {
                        self.paste_buffer.extend_from_slice(&chunk);

                        // Cap reached without an end marker: discard the
                        // content and stop accumulating, as a defense against
                        // unbounded buffering from a missing/spoofed end
                        // marker. The paste stays open, because the terminal
                        // is still sending it and the rest of it must not be
                        // delivered as key events. A visible overflow notice
                        // goes out through the paste callback so the user can
                        // see why their paste did not land. The check has to
                        // run on the held path too: a writer that ends every
                        // chunk with a byte of the end marker would otherwise
                        // never reach it.
                        if self.paste_buffer.len() > MAX_PASTE_BYTES {
                            self.paste_buffer = Vec::new();
                            self.paste_overflowed = true;
                            self.emit_paste(PASTE_OVERFLOW_MESSAGE);
                        }
                    }

                    if 0 < hold {
                        break;
                    }
                }
                continue;
            }

            // Try to extract a complete sequence
            let Some(sequence) = self.extract_sequence() else {
                // Buffer might contain incomplete sequence, wait for more data.
                // If we cross the cap without producing a complete sequence
                // (e.g. unterminated OSC/DCS), discard the pending buffer
                // silently to bound memory.
                if self.buffer.len() > MAX_PENDING_BYTES {
                    self.buffer.clear();
                }
                break;
            };

            self.emit_data(&sequence);
        }
    }

    /// Any remaining buffered data.
    pub fn get_buffer(&self) -> &[u8] {
        &self.buffer
    }

    /// Clears the buffer.
    pub fn clear(&mut self) {
        let was_in_paste = self.in_paste;
        self.buffer.clear();
        self.paste_buffer.clear();
        self.in_paste = false;
        self.paste_overflowed = false;

        if was_in_paste {
            self.complete_paste(None);
        }
    }

    /// Flushes any pending data in the buffer.
    ///
    /// This is used when no more input is expected (e.g., end of test input).
    /// A standalone ESC that was waiting for more characters will be emitted.
    pub fn flush(&mut self) {
        // If we have a single ESC waiting, emit it as a standalone Escape key.
        // While a paste is open that ESC is the start of a held end marker
        // instead, and emitting it would leave the paste with no way to close.
        if !self.in_paste && self.buffer == b"\x1b" && self.on_data.is_some() {
            self.emit_data(b"\x1b");
            self.buffer.clear();
        }
    }

    /// Emits an escape sequence that is still incomplete once no more bytes
    /// are expected for it.
    ///
    /// A legacy terminal sends Alt+key as ESC followed by the key, so Alt+],
    /// Alt+Shift+P and Alt+_ look like the start of an OSC, DCS or APC
    /// sequence that never gets its terminator. The ESC and the byte after it
    /// are emitted as the bytes of that Alt key, and the bytes behind them are
    /// processed as input again.
    ///
    /// A CSI sequence that has parameters is no Alt key: it was split on its
    /// way, and is kept for the rest of it, until `drop_pending()`.
    pub fn flush_pending(&mut self) {
        loop {
            if self.in_paste || self.on_data.is_none() || !self.buffer.starts_with(b"\x1b") {
                return;
            }

            if let [0x1b, b'[', 0x30..=0x3f, ..] = self.buffer[..] {
                return;
            }

            let len = self.buffer.len().min(2);
            let sequence: Vec<u8> = self.buffer.drain(..len).collect();
            self.emit_data(&sequence);

            self.process(b"");
        }
    }

    /// Drops an escape sequence that `flush_pending()` kept, once the rest of
    /// it is not coming anymore.
    pub fn drop_pending(&mut self) {
        if !self.in_paste && self.buffer.starts_with(b"\x1b") {
            self.buffer.clear();
        }
    }

    /// Extracts a complete sequence from the buffer.
    fn extract_sequence(&mut self) -> Option<Vec<u8>> {
        let &first = self.buffer.first()?;

        // Regular printable ASCII character
        if 0x1b != first {
            // Check for multi-byte UTF-8
            if first >= 0x80 {
                let len = utf8_char_length(first);
                if self.buffer.len() >= len {
                    return Some(self.take(len));
                }

                // Incomplete UTF-8 sequence
                return None;
            }

            return Some(self.take(1));
        }

        // ESC sequence: might be incomplete, or just ESC key
        let &second = self.buffer.get(1)?;

        // ESC ESC (double escape) - need to look ahead to determine behavior
        if 0x1b == second {
            // Need at least 3 chars to decide
            let &third = self.buffer.get(2)?;

            // If third char starts a CSI or SS3 sequence, emit first ESC and continue
            // This handles: ESC ESC [ ... or ESC ESC O ...
            if b'[' == third || b'O' == third {
                return Some(self.take(1));
            }

            // Otherwise it's a double-escape followed by something else
            return Some(self.take(2));
        }

        // Sequence type dispatch based on second byte:
        // CSI (ESC [), SS3 (ESC O), OSC (ESC ]), DCS (ESC P), APC (ESC _)
        match second {
            b'[' => self.extract_csi_sequence(),
            b'O' => self.extract_ss3_sequence(),
            // APC uses the same terminator rules as OSC
            b']' | b'_' => self.extract_osc_sequence(),
            b'P' => self.extract_dcs_sequence(),
            // Alt+key or Ctrl+Alt+key: ESC followed by any non-ESC byte that
            // isn't a sequence initiator. This covers Alt+letter,
            // Alt+Backspace (\x1b\x7f), Alt+Space (\x1b\x20), Alt+Enter
            // (\x1b\r), Ctrl+Alt+] (\x1b\x1d), etc.
            _ => Some(self.take(2)),
        }
    }

    /// The first `len` bytes, taken off the buffer.
    fn take(&mut self, len: usize) -> Vec<u8> {
        self.buffer.drain(..len).collect()
    }

    /// Extracts a CSI sequence (ESC [ ... terminator).
    fn extract_csi_sequence(&mut self) -> Option<Vec<u8>> {
        let len = self.buffer.len();

        // Old-style mouse sequence: ESC [ M + 3 bytes
        if len >= 3 && b'M' == self.buffer[2] {
            if len < 6 {
                return None;
            }

            return Some(self.take(6));
        }

        // The Linux console sends F1 to F5 as ESC [ [ and a letter, so the second "[" is not a terminator
        let start = if len > 2 && b'[' == self.buffer[2] {
            3
        } else {
            2
        };
        for i in start..len {
            let char = self.buffer[i];

            // CSI terminators: @ through ~, and the "$" that rxvt sends after a number for Shift with a key like Delete
            if (b'@'..=b'~').contains(&char)
                || (b'$' == char
                    && 2 < i
                    && self.buffer[2..]
                        .iter()
                        .take_while(|b| b.is_ascii_digit())
                        .count()
                        == i - 2)
            {
                return Some(self.take(i + 1));
            }

            // Invalid character in CSI sequence
            if !(b' '..=b'?').contains(&char) {
                // Malformed sequence, just return what we have
                return Some(self.take(1));
            }
        }

        // Incomplete sequence
        None
    }

    /// Extracts an SS3 sequence (ESC O letter).
    fn extract_ss3_sequence(&mut self) -> Option<Vec<u8>> {
        (self.buffer.len() >= 3).then(|| self.take(3))
    }

    /// Extracts an OSC sequence (ESC ] ... BEL or ESC ] ... ST).
    fn extract_osc_sequence(&mut self) -> Option<Vec<u8>> {
        for i in 2..self.buffer.len() {
            // BEL terminator
            if 0x07 == self.buffer[i] {
                return Some(self.take(i + 1));
            }

            // ST terminator (ESC \)
            if self.buffer[i..].starts_with(b"\x1b\\") {
                return Some(self.take(i + 2));
            }
        }

        // Incomplete sequence
        None
    }

    /// Extracts a DCS sequence (ESC P ... ST).
    fn extract_dcs_sequence(&mut self) -> Option<Vec<u8>> {
        let end = (2..self.buffer.len()).find(|&i| self.buffer[i..].starts_with(b"\x1b\\"))?;
        Some(self.take(end + 2))
    }

    /// Whether the byte continues the UTF-8 character that the buffer is
    /// waiting for.
    fn continues_utf8_character(&self, byte: u8) -> bool {
        0x80 == (byte & 0xc0) && self.buffer.first().is_some_and(|&b| b >= 0xc0)
    }
}

/// The expected length of a UTF-8 character from its first byte.
fn utf8_char_length(first: u8) -> usize {
    match first {
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf7 => 4,
        // ASCII, a continuation byte or an invalid byte
        _ => 1,
    }
}

/// The position of `needle` in `haystack`.
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// `preg_match('/^\x1b\[(?!\d++\$)[0-?][ -?]*+(?=[^ -~])/', $buffer, $m)`:
/// the length of `$m[0]`, a CSI sequence with parameters cut short by a byte
/// that cannot be part of it (not an rxvt key like `ESC [ 3 $`).
fn lost_csi_sequence(buffer: &[u8]) -> Option<usize> {
    let rest = buffer.strip_prefix(b"\x1b[")?;
    let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    if digits > 0 && rest.get(digits) == Some(&b'$') {
        return None;
    }
    if !(0x30..=0x3f).contains(rest.first()?) {
        return None;
    }
    let end = 1 + rest[1..]
        .iter()
        .take_while(|b| (0x20..=0x3f).contains(*b))
        .count();
    let &next = rest.get(end)?;
    (!(0x20..=0x7e).contains(&next)).then_some(2 + end)
}
