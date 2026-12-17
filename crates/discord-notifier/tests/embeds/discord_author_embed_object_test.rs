//! Upstream: symfony/discord-notifier Tests/Embeds/DiscordAuthorEmbedObjectTest.php

use php_value::Value;
use symfony_discord_notifier::embeds::DiscordAuthorEmbedObject;

#[test]
fn testCanBeInstantiated() {
    let author = DiscordAuthorEmbedObject::default()
        .name("Doe")
        .url("http://ur.l")
        .icon_url("http://icon-ur.l")
        .proxy_icon_url("http://proxy-icon-ur.l");

    let expected = super::strings(&[
        ("name", "Doe"),
        ("url", "http://ur.l"),
        ("icon_url", "http://icon-ur.l"),
        ("proxy_icon_url", "http://proxy-icon-ur.l"),
    ]);
    assert!(Value::Array(expected).identical(&Value::Array(author.array())));
}
