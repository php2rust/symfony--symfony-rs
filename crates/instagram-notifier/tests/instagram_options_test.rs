//! Upstream: symfony/instagram-notifier Tests/InstagramOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_instagram_notifier::InstagramOptions;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

fn strings<const N: usize>(entries: [(&str, &str); N]) -> PhpArray {
    entries
        .into_iter()
        .map(|(key, value)| (key, Value::from(value)))
        .collect()
}

#[test]
fn testGetRecipientIdIsAlwaysNull() {
    assert_eq!(None, InstagramOptions::default().recipient_id());
    assert_eq!(
        None,
        InstagramOptions::default()
            .image_url("https://example.com/a.jpg")
            .recipient_id()
    );
}

#[test]
fn testImageUrlSetsMediaType() {
    let options = InstagramOptions::default().image_url("https://example.com/a.jpg");

    assert_eq!(InstagramOptions::MEDIA_TYPE_IMAGE, options.get_media_type());
    assert_eq!(Some("https://example.com/a.jpg"), options.get_image_url());
    // Meta infers an image container from image_url: media_type is not sent.
    assert_same_array(
        strings([("image_url", "https://example.com/a.jpg")]),
        options.to_array(),
    );
}

#[test]
fn testVideoUrlSetsReelsMediaType() {
    let options = InstagramOptions::default()
        .video_url("https://example.com/a.mp4")
        .share_to_feed(true);

    assert_eq!(InstagramOptions::MEDIA_TYPE_REELS, options.get_media_type());
    assert_eq!(Some("https://example.com/a.mp4"), options.get_video_url());
    assert_eq!(Some(true), options.get_share_to_feed());
    assert_same_array(
        strings([
            ("media_type", "REELS"),
            ("video_url", "https://example.com/a.mp4"),
            ("share_to_feed", "true"),
        ]),
        options.to_array(),
    );
}

#[test]
fn testMediaTypeNormalizesReelAlias() {
    let options = InstagramOptions::default().media_type("REEL").unwrap();

    assert_eq!(InstagramOptions::MEDIA_TYPE_REELS, options.get_media_type());
}

#[test]
fn testDefaultToArray() {
    assert_same_array(PhpArray::new(), InstagramOptions::default().to_array());
}

#[test]
fn testShareToFeedIsSentForAnImagePost() {
    let options = InstagramOptions::default()
        .image_url("https://example.com/a.jpg")
        .share_to_feed(true);

    assert_same_array(
        strings([
            ("image_url", "https://example.com/a.jpg"),
            ("share_to_feed", "true"),
        ]),
        options.to_array(),
    );
}

#[test]
fn testUnsupportedMediaTypeIsRejected() {
    let error = InstagramOptions::default()
        .media_type("STORIES")
        .unwrap_err();

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert_eq!(
        "Unsupported Instagram media type \"STORIES\". Supported ones are \"IMAGE\", \"REELS\".",
        error.message()
    );
}
