//! `Symfony\Component\Translation\Command`.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod kernel;
#[cfg(feature = "dependency-injection")]
pub mod services;
#[cfg(feature = "dependency-injection")]
pub mod translation_debug_command;
#[cfg(feature = "dependency-injection")]
pub mod translation_extract_command;
pub mod translation_lint_command;
#[cfg(feature = "dependency-injection")]
mod translation_paths;
pub mod translation_pull_command;
pub mod translation_push_command;
mod translation_trait;
pub mod xliff_lint_command;
pub mod xliff_update_sources_command;

/// `(string) $value`.
#[cfg(feature = "dependency-injection")]
fn text(value: &php2rs_compatibility_tools::value::Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}
