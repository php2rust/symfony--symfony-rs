//! FormDataPartTest.php at symfony/mime v8.1.10. The fields are a PHP
//! array of [`FormKey`]s and [`FormValue`]s, with the keys PHP gives them.
//! testExceptionOnFormFieldsWithDisallowedTypesInsideArray and
//! testGetPartsThrowsOnUnexpectedFieldType are `n/a` (Rust's types refuse
//! an `int` and a `stdClass` value). The `serialize()` tests use
//! `symfony_mime::serialization`. PHP's `clone $p1` shares `$p1`'s `Headers`
//! object, so `configurePart()` unfolds the headers of the expected parts
//! too: they are unfolded here by hand.
//!
//! Upstream: symfony/mime Tests/Part/Multipart/FormDataPartTest.php

use php_pcre::Pcre;
use php_value::{PhpArray, Value, base64};
use symfony_mime::part::multipart::{FormKey, FormValue};
use symfony_mime::part::{DataPart, File, MultipartPart, Part, TextPart};
use symfony_mime::serialization::{serialize_part, serialize_payload, unserialize_part};

use crate::common::{fixture, new_headers};

fn configured(mut part: TextPart, name: &str) -> TextPart {
    part.set_disposition("form-data");
    part.set_name(name);
    part.get_headers_mut().set_max_line_length(i64::MAX);
    part
}

#[test]
fn testConstructor() {
    let content = "very very long content that will not be cut even if the length is way more than 76 characters, ok?";
    let b = TextPart::plain("content").unwrap();
    let c = DataPart::from_path(fixture("mimetypes/test.gif"), None, None).unwrap();
    let f = MultipartPart::form_data([
        (FormKey::from("foo"), FormValue::from(content)),
        (FormKey::from("bar"), FormValue::from(b)),
        (FormKey::from("baz"), FormValue::from(c)),
    ]);
    assert_eq!("multipart", f.get_media_type());
    assert_eq!("form-data", f.get_media_subtype());
    let t = configured(
        TextPart::new(content, Some("utf-8"), "plain", Some("8bit")).unwrap(),
        "foo",
    );
    // `$r->setValue($b, '8bit')`: the same part made with `8bit`.
    let b = configured(
        TextPart::new("content", Some("utf-8"), "plain", Some("8bit")).unwrap(),
        "bar",
    );
    let mut c = DataPart::new(
        File::new(fixture("mimetypes/test.gif"), None),
        None,
        None,
        Some("8bit"),
    )
    .unwrap();
    c.set_disposition("form-data");
    c.set_name("baz");
    c.get_headers_mut().set_max_line_length(i64::MAX);
    assert_eq!(
        vec![Part::Text(t), Part::Text(b), Part::Data(c)],
        f.get_parts().unwrap()
    );
}

#[test]
fn testNestedArrayParts() {
    let p1 =
        || FormValue::from(TextPart::new("content", Some("utf-8"), "plain", Some("8bit")).unwrap());
    let one = |key: &str, value: FormValue| FormValue::array([(key, value)]);
    let f = MultipartPart::form_data([
        (FormKey::from("foo"), p1()),
        (
            FormKey::from("bar"),
            one("baz", FormValue::array([("0", p1()), ("qux", p1())])),
        ),
        (FormKey::from("quux"), FormValue::list([p1(), p1()])),
        (
            FormKey::from("quuz"),
            one("corge", FormValue::list([p1(), p1()])),
        ),
        (FormKey::from("2"), p1()),
        (FormKey::from("0"), p1()),
        (
            FormKey::from("bar2"),
            FormValue::array([("0", one("baz", p1())), ("baz", one("qux", p1()))]),
        ),
        // The next int keys after 2: 3, 4, ...
        (FormKey::Int(3), one("quux2", p1())),
        (FormKey::Int(4), one("quux2", FormValue::list([p1()]))),
        (
            FormKey::from("quuz2"),
            FormValue::list([one("corge", p1()), one("corge", p1())]),
        ),
        (FormKey::Int(5), one("2", p1())),
        (FormKey::Int(6), one("2", p1())),
        (FormKey::Int(7), one("0", p1())),
        (FormKey::Int(8), one("0", p1())),
        (FormKey::Int(9), one("2[0]", p1())),
        (FormKey::Int(10), one("2[1]", p1())),
        (FormKey::Int(11), one("0[0]", p1())),
        (FormKey::Int(12), one("0[1]", p1())),
        (
            FormKey::from("qux"),
            FormValue::list([
                FormValue::array([("foo", p1()), ("bar", p1())]),
                FormValue::array([("foo", p1()), ("bar", p1())]),
            ]),
        ),
    ]);

    assert_eq!("multipart", f.get_media_type());
    assert_eq!("form-data", f.get_media_subtype());

    let names = [
        "foo",
        "bar[baz][0]",
        "bar[baz][qux]",
        "quux[0]",
        "quux[1]",
        "quuz[corge][0]",
        "quuz[corge][1]",
        "2",
        "0",
        "bar2[0][baz]",
        "bar2[baz][qux]",
        "quux2",
        "quux2[0]",
        "quuz2[0][corge]",
        "quuz2[1][corge]",
        "2",
        "2",
        "0",
        "0",
        "2[0]",
        "2[1]",
        "0[0]",
        "0[1]",
        "qux[0][foo]",
        "qux[0][bar]",
        "qux[1][foo]",
        "qux[1][bar]",
    ];
    let parts: Vec<Part> = names
        .iter()
        .map(|name| {
            Part::Text(configured(
                TextPart::new("content", Some("utf-8"), "plain", Some("8bit")).unwrap(),
                name,
            ))
        })
        .collect();
    assert_eq!(parts, f.get_parts().unwrap());
}

