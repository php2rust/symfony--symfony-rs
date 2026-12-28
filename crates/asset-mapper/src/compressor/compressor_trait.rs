//! Port of Symfony\Component\AssetMapper\Compressor\CompressorTrait.php
//! and SupportedCompressorInterface.php: a compressor uses its PHP
//! extension's stream wrapper when it is registered, else its command
//! (through symfony/process), else it is unsupported, with upstream's
//! reason.
//!
//! A PHP extension's stream wrapper is registered here when the crate
//! that does its work is built in: `compress.zlib` always (flate2),
//! `compress.brotli` with the `brotli` feature, `compress.zstd` with the
//! `zstd` feature. symfony/process is always there (`std::process`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Compressor/CompressorTrait.php Compressor/SupportedCompressorInterface.php

use std::marker::PhantomData;
use std::sync::{Mutex, PoisonError};

use super::CompressorInterface;
use super::process::{find_executable, must_run};
use crate::exception::{Class, Error, Result};

/// `interface SupportedCompressorInterface`.
pub trait SupportedCompressorInterface: CompressorInterface {
    /// `getUnsupportedReason()`: `None` when the compressor is supported,
    /// else why it is not.
    fn get_unsupported_reason(&self) -> Option<String>;
}

/// What a class that uses the trait declares: its constants,
/// `compressWithBinary()` and `createStreamContext()` with the copy.
pub(crate) trait Spec: Send + Sync + 'static {
    /// `WRAPPER` (`''` when the extension has none).
    const WRAPPER: &'static str;
    const COMMAND: &'static str;
    const PHP_EXTENSION: &'static str;
    const FILE_EXTENSION: &'static str;

    /// `in_array(self::WRAPPER, stream_get_wrappers(), true)`.
    fn wrapper_registered() -> bool;

    /// `copy($path, self::WRAPPER.'://'.$path.'.'.FILE_EXTENSION,
    /// $this->createStreamContext())`: the compressed bytes.
    fn compress_bytes(contents: &[u8]) -> std::io::Result<Vec<u8>>;

    /// `compressWithBinary()`'s command.
    fn binary_command(executable: &[u8], path: &[u8]) -> Vec<Vec<u8>>;
}

#[derive(Debug, Clone, Copy)]
enum Method {
    Extension,
    Binary,
}

#[derive(Debug, Default)]
struct State {
    method: Option<Method>,
    executable: Option<Vec<u8>>,
    unsupported_reason: Option<String>,
}

/// `trait CompressorTrait`: the chosen method, the executable and the
/// unsupported reason, decided at the first use.
pub(crate) struct CompressorTrait<S: Spec> {
    state: Mutex<State>,
    spec: PhantomData<fn() -> S>,
}

impl<S: Spec> std::fmt::Debug for CompressorTrait<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CompressorTrait")
            .field("command", &S::COMMAND)
            .finish_non_exhaustive()
    }
}

impl<S: Spec> CompressorTrait<S> {
    /// `$this->executable = $executable`.
    pub(crate) fn new(executable: Option<&[u8]>) -> Self {
        Self {
            state: Mutex::new(State {
                executable: executable.map(<[u8]>::to_vec),
                ..State::default()
            }),
            spec: PhantomData,
        }
    }

    /// `initialize()`.
    fn initialize(state: &mut State) {
        if !S::WRAPPER.is_empty() && S::wrapper_registered() {
            state.method = Some(Method::Extension);
            return;
        }

        if state.executable.is_none() {
            state.executable = find_executable(S::COMMAND);
            if state.executable.is_none() {
                state.unsupported_reason = Some(if S::WRAPPER.is_empty() {
                    format!(
                        "{} compression is unsupported. Install the \"{}\" command.",
                        S::COMMAND,
                        S::COMMAND
                    )
                } else {
                    format!(
                        "{} compression is unsupported. Install the \"{}\" extension or the \"{}\" command.",
                        S::COMMAND,
                        S::PHP_EXTENSION,
                        S::COMMAND
                    )
                });
                return;
            }
        }

        state.method = Some(Method::Binary);
    }

    /// `compress($path)`.
    pub(crate) fn compress(&self, path: &[u8]) -> Result<()> {
        let (method, executable) = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            if state.method.is_none() && state.unsupported_reason.is_none() {
                Self::initialize(&mut state);
            }
            if let Some(reason) = &state.unsupported_reason {
                return Err(Error::new(Class::PhpRuntime, reason.clone()));
            }
            (state.method, state.executable.clone())
        };

        match method {
            Some(Method::Extension) => Self::compress_with_extension(path),
            Some(Method::Binary) => {
                let command = S::binary_command(executable.as_deref().unwrap_or_default(), path);
                must_run(&command)
            }
            None => Ok(()),
        }
    }

    /// `getUnsupportedReason()`.
    pub(crate) fn get_unsupported_reason(&self) -> Option<String> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.method.is_some() {
            return None;
        }
        Self::initialize(&mut state);
        state.unsupported_reason.clone()
    }

    /// `compressWithExtension($path)`: the copy through the stream
    /// wrapper; a file that cannot be read or written fails as `copy()`
    /// returning false.
    fn compress_with_extension(path: &[u8]) -> Result<()> {
        let target = [path, b".", S::FILE_EXTENSION.as_bytes()].concat();
        let written = php2rs_compatibility_tools::value::path::to_path(path)
            .zip(php2rs_compatibility_tools::value::path::to_path(&target))
            .and_then(|(source, target)| {
                let contents = std::fs::read(source).ok()?;
                let compressed = S::compress_bytes(&contents).ok()?;
                std::fs::write(target, compressed).ok()
            });
        written.ok_or_else(|| {
            Error::new(
                Class::PhpRuntime,
                format!(
                    "The compressed file \"{}\" could not be written.",
                    String::from_utf8_lossy(&target)
                ),
            )
        })
    }
}
