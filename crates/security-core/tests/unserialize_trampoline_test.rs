//! Port of the upstream test `Tests/UnserializeTrampolineTest.php`: a
//! serialized object whose `__unserialize()` restores a typed string
//! property must reject `\Stringable` values, otherwise a forged payload
//! turns that property assignment into a `__toString` trampoline firing a
//! gadget.
//!
//! Upstream: symfony/security-core Tests/UnserializeTrampolineTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::serialize::{Classes, serialize};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_security_core::php::unserialize;
use rstest::rstest;

/// `UnserializeTrampolineGadget::$fired`.
static FIRED: AtomicBool = AtomicBool::new(false);

/// `class UnserializeTrampolineGadget`: its `__toString()` fires.
#[derive(Debug)]
struct UnserializeTrampolineGadget;

const GADGET: &str = "Symfony\\Component\\Security\\Core\\Tests\\UnserializeTrampolineGadget";

impl PhpObject for UnserializeTrampolineGadget {
    fn class(&self) -> &str {
        GADGET
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        FIRED.store(true, Ordering::SeqCst);
        Some(PhpString::from(""))
    }

    fn is_stringable(&self) -> bool {
        true
    }
}

/// The class table: the gadget class is loadable, as it is in the test.
fn classes() -> Classes {
    let mut classes = Classes::new();
    classes.allow_with_try(
        GADGET,
        Arc::new(|_| Ok(Arc::new(UnserializeTrampolineGadget) as Object)),
    );
    classes
}

#[rstest]
#[case::username_password_token_firewall_name(
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\UsernamePasswordToken",
    3,
    1
)]
#[case::pre_authenticated_token_firewall_name(
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\PreAuthenticatedToken",
    3,
    1
)]
#[case::remember_me_token_firewall_name(
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\RememberMeToken",
    3,
    1
)]
#[case::switch_user_token_originated_from_uri(
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\SwitchUserToken",
    3,
    1
)]
#[case::authentication_exception_message(
    "Symfony\\Component\\Security\\Core\\Exception\\AuthenticationException",
    5,
    2
)]
#[case::authentication_exception_file(
    "Symfony\\Component\\Security\\Core\\Exception\\AuthenticationException",
    5,
    3
)]
#[case::user_not_found_exception_identifier(
    "Symfony\\Component\\Security\\Core\\Exception\\UserNotFoundException",
    2,
    0
)]
#[case::custom_user_message_authentication_exception_message_key(
    "Symfony\\Component\\Security\\Core\\Exception\\CustomUserMessageAuthenticationException",
    3,
    1
)]
#[case::custom_user_message_account_status_exception_message_key(
    "Symfony\\Component\\Security\\Core\\Exception\\CustomUserMessageAccountStatusException",
    3,
    1
)]
fn testUnserializeRejectsStringableTrampoline(
    #[case] class: &str,
    #[case] size: i64,
    #[case] slot: i64,
) {
    let mut payload = format!("O:{}:\"{class}\":{size}:{{", class.len()).into_bytes();
    for key in 0..size {
        let value = if key == slot {
            Value::new_object(UnserializeTrampolineGadget)
        } else {
            Value::Null
        };
        payload.extend_from_slice(serialize(&Value::Int(key)).as_bytes());
        payload.extend_from_slice(serialize(&value).as_bytes());
    }
    payload.push(b'}');

    FIRED.store(false, Ordering::SeqCst);

    let thrown = unserialize(&payload, &classes()).expect_err("Expected BadMethodCallException.");
    assert!(
        thrown.class.ends_with("BadMethodCallException"),
        "{} thrown",
        thrown.class
    );

    assert!(
        !FIRED.load(Ordering::SeqCst),
        "__toString gadget must not fire during unserialize"
    );
}
