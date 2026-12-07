//! `Symfony\Component\Console\DependencyInjection`.
//!
//! Upstream: none

mod add_console_command_pass;
mod console_argument_value_resolver_pass;
mod register_command_argument_locators_pass;
mod remove_empty_command_argument_locators_pass;

pub use add_console_command_pass::AddConsoleCommandPass;
pub use console_argument_value_resolver_pass::ConsoleArgumentValueResolverPass;
pub use register_command_argument_locators_pass::RegisterCommandArgumentLocatorsPass;
pub use remove_empty_command_argument_locators_pass::RemoveEmptyCommandArgumentLocatorsPass;
