//! `Symfony\Component\Console\Output`.
//!
//! Upstream: none

pub mod ansi_color_mode;
pub mod combined_output;
pub mod console_output;
pub mod console_section_output;
pub mod null_output;
#[allow(clippy::module_inception)]
pub mod output;
pub mod shared_output;
pub mod test_output;
pub mod trimmed_buffer_output;
