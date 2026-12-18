//! Upstream: symfony/discord-notifier Tests/Embeds/DiscordFooterEmbedObjectTest.php

use php_value::Value;
use symfony_discord_notifier::embeds::DiscordFooterEmbedObject;

#[test]
fn testCanBeInstantiated() {
    let author = DiscordFooterEmbedObject::default()
        .text("foo")
        .icon_url("http://icon-ur.l")
        .proxy_icon_url("http://proxy-icon-ur.l");

    let expected = super::strings(&[
        ("text", "foo"),
        ("icon_url", "http://icon-ur.l"),
        ("proxy_icon_url", "http://proxy-icon-ur.l"),
    ]);
    assert!(Value::Array(expected).identical(&Value::Array(author.array())));
}
