//! Port of Symfony\Component\Console\Output\CombinedOutput.php: an output
//! that writes to several others.
//!
//! The outputs are borrowed: their owner reads them once the combined
//! output is dropped, as PHP code reads the objects it shares.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Output/CombinedOutput.php

use super::output::{OutputInterface, message_verbosity};
use crate::exception::{ConsoleError, Result};
use crate::formatter::output_formatter::OutputFormatter;

/// `CombinedOutput`.
pub struct CombinedOutput<'a> {
    first: &'a mut dyn OutputInterface,
    others: Vec<&'a mut dyn OutputInterface>,
}

impl std::fmt::Debug for CombinedOutput<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CombinedOutput")
            .field("outputs", &(1 + self.others.len()))
            .finish()
    }
}

impl<'a> CombinedOutput<'a> {
    /// `new CombinedOutput($outputs)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` without outputs.
    pub fn new(outputs: impl IntoIterator<Item = &'a mut dyn OutputInterface>) -> Result<Self> {
        let mut outputs = outputs.into_iter();
        let Some(first) = outputs.next() else {
            return Err(ConsoleError::Logic(
                "Expected at least one output.".to_owned(),
            ));
        };
        Ok(Self {
            first,
            others: outputs.collect(),
        })
    }

    fn each(&mut self, mut f: impl FnMut(&mut dyn OutputInterface) -> Result<()>) -> Result<()> {
        f(self.first)?;
        for output in &mut self.others {
            f(*output)?;
        }
        Ok(())
    }
}

impl OutputInterface for CombinedOutput<'_> {
    fn write_messages(&mut self, messages: &[&str], newline: bool, options: i64) -> Result<()> {
        self.each(|output| output.write_messages(messages, newline, options))
    }

    fn write_raw(&mut self, bytes: &[u8]) -> Result<()> {
        self.each(|output| output.write_raw(bytes))
    }

    /// `buffer($messages, $options)` too: one-shot iterables are read once
    /// for all the outputs, and not at all when no output would write them.
    fn write_iterable(
        &mut self,
        messages: &mut dyn Iterator<Item = String>,
        newline: bool,
        options: i64,
    ) -> Result<()> {
        let verbosity = message_verbosity(options);
        let is_displayed = verbosity <= self.first.get_verbosity()
            || self
                .others
                .iter()
                .any(|output| verbosity <= output.get_verbosity());
        if !is_displayed {
            return Ok(());
        }
        let messages: Vec<String> = messages.collect();
        let messages: Vec<&str> = messages.iter().map(String::as_str).collect();
        self.write_messages(&messages, newline, options)
    }

    fn set_verbosity(&mut self, level: i64) {
        self.first.set_verbosity(level);
        for output in &mut self.others {
            output.set_verbosity(level);
        }
    }

    fn get_verbosity(&self) -> i64 {
        self.first.get_verbosity()
    }

    fn set_decorated(&mut self, decorated: bool) {
        self.first.set_decorated(decorated);
        for output in &mut self.others {
            output.set_decorated(decorated);
        }
    }

    fn is_decorated(&self) -> bool {
        self.first.is_decorated()
    }

    fn set_formatter(&mut self, formatter: OutputFormatter) {
        for output in &mut self.others {
            output.set_formatter(formatter.clone());
        }
        self.first.set_formatter(formatter);
    }

    fn get_formatter(&mut self) -> &mut OutputFormatter {
        self.first.get_formatter()
    }
}
