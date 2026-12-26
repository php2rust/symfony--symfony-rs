//! `Symfony\Component\HttpClient\Recorder\Redactor`.
//!
//! Upstream: none

pub mod default_redactor;
pub mod redactor_interface;

pub use default_redactor::DefaultRedactor;
pub use redactor_interface::RedactorInterface;
