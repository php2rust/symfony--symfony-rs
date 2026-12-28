//! Upstream: symfony/novu-notifier Tests/NovuSubscriberRecipientTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_novu_notifier::NovuSubscriberRecipient;
use symfony_notifier::test::assert_same_array;

fn recipient(overrides: PhpArray) -> NovuSubscriberRecipient {
    NovuSubscriberRecipient::new("123", None, None, None, None, None, None, overrides)
}

#[test]
fn testPassingOverridesIsDeprecated() {
    let overrides = PhpArray::from_iter([(
        "email",
        Value::Array(PhpArray::from_iter([(
            "from",
            Value::from("no-reply@example.com"),
        )])),
    )]);
    let (_recipient, deprecations) =
        symfony_deprecation_contracts::collect(|| recipient(overrides));

    assert_eq!(
        vec![
            "Since symfony/novu-notifier 8.2: Passing \"$overrides\" to \"Symfony\\Component\\Notifier\\Bridge\\Novu\\NovuSubscriberRecipient::__construct()\" is deprecated, pass them to \"Symfony\\Component\\Notifier\\Bridge\\Novu\\NovuOptions\" instead."
        ],
        deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message))
            .collect::<Vec<_>>()
    );
}

#[test]
fn testGetOverridesIsDeprecated() {
    let recipient = recipient(PhpArray::new());
    let (overrides, deprecations) =
        symfony_deprecation_contracts::collect(|| recipient.get_overrides().clone());

    assert_same_array(PhpArray::new(), overrides);
    assert_eq!(
        vec![
            "Since symfony/novu-notifier 8.2: The \"Symfony\\Component\\Notifier\\Bridge\\Novu\\NovuSubscriberRecipient::getOverrides()\" method is deprecated, pass overrides to \"Symfony\\Component\\Notifier\\Bridge\\Novu\\NovuOptions\" instead."
        ],
        deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message))
            .collect::<Vec<_>>()
    );
}
