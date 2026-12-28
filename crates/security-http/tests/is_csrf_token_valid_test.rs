//! Port of `Tests/Attribute/IsCsrfTokenValidTest.php`.
//!
//! Upstream: symfony/security-http Tests/Attribute/IsCsrfTokenValidTest.php

use php2rs_rustfony_security_http::attribute::IsCsrfTokenValid;

#[test]
fn testCommaSeparatedMethods() {
    assert_eq!(
        ["GET", "POST", "HEAD"],
        *IsCsrfTokenValid::new("foo")
            .with_methods(["get, POST"])
            .methods
    );
}
