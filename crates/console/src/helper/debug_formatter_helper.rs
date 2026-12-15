//! Port of Symfony\Component\Console\Helper\DebugFormatterHelper.php:
//! formats the start, the output and the result of a program run, as
//! `ProcessHelper` shows them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Helper/DebugFormatterHelper.php

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{Mutex, PoisonError};

use super::helper_set::HelperInterface;

const COLORS: [&str; 9] = [
    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white", "default",
];

/// Which output a run shows now: PHP's `$this->started[$id]['out']`
/// and `['err']` (never both).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Showing {
    Out,
    Err,
}

/// `$this->started[$id]`.
#[derive(Debug, Default)]
struct Started {
    border: usize,
    showing: Option<Showing>,
}

#[derive(Debug, Default)]
struct State {
    started: HashMap<String, Started>,
    count: i64,
}

/// `DebugFormatterHelper`.
#[derive(Debug)]
pub struct DebugFormatterHelper {
    state: Mutex<State>,
}

impl Default for DebugFormatterHelper {
    fn default() -> Self {
        Self {
            state: Mutex::new(State {
                started: HashMap::new(),
                count: -1,
            }),
        }
    }
}

impl DebugFormatterHelper {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `start($id, $message, $prefix = 'RUN')`.
    pub fn start(&self, id: &str, message: &str, prefix: &str) -> String {
        let mut state = self.state();
        state.count += 1;
        let border = usize::try_from(state.count).unwrap_or_default() % COLORS.len();
        state.started.insert(
            id.to_owned(),
            Started {
                border,
                ..Started::default()
            },
        );
        format!(
            "{}<bg=blue;fg=white> {prefix} </> <fg=blue>{message}</>\n",
            border_of(&state, id)
        )
    }

    /// `progress($id, $buffer, $error, $prefix = 'OUT', $errorPrefix =
    /// 'ERR')`.
    pub fn progress(
        &self,
        id: &str,
        buffer: &str,
        error: bool,
        prefix: &str,
        error_prefix: &str,
    ) -> String {
        let mut state = self.state();
        let border = border_of(&state, id);
        let started = state.started.entry(id.to_owned()).or_default();
        let mut message = String::new();

        let (prefix, bg, kind, other) = if error {
            (error_prefix, "red", Showing::Err, Showing::Out)
        } else {
            (prefix, "green", Showing::Out, Showing::Err)
        };
        if started.showing == Some(other) {
            message.push('\n');
            started.showing = None;
        }
        if started.showing.is_none() {
            let _ = write!(message, "{border}<bg={bg};fg=white> {prefix} </> ");
            started.showing = Some(kind);
        }
        message.push_str(
            &buffer.replace('\n', &format!("\n{border}<bg={bg};fg=white> {prefix} </> ")),
        );

        message
    }

    /// `stop($id, $message, $successful, $prefix = 'RES')`.
    pub fn stop(&self, id: &str, message: &str, successful: bool, prefix: &str) -> String {
        let mut state = self.state();
        let border = border_of(&state, id);
        let trailing_eol = state
            .started
            .get(id)
            .is_some_and(|started| started.showing.is_some());
        let trailing_eol = if trailing_eol { "\n" } else { "" };

        if successful {
            return format!(
                "{trailing_eol}{border}<bg=green;fg=white> {prefix} </> <fg=green>{message}</>\n"
            );
        }

        let message =
            format!("{trailing_eol}{border}<bg=red;fg=white> {prefix} </> <fg=red>{message}</>\n");

        if let Some(started) = state.started.get_mut(id) {
            started.showing = None;
        }

        message
    }
}

/// `getBorder($id)`. PHP reads `$this->started[$id]['border']` of an id
/// that was not started as `null`: the first color.
fn border_of(state: &State, id: &str) -> String {
    let border = state.started.get(id).map_or(0, |started| started.border);
    format!("<bg={}> </>", COLORS[border])
}

impl HelperInterface for DebugFormatterHelper {
    fn get_name(&self) -> &'static str {
        "debug_formatter"
    }
}
