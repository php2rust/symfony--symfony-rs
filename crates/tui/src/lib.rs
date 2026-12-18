//! Port of the symfony/tui component. See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Text is PHP's: bytes, which may hold invalid UTF-8 and ANSI escape
//! sequences; it travels as `&[u8]` and `Vec<u8>`.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod ansi;
pub mod event;
pub mod exception;
pub mod focus;
pub mod input;
pub mod r#loop;
mod php;
pub mod render;
pub mod style;
mod tables;
pub mod terminal;
pub mod tui;
pub mod widget;

pub use exception::{Exception, RenderException, Result};
pub use tui::{TickCallback, Tui, TuiOptions};
