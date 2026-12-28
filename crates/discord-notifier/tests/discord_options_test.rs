//! Upstream: symfony/discord-notifier Tests/DiscordOptionsTest.php

use php2rs_compatibility_tools::value::datetime::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_discord_notifier::DiscordOptions;
use php2rs_rustfony_discord_notifier::embeds::{
    DiscordAuthorEmbedObject, DiscordEmbed, DiscordFooterEmbedObject, DiscordMediaEmbedObject,
};
use rstest::rstest;
use symfony_notifier::message::MessageOptionsInterface;

fn strings(entries: &[(&str, &str)]) -> PhpArray {
    PhpArray::from_iter(entries.iter().map(|(k, v)| (*k, Value::from(*v))))
}

fn date() -> DateTimeImmutable {
    php2rs_compatibility_tools::value::date_create::date_create(b"2020-10-12 9:14:15+0000", None)
        .unwrap()
        .unwrap()
}

fn song(description: &str) -> DiscordEmbed {
    DiscordEmbed::default()
        .description(description)
        .url("http://ava.tar/pic.png")
        .timestamp(&date())
        .color(2_021_216)
        .title("New song added!")
}

fn song_array(description: &str) -> PhpArray {
    PhpArray::from_iter([
        ("description", Value::from(description)),
        ("url", Value::from("http://ava.tar/pic.png")),
        ("timestamp", Value::from("2020-10-12T09:14:15+0000")),
        ("color", Value::from(2_021_216)),
        ("title", Value::from("New song added!")),
    ])
}

fn media(url: &str) -> DiscordMediaEmbedObject {
    DiscordMediaEmbedObject::default()
        .url(url)
        .proxy_url("https://proxy.ur.l/")
        .height(900)
        .width(600)
}

fn media_array(url: &str) -> PhpArray {
    PhpArray::from_iter([
        ("url", Value::from(url)),
        ("proxy_url", Value::from("https://proxy.ur.l/")),
        ("height", Value::from(900)),
        ("width", Value::from(600)),
    ])
}

fn assert_same(expected: PhpArray, actual: PhpArray) {
    let (expected, actual) = (Value::Array(expected), Value::Array(actual));
    assert!(expected.identical(&actual), "{expected:?} !== {actual:?}");
}

#[test]
fn testDiscordOptions() {
    let discord_options = DiscordOptions::default()
        .username("name of the bot")
        .avatar_url("http://ava.tar/pic.png")
        .tts(true);

    assert_same(
        PhpArray::from_iter([
            ("username", Value::from("name of the bot")),
            ("avatar_url", Value::from("http://ava.tar/pic.png")),
            ("tts", Value::from(true)),
        ]),
        discord_options.to_array(),
    );
}

#[test]
fn testDiscordEmbedFields() {
    let discord_options = DiscordOptions::default()
        .add_embed(&song("descript.io"))
        .unwrap()
        .add_embed(&song("descript.io 2"))
        .unwrap();

    assert_same(
        PhpArray::from_iter([(
            "embeds",
            Value::Array(PhpArray::list([
                Value::Array(song_array("descript.io")),
                Value::Array(song_array("descript.io 2")),
            ])),
        )]),
        discord_options.to_array(),
    );

    let discord_options = DiscordOptions::default()
        .add_embed(
            &song("descript.io")
                .footer(
                    &DiscordFooterEmbedObject::default()
                        .text("text")
                        .icon_url("icon url")
                        .proxy_icon_url("proxy icon url"),
                )
                .thumbnail(&media("https://thumb.ur.l/"))
                .image(&media("https://image.ur.l/"))
                .author(
                    &DiscordAuthorEmbedObject::default()
                        .name("name field")
                        .url("https://ur.l/")
                        .icon_url("https://icon.ur.l/")
                        .proxy_icon_url("https://proxy.ic.on/url"),
                ),
        )
        .unwrap();

    let mut embed = song_array("descript.io");
    embed.insert(
        "footer",
        Value::Array(strings(&[
            ("text", "text"),
            ("icon_url", "icon url"),
            ("proxy_icon_url", "proxy icon url"),
        ])),
    );
    embed.insert(
        "thumbnail",
        Value::Array(media_array("https://thumb.ur.l/")),
    );
    embed.insert("image", Value::Array(media_array("https://image.ur.l/")));
    embed.insert(
        "author",
        Value::Array(strings(&[
            ("name", "name field"),
            ("url", "https://ur.l/"),
            ("icon_url", "https://icon.ur.l/"),
            ("proxy_icon_url", "https://proxy.ic.on/url"),
        ])),
    );
    assert_same(
        PhpArray::from_iter([(
            "embeds",
            Value::Array(PhpArray::list([Value::Array(embed)])),
        )]),
        discord_options.to_array(),
    );
}

#[test]
fn testDiscordFooterEmbedFields() {
    let footer = DiscordFooterEmbedObject::default()
        .text("text")
        .icon_url("icon url")
        .proxy_icon_url("proxy icon url");

    assert_same(
        strings(&[
            ("text", "text"),
            ("icon_url", "icon url"),
            ("proxy_icon_url", "proxy icon url"),
        ]),
        footer.array(),
    );
}

#[test]
fn testDiscordMediaEmbedFields() {
    let media = media("https://ur.l/");
    assert_same(media_array("https://ur.l/"), media.array());
}

#[test]
fn testDiscordAuthorEmbedFields() {
    let author = DiscordAuthorEmbedObject::default()
        .name("name field")
        .url("https://ur.l/")
        .icon_url("https://icon.ur.l/")
        .proxy_icon_url("https://proxy.ic.on/url");

    assert_same(
        strings(&[
            ("name", "name field"),
            ("url", "https://ur.l/"),
            ("icon_url", "https://icon.ur.l/"),
            ("proxy_icon_url", "https://proxy.ic.on/url"),
        ]),
        author.array(),
    );
}

#[rstest]
#[case::d0(None, DiscordOptions::default())]
#[case::d1(Some("foo"), DiscordOptions::default().recipient("foo"))]
fn testGetRecipientId(#[case] expected: Option<&str>, #[case] options: DiscordOptions) {
    assert_eq!(expected.map(str::to_owned), options.recipient_id());
}

#[test]
fn testToArrayUnsetsRecipientId() {
    let options = DiscordOptions::default().recipient("foo");
    assert_same(PhpArray::new(), options.to_array());
}
