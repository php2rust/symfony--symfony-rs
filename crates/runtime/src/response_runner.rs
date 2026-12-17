//! Port of Symfony\Component\Runtime\Runner\Symfony\ResponseRunner.php:
//! sends a response.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/runtime Runner/Symfony/ResponseRunner.php

use symfony_http_kernel::controller::ResponseHandle;

use crate::runtime_interface::{RunnerInterface, Throwable};

/// `ResponseRunner`.
pub struct ResponseRunner {
    response: ResponseHandle,
}

impl ResponseRunner {
    /// `new ResponseRunner($response)`.
    pub const fn new(response: ResponseHandle) -> Self {
        Self { response }
    }
}

impl RunnerInterface for ResponseRunner {
    fn run(&mut self) -> Result<i64, Throwable> {
        self.response.with_mut(|r| r.send(true).map(|_| ()))?;
        Ok(0)
    }
}
