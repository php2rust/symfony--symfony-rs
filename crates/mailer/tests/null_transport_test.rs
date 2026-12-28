//! Upstream: symfony/mailer Tests/Transport/NullTransportTest.php

use php2rs_rustfony_mailer::transport::NullTransport;

#[test]
fn testToString() {
    let t = NullTransport::new(None, None);
    assert_eq!("null://", t.to_string());
}
