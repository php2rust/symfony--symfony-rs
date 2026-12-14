//! AlternativePartTest.php at symfony/mime v8.1.10.
//!
//! Upstream: symfony/mime Tests/Part/Multipart/AlternativePartTest.php

use symfony_mime::part::MultipartPart;

#[test]
fn testConstructor() {
    let a = MultipartPart::alternative([]);
    assert_eq!("multipart", a.get_media_type());
    assert_eq!("alternative", a.get_media_subtype());
}
