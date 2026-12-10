//! Port of Symfony\Component\BrowserKit\History.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit History.php

use crate::error::Error;
use crate::request::Request;

/// `History`: the requests of a browser, and where it is among them.
#[derive(Debug, Clone)]
pub struct History {
    stack: Vec<Request>,
    position: isize,
}

impl Default for History {
    fn default() -> Self {
        Self::new()
    }
}

impl History {
    /// `new History()`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            stack: Vec::new(),
            position: -1,
        }
    }

    /// `clear()`.
    pub fn clear(&mut self) {
        self.stack.clear();
        self.position = -1;
    }

    /// `add($request)`: drops the requests after the current one, then
    /// adds a copy of `request`.
    pub fn add(&mut self, request: &Request) {
        self.stack
            .truncate(usize::try_from(self.position + 1).unwrap_or(0));
        self.stack.push(request.clone());
        self.position = self.len() - 1;
    }

    /// `isEmpty()`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    /// `isFirstPage()`.
    #[must_use]
    pub fn is_first_page(&self) -> bool {
        self.position < 1
    }

    /// `isLastPage()`.
    #[must_use]
    pub fn is_last_page(&self) -> bool {
        self.position > self.len() - 2
    }

    /// `back()`: a copy of the previous request.
    ///
    /// # Errors
    ///
    /// `LogicException`: this is the first page.
    pub fn back(&mut self) -> Result<Request, Error> {
        if self.is_first_page() {
            return Err(Error::Logic(
                "You are already on the first page.".to_owned(),
            ));
        }
        self.position -= 1;
        Ok(self.at_position())
    }

    /// `forward()`: a copy of the next request.
    ///
    /// # Errors
    ///
    /// `LogicException`: this is the last page.
    pub fn forward(&mut self) -> Result<Request, Error> {
        if self.is_last_page() {
            return Err(Error::Logic("You are already on the last page.".to_owned()));
        }
        self.position += 1;
        Ok(self.at_position())
    }

    /// `current()`: a copy of the current request.
    ///
    /// # Errors
    ///
    /// `LogicException`: the history is empty.
    pub fn current(&self) -> Result<Request, Error> {
        if self.position == -1 {
            return Err(Error::Logic("The page history is empty.".to_owned()));
        }
        Ok(self.at_position())
    }

    fn len(&self) -> isize {
        isize::try_from(self.stack.len()).unwrap_or(isize::MAX)
    }

    fn at_position(&self) -> Request {
        // The position is always that of a request once one was added.
        let index = usize::try_from(self.position).unwrap_or(0);
        self.stack[index].clone()
    }
}
