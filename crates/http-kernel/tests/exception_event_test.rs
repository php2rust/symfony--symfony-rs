//! Port of Symfony\Component\HttpKernel\Tests\Event\ExceptionEventTest.php.
//!
//! Upstream: symfony/http-kernel Tests/Event/ExceptionEventTest.php

use php2rs_rustfony_http_kernel::event::ExceptionEvent;
use php2rs_rustfony_http_kernel::exception::{PhpClass, PhpException};
use rstest::rstest;

use crate::event_fixtures::{kernel, request};

#[rstest]
fn testAllowSuccessfulResponseIsFalseByDefault() {
    let event = ExceptionEvent::new(
        kernel(),
        request(),
        1,
        PhpException::new(PhpClass::Exception, "").throwable(),
        false,
        None,
    );

    assert!(!event.is_allowing_custom_response_code());
}
