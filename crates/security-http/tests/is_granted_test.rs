//! Port of `Tests/Attribute/IsGrantedTest.php`.
//!
//! Upstream: symfony/security-http Tests/Attribute/IsGrantedTest.php

use php2rs_rustfony_security_http::attribute::IsGranted;

#[test]
fn testCommaSeparatedMethods() {
    assert_eq!(
        ["GET", "POST", "HEAD"],
        *IsGranted::new("ROLE_ADMIN")
            .with_methods(["get, POST"])
            .methods
    );
}
