//! `FrameworkBundle`'s `Test` namespace: the base test case that boots a
//! kernel ([`KernelTestCase`]) and the container it gives tests
//! ([`TestContainer`]).
//!
//! Upstream: none

pub mod console_command_assertions;
pub mod http_client_assertions;
pub mod kernel_test_case;
pub mod mailer_assertions;
pub mod messenger_assertions;
pub mod notification_assertions;
pub mod phpunit;
pub mod test_browser_token;
pub mod test_container;
pub mod web_test_assertions;
pub mod web_test_case;
pub mod webhook_assertions;

pub use kernel_test_case::{KernelTestCase, KernelTestCaseHooks, TestKernel};
use symfony_dependency_injection::class_metadata::ClassRegistry;
pub use test_browser_token::TestBrowserToken;
pub use test_container::TestContainer;
pub use web_test_case::{SharedClient, WebTestCase};

/// Registers the run-time classes of this namespace in `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    test_container::register_classes(registry);
}
