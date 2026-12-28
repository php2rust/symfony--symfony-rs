//! The `Symfony\Bridge\Monolog\Processor` namespace.
//!
//! Upstream: none

pub mod abstract_token_processor;
pub mod console_command_processor;
pub mod debug_processor;
pub mod route_processor;
pub mod switch_user_token_processor;
pub mod token_processor;
pub mod web_processor;

pub use abstract_token_processor::AbstractTokenProcessor;
pub use console_command_processor::ConsoleCommandProcessor;
pub use debug_processor::DebugProcessor;
use php2rs_compatibility_tools::value::Thrown;
pub use route_processor::RouteProcessor;
pub use switch_user_token_processor::SwitchUserTokenProcessor;
use symfony_event_dispatcher::Throwable;
pub use token_processor::TokenProcessor;
pub use web_processor::WebProcessor;

/// The `TypeError` of a listener method given another event class.
pub(crate) fn listener_type_error(class: &str, method: &str, event: &str) -> Throwable {
    Box::new(Thrown::new(
        "TypeError",
        format!("{class}::{method}(): Argument #1 ($event) must be of type {event}"),
        0,
    ))
}
