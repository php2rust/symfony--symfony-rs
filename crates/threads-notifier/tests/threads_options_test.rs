//! Upstream: symfony/threads-notifier Tests/ThreadsOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_threads_notifier::ThreadsOptions;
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
    assert_eq!(None, ThreadsOptions::default().recipient_id());
    assert_eq!(
        None,
        ThreadsOptions::default()
            .image_url("https://example.com/a.jpg")
            .recipient_id()
    );
}

#[test]
fn testImageUrlSetsMediaType() {
    let options = ThreadsOptions::default().image_url("https://example.com/a.jpg");

    assert_eq!(ThreadsOptions::MEDIA_TYPE_IMAGE, options.get_media_type());
    assert_eq!(Some("https://example.com/a.jpg"), options.get_image_url());
    assert_same_array(
        strings([
            ("media_type", "IMAGE"),
            ("image_url", "https://example.com/a.jpg"),
        ]),
        options.to_array(),
    );
}

#[test]
fn testVideoUrlSetsMediaType() {
    let options = ThreadsOptions::default().video_url("https://example.com/a.mp4");

    assert_eq!(ThreadsOptions::MEDIA_TYPE_VIDEO, options.get_media_type());
    assert_eq!(Some("https://example.com/a.mp4"), options.get_video_url());
    assert_same_array(
        strings([
            ("media_type", "VIDEO"),
            ("video_url", "https://example.com/a.mp4"),
        ]),
        options.to_array(),
    );
}

#[test]
fn testDefaultToArray() {
    assert_same_array(
        strings([("media_type", "TEXT")]),
        ThreadsOptions::default().to_array(),
    );
}
