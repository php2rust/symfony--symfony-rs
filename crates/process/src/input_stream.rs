//! Port of Symfony\Component\Process\InputStream.php: a process input
//! that is written to while the process runs. An `InputStream` is a
//! shared handle (`Arc`), as PHP shares the object: the clone a callback
//! holds writes to the same stream.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/process InputStream.php

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::Value;

use crate::exception::{Error, Result};
use crate::process_utils::{Input, validate_input};

/// What `onEmpty()`'s callable returns: the next input, or `None` (PHP's
/// `null`, which `write()` ignores).
pub type OnEmpty = Box<dyn FnMut(&InputStream) -> Result<Option<Input>> + Send>;

#[expect(
    clippy::struct_excessive_bools,
    reason = "two states of the stream that change independently"
)]
struct State {
    on_empty: Option<OnEmpty>,
    input: VecDeque<Input>,
    open: bool,
    /// Whether an iterator was started on the stream.
    read: bool,
}

/// `Symfony\Component\Process\InputStream`.
#[derive(Clone)]
pub struct InputStream(Arc<Mutex<State>>);

/// `InputStream::class`.
pub const CLASS: &str = "Symfony\\Component\\Process\\InputStream";

impl Default for InputStream {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for InputStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self.lock();
        f.debug_struct("InputStream")
            .field("input", &state.input)
            .field("open", &state.open)
            .finish_non_exhaustive()
    }
}

impl InputStream {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(State {
            on_empty: None,
            input: VecDeque::new(),
            open: true,
            read: false,
        })))
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `onEmpty($onEmpty)`: sets (or with `None` removes) the callback
    /// called when the input becomes empty.
    pub fn on_empty(&self, on_empty: Option<OnEmpty>) {
        self.lock().on_empty = on_empty;
    }

    /// `write($input)` for an input: `None` is PHP's `null` and is ignored.
    pub fn write(&self, input: Option<Input>) -> Result<()> {
        let Some(input) = input else {
            return Ok(());
        };
        let mut state = self.lock();
        if !state.open {
            return Err(Error::runtime(format!("\"{CLASS}\" is closed.")));
        }
        state.input.push_back(input);
        Ok(())
    }

    /// `write($input)` for a PHP value (a string, a scalar or a stream
    /// resource; `null` is ignored).
    pub fn write_value(&self, input: &Value) -> Result<()> {
        if matches!(input, Value::Null) {
            return Ok(());
        }
        if self.is_closed() {
            return Err(Error::runtime(format!("\"{CLASS}\" is closed.")));
        }
        let input = validate_input(&format!("{CLASS}::write"), input)?;
        self.write(input)
    }

    /// `close()`.
    pub fn close(&self) {
        self.lock().open = false;
    }

    /// `isClosed()`.
    pub fn is_closed(&self) -> bool {
        !self.lock().open
    }

    /// `getIterator()`: a generator over the written inputs; it yields an
    /// empty string while the stream is open and empty, and stops once it
    /// is closed and empty.
    pub fn get_iterator(&self) -> InputStreamIterator {
        InputStreamIterator {
            stream: self.clone(),
            started: false,
            inner: None,
            inner_empty: true,
            check_empty: false,
        }
    }

    /// The `onEmpty` check after an input was yielded.
    fn after_current(&self) -> Result<()> {
        let mut state = self.lock();
        if !state.input.is_empty() || !state.open {
            return Ok(());
        }
        let Some(mut on_empty) = state.on_empty.take() else {
            return Ok(());
        };
        drop(state);
        let next = on_empty(self);
        let mut state = self.lock();
        if state.on_empty.is_none() {
            state.on_empty = Some(on_empty);
        }
        drop(state);
        self.write(next?)
    }
}

/// The generator `InputStream::getIterator()` returns.
#[expect(clippy::struct_excessive_bools, reason = "where the generator is")]
pub struct InputStreamIterator {
    stream: InputStream,
    started: bool,
    /// The iterator of a `yield from`.
    inner: Option<Arc<Mutex<crate::process_utils::InputIterator>>>,
    /// The iterator gave no value yet.
    inner_empty: bool,
    /// The code after the yield of the current input is still to run.
    check_empty: bool,
}

impl Iterator for InputStreamIterator {
    type Item = Result<Value>;

    fn next(&mut self) -> Option<Self::Item> {
        if !self.started {
            self.started = true;
            let mut state = self.stream.lock();
            // a stream that was already read is reopened, so that it can feed another process
            state.open = state.open || state.read;
            state.read = true;
        }
        loop {
            if let Some(inner) = &self.inner {
                let item = inner.lock().unwrap_or_else(PoisonError::into_inner).next();
                match item {
                    Some(item) => {
                        self.inner_empty = false;
                        return Some(item);
                    }
                    None => self.inner = None,
                }
                if std::mem::replace(&mut self.inner_empty, true) {
                    let state = self.stream.lock();
                    if state.open && state.input.is_empty() {
                        // Give control back to the caller so that onEmpty isn't called again in a busy loop
                        return Some(Ok(Value::string("")));
                    }
                }
            }
            if self.check_empty {
                self.check_empty = false;
                if let Err(error) = self.stream.after_current() {
                    return Some(Err(error));
                }
            }
            let mut state = self.stream.lock();
            if !state.open && state.input.is_empty() {
                return None;
            }
            let Some(current) = state.input.pop_front() else {
                return Some(Ok(Value::string("")));
            };
            drop(state);
            self.check_empty = true;
            match current {
                Input::Iterator { iterator, .. } => self.inner = Some(iterator),
                Input::Text(text) => return Some(Ok(Value::string(text))),
                Input::Stream(resource) => return Some(Ok(Value::Resource(resource))),
                Input::Reader(_) => {
                    return Some(Err(Error::invalid_argument(format!(
                        "\"{CLASS}::write\" only accepts strings, Traversable objects or stream resources."
                    ))));
                }
            }
        }
    }
}
