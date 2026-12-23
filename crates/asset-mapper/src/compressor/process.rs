//! `ExecutableFinder::find()` and `(new Process($command))->mustRun()`
//! (symfony/process), as the compressors call them.
//!
//! Upstream: none

use symfony_process::exception::Class as ProcessClass;
use symfony_process::{ExecutableFinder, Process};

use crate::exception::{Class, Error};

/// `(new ExecutableFinder())->find($name)`.
pub(crate) fn find_executable(name: &str) -> Option<Vec<u8>> {
    ExecutableFinder::new()
        .find(name, None, &[])
        .map(String::into_bytes)
}

/// `(new Process($command))->mustRun()`.
pub(crate) fn must_run(command: &[Vec<u8>]) -> Result<(), Error> {
    let process = Process::new(
        command
            .iter()
            .map(|argument| String::from_utf8_lossy(argument)),
    );
    process.must_run().map(|_| ()).map_err(|error| {
        let class = match error.class() {
            ProcessClass::ProcessFailed => Class::ProcessFailed,
            ProcessClass::ProcessSignaled => Class::ProcessSignaled,
            ProcessClass::ProcessStartFailed => Class::ProcessStartFailed,
            ProcessClass::ProcessTimedOut => Class::ProcessTimedOut,
            _ => Class::PhpRuntime,
        };
        Error::new(class, error.message())
    })
}
