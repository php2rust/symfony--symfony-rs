//! RelatedPartTest.php at symfony/mime v8.1.10. The parts are moved into
//! the `RelatedPart`, so the `Content-ID` checks read them from
//! `getParts()` (PHP's are the same objects). The `serialize()` tests wait
//! for PHP serialization of parts.
//!
//! Upstream: symfony/mime Tests/Part/Multipart/RelatedPartTest.php

use symfony_mime::part::{MultipartPart, Part, TextPart};

#[test]
fn testConstructor() {
    let a = Part::Text(TextPart::plain("content").unwrap());
    let b = Part::Text(TextPart::new("HTML content", Some("utf-8"), "html", None).unwrap());
    let c = Part::Text(TextPart::new("HTML content again", Some("utf-8"), "html", None).unwrap());
    let r = MultipartPart::related(a.clone(), b.clone(), [c.clone()]).unwrap();
    assert_eq!("multipart", r.get_media_type());
    assert_eq!("related", r.get_media_subtype());
    let parts = r.get_parts().unwrap();
    assert_eq!(a, parts[0]);
    assert!(!parts[0].get_headers().has("Content-ID"));
    assert!(parts[1].get_headers().has("Content-ID"));
    assert!(parts[2].get_headers().has("Content-ID"));
    // The same parts but the Content-ID headers.
    let mut b = b;
    let mut c = c;
    for (part, related) in [(&mut b, &parts[1]), (&mut c, &parts[2])] {
        let id = related.get_headers().get("Content-ID").unwrap().clone();
        part.get_headers_mut().add(id).unwrap();
    }
    assert_eq!(vec![a, b, c], parts);
}
