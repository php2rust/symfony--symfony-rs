//! MixedPartTest.php at symfony/mime v8.2.2. The `serialize()` tests use
//! `php2rs_rustfony_mime::serialization`; `createPayload()` is
//! `serialize_payload()`.
//!
//! Upstream: symfony/mime Tests/Part/Multipart/MixedPartTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_mime::Class;
use php2rs_rustfony_mime::part::{DataPart, MultipartPart, Part, TextPart};
use php2rs_rustfony_mime::serialization::{
    part_object, serialize_part, serialize_part_data, serialize_payload, unserialize_part,
};

use crate::common::{gadget, new_headers};

const MIXED: &str = "Symfony\\Component\\Mime\\Part\\Multipart\\MixedPart";

#[test]
fn testConstructor() {
    let a = MultipartPart::mixed([]);
    assert_eq!("multipart", a.get_media_type());
    assert_eq!("mixed", a.get_media_subtype());
}

#[test]
fn testSerialize() {
    let html = TextPart::new("<b>html</b>", Some("utf-8"), "html", None).unwrap();
    let alternative =
        MultipartPart::alternative([TextPart::plain("text").unwrap().into(), html.into()]);
    let data = DataPart::new("data", Some(b"file.bin"), None, None).unwrap();
    let mut part = Part::Multipart(MultipartPart::mixed([alternative.into(), data.into()]));
    let expected = part.to_string().unwrap();

    let n = unserialize_part(&serialize_part(&mut part).unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(expected, n.to_string().unwrap());
}

#[test]
fn testUnserializeNativePayload() {
    let mut data = PhpArray::new();
    data.insert(
        "\0Symfony\\Component\\Mime\\Part\\AbstractPart\0headers",
        new_headers(),
    );
    data.insert(
        "\0Symfony\\Component\\Mime\\Part\\AbstractMultipartPart\0boundary",
        Value::from("native-boundary"),
    );
    let content = part_object(&mut TextPart::plain("content").unwrap().into()).unwrap();
    data.insert(
        "\0Symfony\\Component\\Mime\\Part\\AbstractMultipartPart\0parts",
        Value::Array(PhpArray::list([content])),
    );

    let Some(Part::Multipart(part)) = unserialize_part(&serialize_payload(MIXED, &data)).unwrap()
    else {
        panic!("not a MixedPart");
    };

    assert_eq!(
        vec![Part::Text(TextPart::plain("content").unwrap())],
        part.get_parts().unwrap()
    );
    let string = String::from_utf8(part.to_string().unwrap()).unwrap();
    assert!(string.contains("--native-boundary\r\n"));
}

#[test]
fn testUnserializeRejectsObjectInBoundary() {
    let mut data = serialize_part_data(
        &mut MultipartPart::mixed([TextPart::plain("content").unwrap().into()]).into(),
    )
    .unwrap();
    data.insert("boundary", gadget("MixedPartTestToStringGadget"));
    let e = unserialize_part(&serialize_payload(MIXED, &data)).unwrap_err();
    assert_eq!(Class::BadMethodCall, e.class());
}
