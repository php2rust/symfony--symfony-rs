//! `Symfony\Component\Console\Tester`.
//!
//! Upstream: none

pub mod application_tester;
pub mod command_completion_tester;
pub mod command_tester;
pub mod constraint;
pub mod execution_result;

/// `str_replace(\PHP_EOL, "\n", $value)`, when asked. The console writes
/// `"\n"` on each system, but a command can write a `PHP_EOL` of its own.
fn normalized(value: String, normalize: bool) -> String {
    if normalize && cfg!(windows) {
        value.replace("\r\n", "\n")
    } else {
        value
    }
}
