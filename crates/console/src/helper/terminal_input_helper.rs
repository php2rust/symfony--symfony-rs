//! Port of Symfony\Component\Console\Helper\TerminalInputHelper.php.
//!
//! It saves the terminal's `stty` settings before a question changes them
//! and restores them after. Waiting for input needs nothing here: a read
//! of `STDIN` blocks (see [`InputStream`]). Not ported: the `pcntl`
//! signal handlers that restore the terminal on SIGINT, SIGQUIT and
//! SIGTERM (no signal handling in this port).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Helper/TerminalInputHelper.php

use crate::exception::{ConsoleError, Result};
use crate::input::input_stream::InputStream;
use crate::terminal::shell_exec;

/// `TerminalInputHelper`.
#[derive(Debug)]
pub struct TerminalInputHelper {
    initial_state: String,
    with_stty: bool,
}

impl TerminalInputHelper {
    /// `new TerminalInputHelper($inputStream, $withStty)`.
    pub fn new(_input_stream: &InputStream, with_stty: bool) -> Result<Self> {
        let initial_state = if with_stty {
            let Some(state) = shell_exec("stty -g") else {
                return Err(ConsoleError::Other {
                    class: "RuntimeException".to_owned(),
                    message: "Unable to read the terminal settings.".to_owned(),
                });
            };
            state.trim().to_owned()
        } else {
            String::new()
        };
        Ok(Self {
            initial_state,
            with_stty,
        })
    }

    /// `waitForInput()`: a read of the stream blocks until there is input.
    #[expect(clippy::unused_self, reason = "upstream's instance method")]
    pub fn wait_for_input(&self) {}

    /// `finish()`.
    pub fn finish(&mut self) {
        if !self.with_stty {
            return;
        }
        // The captured "stty -g" state is not guaranteed to be accepted back by "stty" on every
        // platform/terminal (e.g. some nested pty implementations reject it with "invalid argument"),
        // and shell_exec() gives no way to detect that failure. Try the exact restore first so
        // any custom terminal settings survive, but always fall back to "stty sane" so the
        // terminal is left in a usable state even when the exact restore silently fails.
        let null_device = if cfg!(windows) { "NUL" } else { "/dev/null" };
        shell_exec(&format!(
            "stty {} 2>{null_device} || stty sane",
            self.initial_state
        ));
    }
}
