//! MixedPartTest.php at symfony/mime v8.1.10. The `serialize()` tests wait
//! for PHP serialization of parts.
//!
//! Upstream: symfony/mime Tests/Part/Multipart/MixedPartTest.php

use symfony_mime::part::MultipartPart;

#[test]
fn testConstructor() {
    let a = MultipartPart::mixed([]);
    assert_eq!("multipart", a.get_media_type());
    assert_eq!("mixed", a.get_media_subtype());
}
