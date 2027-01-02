//! DigestPartTest.php at symfony/mime v8.2.3.
//!
//! Upstream: symfony/mime Tests/Part/Multipart/DigestPartTest.php

use php2rs_rustfony_mime::message::Message;
use php2rs_rustfony_mime::part::{MessagePart, MultipartPart, Part};

#[test]
fn testConstructor() {
    let a = MessagePart::new(Message::default()).unwrap();
    let b = MessagePart::new(Message::default()).unwrap();
    let r = MultipartPart::digest([a.clone(), b.clone()]);
    assert_eq!("multipart", r.get_media_type());
    assert_eq!("digest", r.get_media_subtype());
    assert_eq!(
        vec![Part::Message(a), Part::Message(b)],
        r.get_parts().unwrap()
    );
}
