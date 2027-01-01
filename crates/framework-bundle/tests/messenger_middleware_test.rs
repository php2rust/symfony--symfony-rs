//! The middleware that `framework.messenger.buses` can name has a
//! constructor in the classes of the bundle, also that of the packages
//! that symfony/messenger only suggests.
//!
//! Upstream: none (the services of symfony/messenger
//! Resources/config/messenger.php)

use php2rs_rustfony_framework_bundle::run_time_classes;
use rstest::rstest;

#[rstest]
#[case::validation("ValidationMiddleware")]
#[case::router_context("RouterContextMiddleware")]
#[case::deduplicate("DeduplicateMiddleware")]
#[case::traceable("TraceableMiddleware")]
fn a_middleware_has_a_constructor(#[case] name: &str) {
    let class = format!("Symfony\\Component\\Messenger\\Middleware\\{name}");

    let class = run_time_classes().class(&class);

    assert!(class.is_some_and(|class| class.constructor.is_some()));
}
