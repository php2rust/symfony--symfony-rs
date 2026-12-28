//! Upstream: symfony/discord-notifier Tests/Embeds/DiscordFieldEmbedObjectTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_discord_notifier::embeds::DiscordFieldEmbedObject;

#[test]
fn testCanBeInstantiated() {
    let field = DiscordFieldEmbedObject::default()
        .name("foo")
        .value("bar")
        .inline(true);

    let expected = PhpArray::from_iter([
        ("name", Value::from("foo")),
        ("value", Value::from("bar")),
        ("inline", Value::from(true)),
    ]);
    assert!(Value::Array(expected).identical(&Value::Array(field.array())));
}
