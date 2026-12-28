//! Upstream: symfony/contact-everyone-notifier Tests/ContactEveryoneOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_contact_everyone_notifier::ContactEveryoneOptions;
use symfony_notifier::message::MessageOptionsInterface;

#[test]
fn testContactEveryoneOptions() {
    let contact_everyone_options = ContactEveryoneOptions::default()
        .category("test_category")
        .diffusion_name("test_diffusion_name");

    let expected = PhpArray::from_iter([
        ("category", Value::from("test_category")),
        ("diffusionname", Value::from("test_diffusion_name")),
    ]);
    assert!(Value::Array(expected).identical(&Value::Array(contact_everyone_options.to_array())));
}
