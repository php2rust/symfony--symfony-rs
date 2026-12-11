//! Port of VideoTest.php. Skipped, as upstream, without an `ffprobe`
//! binary.
//!
//! Upstream: symfony/validator Tests/Constraints/VideoTest.php

use php_value::numeric::Number;
use symfony_validator::constraints::video::{Video, VideoOptions};

#[test]
fn testAttributes() {
    use crate::common::{
        attached_data, default_groups, load_attributes, my_group, property_constraint,
    };

    if Video::new(VideoOptions::default()).is_err() {
        eprintln!("skipped: the ffprobe binary is required to run this test");
        return;
    }

    let metadata = load_attributes("VideoDummy");

    let a: Video = property_constraint(&metadata, "a");
    assert_eq!(a.min_width, None);
    assert_eq!(a.max_width, None);
    assert_eq!(a.min_height, None);
    assert_eq!(a.max_height, None);

    let b: Video = property_constraint(&metadata, "b");
    assert_eq!(b.min_width, Some(50));
    assert_eq!(b.max_width, Some(200));
    assert_eq!(b.min_height, Some(50));
    assert_eq!(b.max_height, Some(200));
    assert_eq!(b.file.base.groups(), default_groups("VideoDummy"));

    let c: Video = property_constraint(&metadata, "c");
    assert_eq!(c.file.max_size(), Some(Number::Int(100_000)));
    assert_eq!(c.file.base.groups(), my_group());
    assert_eq!(c.file.base.payload, attached_data());
}
