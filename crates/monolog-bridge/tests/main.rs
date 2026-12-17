//! The symfony/monolog-bridge tests, one module per upstream test class.
//!
//! Upstream: none

#![expect(
    clippy::unwrap_used,
    reason = "test helpers; a panic is a test failure"
)]
#![expect(
    non_snake_case,
    reason = "test names mirror upstream's PHPUnit methods"
)]

mod record_factory;
mod security;
mod stub_kernel;

mod console_command_processor_test;
mod console_formatter_test;
mod debug_processor_test;
mod http_code_activation_strategy_test;
mod route_processor_test;
mod switch_user_token_processor_test;
mod token_processor_test;
mod web_processor_test;
