//! Upstream: symfony/discord-notifier Tests/Embeds/DiscordAuthorEmbedObjectTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_discord_notifier::embeds::DiscordAuthorEmbedObject;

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
