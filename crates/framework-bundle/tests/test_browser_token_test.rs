//! Port of Symfony\Bundle\FrameworkBundle\Tests\Test\TestBrowserTokenTest.php.
//!
//! Upstream: symfony/framework-bundle Tests/Test/TestBrowserTokenTest.php

use php_value::serialize::{Classes, serialize};
use symfony_framework_bundle::test::TestBrowserToken;
use symfony_security_core::authentication::token::token_interface::{token_of, token_value};

#[test]
fn testCanBeSerializedAndUnserialized() {
    let serialized = serialize(&token_value(
        &TestBrowserToken::new(Vec::new(), None, "main").into_ref(),
    ));
    let token = symfony_security_core::php::unserialize(serialized.as_bytes(), &Classes::default())
        .expect("unserialize")
        .expect("a token");
    let token = token_of(&token).expect("a TestBrowserToken");

    assert_eq!(Some("main".to_owned()), token.firewall_name());
}
