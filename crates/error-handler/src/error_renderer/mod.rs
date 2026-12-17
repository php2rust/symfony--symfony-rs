//! Port of Symfony\Component\ErrorHandler\ErrorRenderer\ErrorRendererInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/error-handler ErrorRenderer/ErrorRendererInterface.php

pub mod cli_error_renderer;
pub mod file_link_formatter;
pub mod html_error_renderer;
pub mod var_dumper;
mod views;

use crate::Error;
use crate::exception::flatten_exception::FlattenException;
use crate::throwable::Throwable;

/// `ErrorRendererInterface::IDE_LINK_FORMATS`.
pub const IDE_LINK_FORMATS: [(&str, &str); 7] = [
    ("textmate", "txmt://open?url=file://%f&line=%l"),
    ("macvim", "mvim://open?url=file://%f&line=%l"),
    ("emacs", "emacs://open?url=file://%f&line=%l"),
    ("sublime", "subl://open?url=file://%f&line=%l"),
    ("phpstorm", "phpstorm://open?file=%f&line=%l"),
    ("atom", "atom://core/open/file?filename=%f&line=%l"),
    ("vscode", "vscode://file/%f:%l"),
];

/// `Symfony\Component\ErrorHandler\ErrorRenderer\ErrorRendererInterface`:
/// renders a throwable as a [`FlattenException`] whose string is the
/// page.
pub trait ErrorRendererInterface {
    /// `render($exception)`.
    fn render(&self, exception: &dyn Throwable) -> Result<FlattenException, Error>;
}