#[test]
fn testExceptionOnFormFieldsWithIntegerKeysAndMultipleValues() {
    let p1 =
        || FormValue::from(TextPart::new("content", Some("utf-8"), "plain", Some("8bit")).unwrap());
    let f = MultipartPart::form_data([(FormKey::Int(0), FormValue::list([p1(), p1()]))]);

    let error = f.get_parts().unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mime\\Exception\\InvalidArgumentException"));
    assert_eq!(
        "Form field values with integer keys can only have one array element, the key being the field name and the value being the field value, 2 provided.",
        error.message()
    );
}

#[test]
fn testToString() {
    let file = fixture("mimetypes/test.gif");
    let p = DataPart::from_path(&file, None, None).unwrap();
    let content = std::fs::read(String::from_utf8(file).unwrap()).unwrap();
    assert_eq!(
        base64::encode(&content).into_bytes(),
        p.body_to_string().unwrap()
    );
}

#[test]
fn testContentLineLength() {
    let foo = "foo".repeat(1000);
    let bar = "bar".repeat(1000);
    let f = MultipartPart::form_data([
        (
            FormKey::from("foo"),
            FormValue::from(
                DataPart::new(foo.as_str(), Some(b"foo.txt"), Some("text/plain"), None).unwrap(),
            ),
        ),
        (FormKey::from("bar"), FormValue::from(bar.as_str())),
    ]);
    let parts = f.get_parts().unwrap();
    assert_eq!(foo.into_bytes(), parts[0].body_to_string().unwrap());
    assert_eq!(bar.into_bytes(), parts[1].body_to_string().unwrap());
}

#[test]
fn testBoundaryContentTypeHeader() {
    let f = MultipartPart::form_data([(
        FormKey::from("file"),
        FormValue::from(
            DataPart::new("data.csv", Some(b"data.csv"), Some("text/csv"), None).unwrap(),
        ),
    )]);
    let headers = f.get_prepared_headers().unwrap().to_array().unwrap();
    let pattern =
        Pcre::new(b"/^Content-Type: multipart\\/form-data; boundary=[a-zA-Z0-9\\-_]{8}$/").unwrap();
    assert!(
        pattern.is_match(&headers[0]).unwrap(),
        "{}",
        String::from_utf8_lossy(&headers[0])
    );
}

#[test]
fn testSerialize() {
    let part = MultipartPart::form_data([
        (FormKey::from("foo"), FormValue::from("bar")),
        (
            FormKey::from("baz"),
            FormValue::array([("qux", FormValue::from("quux"))]),
        ),
        (
            FormKey::from("file"),
            DataPart::new("data", Some(b"data.csv"), Some("text/csv"), None)
                .unwrap()
                .into(),
        ),
    ]);
    let expected = part.body_to_string().unwrap();

    let mut serialized = Part::Multipart(part);
    let unserialized = unserialize_part(&serialize_part(&mut serialized).unwrap())
        .unwrap()
        .unwrap();
    let (Part::Multipart(part), Part::Multipart(unserialized)) = (serialized, unserialized) else {
        panic!("not a FormDataPart");
    };

    assert_eq!(part.get_parts().unwrap(), unserialized.get_parts().unwrap());
    assert_eq!(expected, unserialized.body_to_string().unwrap());
}

#[test]
fn testUnserializeNativePayload() {
    let class = "Symfony\\Component\\Mime\\Part\\Multipart\\FormDataPart";
    let multipart = "Symfony\\Component\\Mime\\Part\\AbstractMultipartPart";
    let mut fields = PhpArray::new();
    fields.insert("foo", Value::from("bar"));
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
        Value::Array(PhpArray::new()),
    );
    data.insert(format!("\0{class}\0fields"), Value::Array(fields));

    let Some(Part::Multipart(part)) = unserialize_part(&serialize_payload(class, &data)).unwrap()
    else {
        panic!("not a FormDataPart");
    };

    assert_eq!(
        MultipartPart::form_data([(FormKey::from("foo"), FormValue::from("bar"))])
            .get_parts()
            .unwrap(),
        part.get_parts().unwrap()
    );
    assert!(
        part.body_to_string()
            .unwrap()
            .starts_with(b"--native-boundary\r\n")
    );
}

#[test]
fn testReusedDataPartKeepsBothFieldNames() {
    let file = DataPart::new("contents", Some(b"scan.pdf"), None, None).unwrap();
    let form = MultipartPart::form_data([
        (FormKey::from("front"), FormValue::from(file.clone())),
        (FormKey::from("back"), FormValue::from(file)),
    ]);

    let body = String::from_utf8(form.body_to_string().unwrap()).unwrap();

    for name in ["front", "back"] {
        let part = format!(
            "Content-Disposition: form-data; name=\"{name}\"; filename=\"scan.pdf\"\r\n\r\ncontents\r\n"
        );
        assert!(body.contains(&part), "{body}");
    }
}

#[test]
fn testGivenPartsAreNotModified() {
    let file = DataPart::new(&b"\x00\xff"[..], Some(b"scan.bin"), None, None).unwrap();
    let expected = file.to_string().unwrap();

    MultipartPart::form_data([(FormKey::from("front"), FormValue::from(file.clone()))])
        .body_to_string()
        .unwrap();

    assert_eq!(expected, file.to_string().unwrap());
}
