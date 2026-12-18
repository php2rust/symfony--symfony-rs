//! `Symfony\Component\Tui\Widget\Util\KillRing`: an Emacs-style kill ring
//! for cut/paste operations.
//!
//! Consecutive kill operations are appended to the same entry. Yank/yank-pop
//! cycles through the ring.
//!
//! Upstream: symfony/tui Widget/Util/KillRing.php

/// The range of a yank: `array{start_line, start_col, end_line, end_col}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct YankRange {
    /// `start_line`.
    pub start_line: i64,
    /// `start_col`.
    pub start_col: i64,
    /// `end_line`.
    pub end_line: i64,
    /// `end_col`.
    pub end_col: i64,
}

/// The last action: `'kill'` or `'yank'`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Kill,
    Yank,
}

/// `KillRing`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KillRing {
    entries: Vec<Vec<u8>>,
    last_action: Option<Action>,
    last_yank: Option<YankRange>,
    max_entries: i64,
}

impl Default for KillRing {
    /// `new KillRing()`: at most 50 entries.
    fn default() -> Self {
        Self::new(50)
    }
}

impl KillRing {
    /// `new KillRing($maxEntries)`.
    #[must_use]
    pub fn new(max_entries: i64) -> Self {
        Self {
            entries: Vec::new(),
            last_action: None,
            last_yank: None,
            max_entries,
        }
    }

    /// Add text to the kill ring.
    ///
    /// If the last action was also a kill, the text is appended/prepended to
    /// the most recent entry (consecutive kills accumulate).
    pub fn add(&mut self, text: &[u8], prepend: bool) {
        if text.is_empty() {
            return;
        }

        if self.last_action == Some(Action::Kill)
            && let Some(current) = self.entries.last_mut()
        {
            if prepend {
                current.splice(0..0, text.iter().copied());
            } else {
                current.extend_from_slice(text);
            }
        } else {
            self.entries.push(text.to_vec());
            if i64::try_from(self.entries.len()).unwrap_or(i64::MAX) > self.max_entries {
                self.entries.remove(0);
            }
        }

        self.last_action = Some(Action::Kill);
        self.last_yank = None;
    }

    /// Get the most recent kill ring entry for yanking.
    #[must_use]
    pub fn peek(&self) -> Option<&[u8]> {
        self.entries.last().map(Vec::as_slice)
    }

    /// Whether yank-pop is available (last action was yank and ring has > 1
    /// entry).
    #[must_use]
    pub fn can_yank_pop(&self) -> bool {
        self.last_action == Some(Action::Yank) && self.entries.len() > 1 && self.last_yank.is_some()
    }

    /// Rotate the ring for yank-pop and return the new top entry.
    ///
    /// Moves the last entry to the front and returns the new last entry.
    pub fn rotate(&mut self) -> Option<&[u8]> {
        if self.entries.len() <= 1 {
            return None;
        }

        self.entries.rotate_right(1);

        self.peek()
    }

    /// Record that a yank happened (for yank-pop tracking).
    pub fn record_yank(&mut self, range: YankRange) {
        self.last_yank = Some(range);
        self.last_action = Some(Action::Yank);
    }

    /// Get the range of the last yank (for deletion before yank-pop).
    #[must_use]
    pub fn get_last_yank_range(&self) -> Option<YankRange> {
        self.last_yank
    }

    /// Reset the action tracking (called after non-kill/yank operations).
    pub fn reset_action(&mut self) {
        self.last_action = None;
    }

    /// Reset both action and yank tracking (called after undo).
    pub fn reset_all(&mut self) {
        self.last_action = None;
        self.last_yank = None;
    }
}
