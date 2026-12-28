//! Upstream: symfony/discord-notifier Tests/Embeds/DiscordEmbedTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_discord_notifier::embeds::{DiscordEmbed, DiscordFieldEmbedObject};

#[test]
fn testCanBeInstantiated() {
    let embed = DiscordEmbed::default()
        .title("foo")
        .description("bar")
        .add_field(&DiscordFieldEmbedObject::default().name("baz").value("qux"));

    let expected = PhpArray::from_iter([
        ("title", Value::from("foo")),
        ("description", Value::from("bar")),
        (
            "fields",
            Value::Array(PhpArray::list([Value::Array(super::strings(&[
                ("name", "baz"),
                ("value", "qux"),
            ]))])),
        ),
    ]);
    assert!(Value::Array(expected).identical(&Value::Array(embed.array())));
}
