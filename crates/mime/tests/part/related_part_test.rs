//! RelatedPartTest.php at symfony/mime v8.2.3. The parts are moved into
//! the `RelatedPart`, so the `Content-ID` checks read them from
//! `getParts()` (PHP's are the same objects). The `serialize()` tests use
//! `php2rs_rustfony_mime::serialization`.
//!
//! Upstream: symfony/mime Tests/Part/Multipart/RelatedPartTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_mime::part::{DataPart, MultipartPart, Part, TextPart};
use php2rs_rustfony_mime::serialization::{
    part_object, serialize_part, serialize_payload, unserialize_part,
};

use crate::common::new_headers;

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

#[test]
fn testSerialize() {
    let main = TextPart::new("<img src=\"cid:logo\">", Some("utf-8"), "html", None).unwrap();
    let mut image = DataPart::new("image", Some(b"logo"), Some("image/png"), None).unwrap();
    image.as_inline();
    let mut part = Part::Multipart(MultipartPart::related(main.into(), image.into(), []).unwrap());
    let expected = part.to_string().unwrap();

    let n = unserialize_part(&serialize_part(&mut part).unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(expected, n.to_string().unwrap());
}

#[test]
fn testUnserializeNativePayload() {
    let class = "Symfony\\Component\\Mime\\Part\\Multipart\\RelatedPart";
    let multipart = "Symfony\\Component\\Mime\\Part\\AbstractMultipartPart";
    let text = |body: &str| part_object(&mut TextPart::plain(body).unwrap().into()).unwrap();
    let mut data = PhpArray::new();
    data.insert(
        "\0Symfony\\Component\\Mime\\Part\\AbstractPart\0headers",
        new_headers(),
    );
    data.insert(
        format!("\0{multipart}\0boundary"),
        Value::from("native-boundary"),
    );
    data.insert(
        format!("\0{multipart}\0parts"),
        Value::Array(PhpArray::list([text("related")])),
    );
    data.insert(format!("\0{class}\0mainPart"), text("main"));

    let Some(Part::Multipart(part)) = unserialize_part(&serialize_payload(class, &data)).unwrap()
    else {
        panic!("not a RelatedPart");
    };

    assert_eq!(
        vec![
            Part::Text(TextPart::plain("main").unwrap()),
            Part::Text(TextPart::plain("related").unwrap())
        ],
        part.get_parts().unwrap()
    );
    let string = String::from_utf8(part.to_string().unwrap()).unwrap();
    assert!(string.contains("--native-boundary\r\n"));
}
