//! Port of Symfony\Bundle\FrameworkBundle\Tests\Test\TestBrowserTokenTest.php.
//!
//! Upstream: symfony/framework-bundle Tests/Test/TestBrowserTokenTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::serialize::{Classes, serialize};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_framework_bundle::test::TestBrowserToken;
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

/// Whether `TestBrowserTokenTestToStringGadget::__toString()` ran.
static FIRED: AtomicBool = AtomicBool::new(false);

const GADGET: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Test\\TestBrowserTokenTestToStringGadget";

/// `class TestBrowserTokenTestToStringGadget`: its `__toString()` sets
/// `$fired`.
#[derive(Debug)]
struct ToStringGadget;

impl PhpObject for ToStringGadget {
    fn class(&self) -> &'static str {
        GADGET
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [GADGET, "Stringable"]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn methods(&self) -> Vec<String> {
        vec!["__toString".to_owned()]
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("__toString").then(|| {
            FIRED.store(true, Ordering::SeqCst);
            Ok(Value::from("gadget"))
        })
    }
}

#[test]
fn testUnserializeRejectsStringableFirewallName() {
    const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Test\\TestBrowserToken";
    let token = token_value(&TestBrowserToken::new(Vec::new(), None, "main").into_ref());
    let serialized = serialize(&token).to_string_lossy().into_owned();
    // `serialize('main')` of the first entry becomes the gadget.
    let payload = serialized.replacen(
        "i:0;s:4:\"main\";",
        &format!("i:0;O:{}:\"{GADGET}\":0:{{}}", GADGET.len()),
        1,
    );
    assert!(
        payload.starts_with(&format!("O:{}:\"{CLASS}\":2:{{i:0;O:", CLASS.len())),
        "{payload}"
    );
    let mut classes = Classes::default();
    classes.allow_with(GADGET, Arc::new(|_| Arc::new(ToStringGadget) as Object));

    let error = symfony_security_core::php::unserialize(payload.as_bytes(), &classes)
        .expect_err("Expected BadMethodCallException.");

    assert_eq!("BadMethodCallException", error.class);
    assert!(
        !FIRED.load(Ordering::SeqCst),
        "__toString gadget must not fire during unserialize"
    );
}
