//! A port of `symfony/error-handler`: exceptions flattened for error
//! pages and logs ([`exception::flatten_exception`]), and the HTML error
//! page ([`error_renderer::html_error_renderer`]).
//!
//! A Rust error has no PHP file, line or stack trace (PLAN.md decision
//! 23): a flattened error's file and line come from its own properties,
//! and its trace is the one frame PHP adds for the throw site.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

pub mod buffering_logger;
pub mod command;
pub mod debug;
pub mod debug_class_loader;
pub mod engine;
pub mod error;
pub mod error_enhancer;
pub mod error_handler;
pub mod error_renderer;
pub mod exception;
pub mod internal;
pub mod php;
pub mod php_highlight;
pub mod throwable;

pub use buffering_logger::BufferingLogger;
pub use error_handler::ErrorHandler;
pub use error_renderer::ErrorRendererInterface;
pub use error_renderer::file_link_formatter::FileLinkFormatter;
pub use error_renderer::html_error_renderer::HtmlErrorRenderer;
pub use exception::flatten_exception::FlattenException;
pub use throwable::Throwable;

/// An error a renderer's closure returned.
pub type Error = Box<dyn std::error::Error + Send + Sync>;
