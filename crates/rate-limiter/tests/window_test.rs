//! Upstream: symfony/rate-limiter Tests/Policy/WindowTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_rate_limiter::policy::window::Window;

use crate::support::{assert_rejected, gadget_payload};

#[test]
fn testUnserializeRejectsObjectInTypedIdProperty() {
    let payload = gadget_payload(
        Window::CLASS,
        "Symfony\\Component\\RateLimiter\\Tests\\Policy\\WindowTestToStringGadget",
        &[
            ("hitCount", Value::Int(0)),
            ("intervalInSeconds", Value::Int(1)),
            ("maxSize", Value::Int(10)),
            ("timer", Value::Float(0.0)),
        ],
    );

    assert_rejected(&payload);
}
