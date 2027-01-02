//! WithLogLevelTest.php at symfony/http-kernel v8.2.3.
//!
//! Upstream: symfony/http-kernel Tests/Attribute/WithLogLevelTest.php

use php2rs_rustfony_http_kernel::attribute::WithLogLevel;
use php2rs_rustfony_http_kernel::exception::{PhpClass, instance_of};
use psr_log::LogLevel;

#[test]
fn testWithValidLogLevel() {
    let log_level = LogLevel::Notice.as_str();

    let attribute = WithLogLevel::new(log_level).unwrap();

    assert_eq!(log_level, attribute.level);
}

#[test]
fn testWithInvalidLogLevel() {
    let e = WithLogLevel::new("invalid").unwrap_err();
    assert_eq!(PhpClass::InvalidArgumentException, e.class());
    assert!(instance_of(&e, "InvalidArgumentException"));
    assert_eq!(*e.get_message(), "Invalid log level \"invalid\".");
}
