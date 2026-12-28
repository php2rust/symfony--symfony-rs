//! Port of AudioTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/AudioTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::numeric::Number;
use php2rs_rustfony_validator::constraints::audio::Audio;

use crate::common::{
    attached_data, default_groups, load_attributes, my_group, property_constraint,
};

#[test]
fn testAttributes() {
    let metadata = load_attributes("AudioDummy");

    let a: Audio = property_constraint(&metadata, "a");
    assert_eq!(a.file.mime_types, Value::from("audio/*"));
    assert_eq!(a.min_duration, None);
    assert_eq!(a.max_duration, None);
    assert_eq!(a.min_bitrate, None);
    assert_eq!(a.max_bitrate, None);
    assert_eq!(a.min_channels, None);
    assert_eq!(a.max_channels, None);
    assert_eq!(a.allowed_sample_rates, []);
    assert_eq!(a.allowed_codecs, []);
    assert_eq!(a.allowed_containers, []);

    let b: Audio = property_constraint(&metadata, "b");
    assert_eq!(b.min_duration, Some(Number::Int(1)));
    assert_eq!(b.max_duration, Some(Number::Int(300)));
    assert_eq!(b.min_bitrate, Some(64_000));
    assert_eq!(b.max_bitrate, Some(320_000));
    assert_eq!(
        b.allowed_sample_rates,
        [Value::Int(44_100), Value::Int(48_000)]
    );
    assert_eq!(b.min_channels, Some(1));
    assert_eq!(b.max_channels, Some(2));
    assert_eq!(b.allowed_codecs, [Value::from("mp3"), Value::from("aac")]);
    assert_eq!(
        b.allowed_containers,
        [Value::from("mp3"), Value::from("mp4")]
    );
    assert_eq!(b.file.base.groups(), default_groups("AudioDummy"));

    let c: Audio = property_constraint(&metadata, "c");
    assert_eq!(c.file.max_size(), Some(Number::Int(100_000)));
    assert_eq!(c.file.base.groups(), my_group());
    assert_eq!(c.file.base.payload, attached_data());
}
