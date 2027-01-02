//! XmlEncoderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Encoder/XmlEncoderTest.php

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::object::ArrayObject;
use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_serializer::encoder::xml_encoder::{
    AS_COLLECTION, BOOLEAN_REPR, CDATA_WRAPPING_NAME_PATTERN, DECODER_IGNORED_NODE_TYPES,
    ENCODER_IGNORED_NODE_TYPES, FORCE_COLLECTION, PRESERVE_NUMERIC_KEYS, ROOT_NODE_NAME,
    XmlEncoder,
};
use php2rs_rustfony_serializer::encoder::{DecoderInterface, EncoderInterface};
use php2rs_rustfony_serializer::exception::Class;
use php2rs_rustfony_serializer::normalizer::{
    CustomNormalizer, NormalizerInterface, SupportedTypes, SupportedTypesInterface,
};
use php2rs_rustfony_serializer::php::dom::{
    Document, DomObject, LIBXML_NOEMPTYTAG, Node, XML_COMMENT_NODE, XML_DOCUMENT_TYPE_NODE,
    XML_ELEMENT_NODE, XML_PI_NODE, simplexml_load_string,
};
use php2rs_rustfony_serializer::serializer::Serializer;
use php2rs_rustfony_serializer::{
    Component, Context, Link, LinkSlot, Result, SerializerAwareInterface, SerializerComponent,
};
use rstest::rstest;
use symfony_type_info::class_table;

use crate::fixtures::{
    fixture, new_dummy, new_normalizable_traversable_dummy, new_scalar_dummy,
    new_scalar_traversable_dummy,
};

const UNEXPECTED_VALUE: &str =
    "Symfony\\Component\\Serializer\\Exception\\UnexpectedValueException";

const EXAMPLE_DATE_TIME_STRING: &str = "2017-02-19T15:16:08+0300";

/// An encoder and the serializer it was given, kept alive with it (the
/// link is weak).
struct Encoder {
    encoder: Arc<XmlEncoder>,
    _serializer: Component,
}

/// `new Serializer($normalizers, ['xml' => new XmlEncoder()])`.
fn serializer(normalizers: Vec<Component>) -> Component {
    let encoder: Component = Arc::new(XmlEncoder::default());
    Serializer::new(normalizers, vec![encoder], PhpArray::new()).unwrap()
}

/// `$encoder->setSerializer($serializer)`.
fn with_serializer(encoder: XmlEncoder, serializer: Component) -> Encoder {
    encoder.set_serializer(Link::Weak(Arc::downgrade(&serializer)));
    Encoder {
        encoder: Arc::new(encoder),
        _serializer: serializer,
    }
}

/// `setUp()`.
fn set_up() -> Encoder {
    with_serializer(
        XmlEncoder::default(),
        serializer(vec![Arc::new(CustomNormalizer::new())]),
    )
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

fn encode(encoder: &XmlEncoder, data: &Value, context: &PhpArray) -> String {
    text(encoder.encode(data, "xml", context).unwrap().as_bytes())
}

fn decode(encoder: &XmlEncoder, source: &str, context: &PhpArray) -> Value {
    encoder.decode(source.as_bytes(), "xml", context).unwrap()
}

fn decode_error(
    encoder: &XmlEncoder,
    source: &str,
    context: &PhpArray,
) -> php2rs_rustfony_serializer::Error {
    encoder
        .decode(source.as_bytes(), "xml", context)
        .expect_err("an exception")
}

/// `ScalarDummy` with `xmlFoo`.
fn scalar_dummy(xml_foo: Value) -> Value {
    let obj = Value::Object(new_scalar_dummy());
    fixture(&obj).set("xmlFoo", xml_foo);
    obj
}

/// `validEncodeProvider()`.
fn valid_encode_provider() -> Vec<(&'static str, String, Value, PhpArray)> {
    let none = PhpArray::new;
    let xml = |body: &str| format!("<?xml version=\"1.0\"?>\n{body}\n");
    let simple_xml = || simplexml_load_string(b"<firstname>Peter</firstname>").unwrap();

    vec![
        (
            "encode scalar",
            xml("<response>foo</response>"),
            scalar_dummy(Value::from("foo")),
            none(),
        ),
        (
            "encode array object",
            xml("<response><foo>bar</foo></response>"),
            Value::new_object(ArrayObject::new(php_array!["foo" => "bar"])),
            none(),
        ),
        (
            "encode empty array object",
            xml("<response/>"),
            Value::new_object(ArrayObject::new(PhpArray::new())),
            none(),
        ),
        (
            "attributes",
            xml(concat!(
                "<response>",
                "<foo-bar id=\"1\" name=\"Bar\"/>",
                "<Foo Type=\"test\"><Bar>Test</Bar></Foo>",
                "<föo_bär>a</föo_bär>",
                "<Bar>1</Bar>",
                "<Bar>2</Bar>",
                "<Bar>3</Bar>",
                "<a>b</a>",
                "<scalars bool-true=\"1\" bool-false=\"0\" int=\"3\" float=\"3.4\" string=\"a\"/>",
                "</response>"
            )),
            scalar_dummy(Value::Array(php_array![
                "foo-bar" => php_array!["@id" => 1, "@name" => "Bar"],
                "Foo" => php_array!["Bar" => "Test", "@Type" => "test"],
                "föo_bär" => "a",
                "Bar" => php_array![1, 2, 3],
                "a" => "b",
                "scalars" => php_array![
                    "@bool-true" => true,
                    "@bool-false" => false,
                    "@int" => 3,
                    "@float" => 3.4,
                    "@string" => "a",
                ],
            ])),
            none(),
        ),
        (
            "element name valid",
            xml(concat!(
                "<response>",
                "<foo-bar>a</foo-bar>",
                "<foo_bar>a</foo_bar>",
                "<föo_bär>a</föo_bär>",
                "</response>"
            )),
            scalar_dummy(Value::Array(php_array![
                "foo-bar" => "a",
                "foo_bar" => "a",
                "föo_bär" => "a",
            ])),
            none(),
        ),
        (
            "encode SimpleXML",
            xml("<response><person><firstname>Peter</firstname></person></response>"),
            Value::Array(php_array!["person" => simple_xml()]),
            none(),
        ),
        (
            "encode XML attributes",
            "<?xml version=\"1.1\" encoding=\"utf-8\" standalone=\"yes\"?>\n<response><person><firstname>Peter</firstname></person></response>\n".to_owned(),
            Value::Array(php_array!["person" => simple_xml()]),
            php_array![
                "xml_version" => "1.1",
                "xml_encoding" => "utf-8",
                "xml_standalone" => true,
            ],
        ),
        (
            "encode removing empty tags",
            xml("<response><person><firstname>Peter</firstname></person></response>"),
            Value::Array(php_array![
                "person" => php_array!["firstname" => "Peter", "lastname" => Value::Null]
            ]),
            php_array!["remove_empty_tags" => true],
        ),
        (
            "encode not removing empty tags",
            xml("<response><person><firstname>Peter</firstname><lastname/></person></response>"),
            Value::Array(php_array![
                "person" => php_array!["firstname" => "Peter", "lastname" => Value::Null]
            ]),
            none(),
        ),
        (
            "encode with context",
            concat!(
                "<?xml version=\"1.0\"?>\n",
                "<response>\n",
                "  <person>\n",
                "    <name>George Abitbol</name>\n",
                "    <age></age>\n",
                "  </person>\n",
                "</response>\n"
            )
            .to_owned(),
            Value::Array(php_array![
                "person" => php_array!["name" => "George Abitbol", "age" => Value::Null]
            ]),
            php_array![
                "xml_format_output" => true,
                "save_options" => LIBXML_NOEMPTYTAG,
            ],
        ),
        (
            "encode scalar root attributes",
            xml("<response eye-color=\"brown\">Paul</response>"),
            Value::Array(php_array!["#" => "Paul", "@eye-color" => "brown"]),
            none(),
        ),
        (
            "encode root attributes",
            xml("<response eye-color=\"brown\"><firstname>Paul</firstname></response>"),
            Value::Array(php_array!["firstname" => "Paul", "@eye-color" => "brown"]),
            none(),
        ),
        (
            "encode with CDATA wrapping with default pattern #1",
            xml("<response><firstname><![CDATA[Paul & Martha <or Me>]]></firstname></response>"),
            Value::Array(php_array!["firstname" => "Paul & Martha <or Me>"]),
            none(),
        ),
        (
            "encode with CDATA wrapping with default pattern #2",
            xml("<response><lastname>O'Donnel</lastname></response>"),
            Value::Array(php_array!["lastname" => "O'Donnel"]),
            none(),
        ),
        (
            "encode with CDATA wrapping with default pattern #3",
            xml("<response><firstname><![CDATA[Paul & Martha]]></firstname></response>"),
            Value::Array(php_array!["firstname" => "Paul & Martha"]),
            none(),
        ),
        (
            "encode with CDATA wrapping with custom pattern #1",
            xml("<response><firstname><![CDATA[Paul & Martha <or Me>]]></firstname></response>"),
            Value::Array(php_array!["firstname" => "Paul & Martha <or Me>"]),
            php_array!["cdata_wrapping_pattern" => "/[<>&\"']/"],
        ),
        (
            "encode with CDATA wrapping with custom pattern #2",
            xml("<response><lastname><![CDATA[O'Donnel]]></lastname></response>"),
            Value::Array(php_array!["lastname" => "O'Donnel"]),
            php_array!["cdata_wrapping_pattern" => "/[<>&\"']/"],
        ),
        (
            "encode with CDATA wrapping with custom pattern #3",
            xml("<response><firstname>Paul and Martha</firstname></response>"),
            Value::Array(php_array!["firstname" => "Paul and Martha"]),
            php_array!["cdata_wrapping_pattern" => "/[<>&\"']/"],
        ),
        (
            "enable CDATA wrapping",
            xml("<response><firstname><![CDATA[Paul & Martha <or Me>]]></firstname></response>"),
            Value::Array(php_array!["firstname" => "Paul & Martha <or Me>"]),
            php_array!["cdata_wrapping" => true],
        ),
        (
            "disable CDATA wrapping",
            xml("<response><firstname>Paul &amp; Martha &lt;or Me&gt;</firstname></response>"),
            Value::Array(php_array!["firstname" => "Paul & Martha <or Me>"]),
            php_array!["cdata_wrapping" => false],
        ),
        (
            "encode scalar with attribute",
            xml("<response><person eye-color=\"brown\">Peter</person></response>"),
            Value::Array(php_array![
                "person" => php_array!["@eye-color" => "brown", "#" => "Peter"]
            ]),
            none(),
        ),
        ("encode", xml_source(), get_object(), none()),
        (
            "encode with namespace",
            namespaced_xml_source(),
            Value::Array(namespaced_array()),
            none(),
        ),
    ]
}

#[test]
fn testEncode() {
    let encoder = set_up();
    for (name, expected, data, context) in valid_encode_provider() {
        assert_eq!(
            encode(&encoder.encoder, &data, &context),
            expected,
            "data set \"{name}\""
        );
    }
}

#[test]
fn testEncodeSerializerXmlRootNodeNameOption() {
    let options = php_array![ROOT_NODE_NAME => "test"];
    let serializer = serializer(Vec::new());
    let _encoder = with_serializer(XmlEncoder::default(), Arc::clone(&serializer));

    let array = Value::Array(php_array![
        "person" => php_array!["@eye-color" => "brown", "#" => "Peter"]
    ]);

    let expected =
        "<?xml version=\"1.0\"?>\n<test><person eye-color=\"brown\">Peter</person></test>\n";

    let output = serializer
        .as_serializer()
        .unwrap()
        .serialize(&array, "xml", &options)
        .unwrap();
    assert_eq!(text(output.as_bytes()), expected);
}

#[test]
fn testEncodeTraversableWhenNormalizable() {
    let serializer = serializer(vec![Arc::new(CustomNormalizer::new())]);
    let _encoder = with_serializer(XmlEncoder::default(), Arc::clone(&serializer));

    let expected = "<?xml version=\"1.0\"?>\n<response><foo>normalizedFoo</foo><bar>normalizedBar</bar></response>\n";

    let output = serializer
        .as_serializer()
        .unwrap()
        .serialize(
            &Value::Object(new_normalizable_traversable_dummy()),
            "xml",
            &PhpArray::new(),
        )
        .unwrap();
    assert_eq!(text(output.as_bytes()), expected);
}

#[test]
fn testDocTypeIsNotAllowed() {
    let encoder = set_up();
    let error = encoder
        .encoder
        .decode(
            b"<?xml version=\"1.0\"?><!DOCTYPE foo><foo></foo>",
            "foo",
            &PhpArray::new(),
        )
        .unwrap_err();
    assert!(error.is_a(UNEXPECTED_VALUE));
    assert_eq!(error.get_message(), "Document types are not allowed.");
}

#[test]
fn testDecodeWithoutRootNode() {
    let encoder = set_up();
    let error = decode_error(
        &encoder.encoder,
        "<?xml version=\"1.0\"?><foo></foo>",
        &php_array![DECODER_IGNORED_NODE_TYPES => php_array![XML_ELEMENT_NODE]],
    );
    assert!(error.is_a(UNEXPECTED_VALUE));
    assert_eq!(
        error.get_message(),
        "Invalid XML data, it does not contain a root node."
    );
}

#[test]
fn testDecodeScalar() {
    let encoder = set_up();
    let source = "<?xml version=\"1.0\"?>\n<response>foo</response>\n";

    assert_eq!(
        decode(&encoder.encoder, source, &PhpArray::new()),
        Value::from("foo")
    );
}

/// `assertSame(['@index' => $index, '#' => 'Name'], decode(...))` for
/// `<document index="...">Name</document>`.
fn assert_index(index: &str, expected: Value) {
    let encoder = set_up();
    let source = format!("<?xml version=\"1.0\"?>\n<document index=\"{index}\">Name</document>");
    assert_eq!(
        decode(&encoder.encoder, &source, &PhpArray::new()),
        Value::Array(php_array!["@index" => expected, "#" => "Name"])
    );
}

#[test]
fn testDecodeBigDigitAttributes() {
    assert_index(
        "182077241760011681341821060401202210011000045913000000017100",
        Value::Float(
            182_077_241_760_011_681_341_821_060_401_202_210_011_000_045_913_000_000_017_100.0,
        ),
    );
}

#[test]
fn testDecodeNegativeIntAttribute() {
    assert_index("-1234", Value::Int(-1234));
}

#[test]
fn testDecodeFloatAttribute() {
    assert_index("12.11", Value::Float(12.11));
}

#[test]
fn testDecodeNegativeFloatAttribute() {
    assert_index("-12.11", Value::Float(-12.11));
}

#[test]
fn testDecodeFloatAttributeWithZeroWholeNumber() {
    assert_index("0.123", Value::Float(0.123));
}

#[test]
fn testNoTypeCastRootAttribute() {
    let encoder = set_up();
    let source = "<?xml version=\"1.0\"?>\n<document a=\"123\"></document>";

    let data = decode(
        &encoder.encoder,
        source,
        &php_array!["xml_type_cast_attributes" => false],
    );
    assert_eq!(data, Value::Array(php_array!["@a" => "123", "#" => ""]));
}

#[test]
fn testNoTypeCastAttribute() {
    let encoder = set_up();
    let source = concat!(
        "<?xml version=\"1.0\"?>\n",
        "<document a=\"018\" b=\"-12.11\">\n",
        "    <node a=\"018\" b=\"-12.11\"/>\n",
        "</document>"
    );

    let data = decode(
        &encoder.encoder,
        source,
        &php_array!["xml_type_cast_attributes" => false],
    );
    let expected = php_array![
        "@a" => "018",
        "@b" => "-12.11",
        "node" => php_array!["@a" => "018", "@b" => "-12.11", "#" => ""],
    ];
    assert_eq!(data, Value::Array(expected));
}

#[test]
fn testDoesNotTypeCastStringsStartingWith0() {
    let encoder = set_up();
    let source = "<?xml version=\"1.0\"?>\n<document a=\"018\"></document>";

    let data = decode(&encoder.encoder, source, &PhpArray::new());
    assert_eq!(
        data.as_array().unwrap().get(&"@a".into()),
        Some(&Value::from("018"))
    );
}

#[test]
fn testEncodeException() {
    // PHP 8.4.27 runs libxml 2.9.14 (< 2.13): the warning is raised.
    let encoder = set_up();
    let error = encoder
        .encoder
        .encode(
            &Value::from("Invalid character: \u{7}"),
            "xml",
            &PhpArray::new(),
        )
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Serializer\\Exception\\NotEncodableValueException"));
}

#[test]
fn testEncodeNestedTraversableWhenNormalizable() {
    let serializer = serializer(vec![Arc::new(CustomNormalizer::new())]);

    let expected = "<?xml version=\"1.0\"?>\n<response><scalar>normalized</scalar><nested><foo>normalizedFoo</foo><bar>normalizedBar</bar></nested></response>\n";

    let data = Value::Array(php_array![
        "scalar" => Value::Object(new_scalar_traversable_dummy()),
        "nested" => Value::Object(new_normalizable_traversable_dummy()),
    ]);

    let output = serializer
        .as_serializer()
        .unwrap()
        .serialize(&data, "xml", &PhpArray::new())
        .unwrap();
    assert_eq!(text(output.as_bytes()), expected);
}

/// `get_object_vars($this->getObject())`.
fn object_vars() -> Value {
    Value::Array(get_object().as_object().unwrap().properties())
}

#[test]
fn testDecode() {
    let encoder = set_up();
    assert_equals(
        &decode(&encoder.encoder, &xml_source(), &PhpArray::new()),
        &object_vars(),
    );
}

#[test]
fn testDecodeCdataWrapping() {
    let encoder = set_up();
    let xml = "<?xml version=\"1.0\"?>\n<response><firstname><![CDATA[Paul <or Me>]]></firstname></response>\n";

    assert_eq!(
        decode(&encoder.encoder, xml, &PhpArray::new()),
        Value::Array(php_array!["firstname" => "Paul <or Me>"])
    );
}

#[test]
fn testDecodeCdataWrappingAndWhitespace() {
    let encoder = set_up();
    let xml = "<?xml version=\"1.0\"?>\n<response><firstname>\n<![CDATA[Paul <or Me>]]></firstname></response>\n";

    assert_eq!(
        decode(&encoder.encoder, xml, &PhpArray::new()),
        Value::Array(php_array!["firstname" => "Paul <or Me>"])
    );
}

/// `assertEquals()` of two arrays: the same pairs, in any order.
fn assert_equals(actual: &Value, expected: &Value) {
    match (actual, expected) {
        (Value::Array(a), Value::Array(e)) => {
            assert_eq!(a.len(), e.len(), "{actual:?} != {expected:?}");
            for (key, value) in e.iter() {
                let Some(found) = a.get(key) else {
                    panic!("missing key {key:?} in {actual:?}");
                };
                assert_equals(found, value);
            }
        }
        _ => assert!(
            php2rs_compatibility_tools::value::compare::loose_equals(actual, expected),
            "{actual:?} != {expected:?}"
        ),
    }
}

#[test]
fn testDecodeWithNamespace() {
    let encoder = set_up();
    let source = namespaced_xml_source();
    let array = Value::Array(namespaced_array());

    assert_equals(&decode(&encoder.encoder, &source, &PhpArray::new()), &array);

    let source = concat!(
        "<?xml version=\"1.0\"?>\n",
        "<response xmlns=\"http://www.w3.org/2005/Atom\" xmlns:app=\"http://www.w3.org/2007/app\" app:foo=\"bar\">",
        "</response>\n"
    );

    assert_equals(
        &decode(&encoder.encoder, source, &PhpArray::new()),
        &Value::Array(php_array![
            "@xmlns" => "http://www.w3.org/2005/Atom",
            "@xmlns:app" => "http://www.w3.org/2007/app",
            "@app:foo" => "bar",
            "#" => "",
        ]),
    );
}

#[test]
fn testDecodeScalarWithAttribute() {
    let encoder = set_up();
    let source = "<?xml version=\"1.0\"?>\n<response><person eye-color=\"brown\">Peter</person></response>\n";

    assert_equals(
        &decode(&encoder.encoder, source, &PhpArray::new()),
        &Value::Array(php_array![
            "person" => php_array!["@eye-color" => "brown", "#" => "Peter"]
        ]),
    );
}

#[test]
fn testDecodeScalarRootAttributes() {
    let encoder = set_up();
    let source = "<?xml version=\"1.0\"?>\n<person eye-color=\"brown\">Peter</person>\n";

    assert_equals(
        &decode(&encoder.encoder, source, &PhpArray::new()),
        &Value::Array(php_array!["#" => "Peter", "@eye-color" => "brown"]),
    );
}

#[test]
fn testDecodeRootAttributes() {
    let encoder = set_up();
    let source = "<?xml version=\"1.0\"?>\n<person eye-color=\"brown\"><firstname>Peter</firstname><lastname>Mac Calloway</lastname></person>\n";

    assert_equals(
        &decode(&encoder.encoder, source, &PhpArray::new()),
        &Value::Array(php_array![
            "firstname" => "Peter",
            "lastname" => "Mac Calloway",
            "@eye-color" => "brown",
        ]),
    );
}

/// The `people` of the decode tests.
fn people() -> Value {
    Value::Array(php_array![
        "person" => php_array![
            php_array!["firstname" => "Benjamin", "lastname" => "Alexandre"],
            php_array!["firstname" => "Damien", "lastname" => "Clay"],
        ]
    ])
}

#[test]
fn testDecodeArray() {
    let encoder = set_up();
    let source = concat!(
        "<?xml version=\"1.0\"?>\n",
        "<response>",
        "<people>",
        "<person><firstname>Benjamin</firstname><lastname>Alexandre</lastname></person>",
        "<person><firstname>Damien</firstname><lastname>Clay</lastname></person>",
        "</people>",
        "</response>\n"
    );

    assert_equals(
        &decode(&encoder.encoder, source, &PhpArray::new()),
        &Value::Array(php_array!["people" => people()]),
    );
}

#[test]
fn testDecodeXMLWithProcessInstruction() {
    let encoder = set_up();
    let source = r#"<?xml version="1.0"?>
<?xml-stylesheet type="text/xsl" href="/xsl/xmlverbatimwrapper.xsl"?>
    <?display table-view?>
    <?sort alpha-ascending?>
    <response>
        <foo>foo</foo>
        <?textinfo whitespace is allowed ?>
        <bar>a</bar>
        <bar>b</bar>
        <baz>
            <key>val</key>
            <key2>val</key2>
            <item key="A B">bar</item>
            <item>
                <title>title1</title>
            </item>
            <?item ignore-title ?>
            <item>
                <title>title2</title>
            </item>
            <Barry>
                <FooBar id="1">
                    <Baz>Ed</Baz>
                </FooBar>
            </Barry>
        </baz>
        <qux>1</qux>
    </response>
    <?instruction <value> ?>"#;

    assert_equals(
        &decode(&encoder.encoder, source, &PhpArray::new()),
        &object_vars(),
    );
}

#[test]
fn testCDataNamePattern() {
    let encoder = set_up();
    let expected = "<?xml version=\"1.0\"?>\n<response><person><firstname><![CDATA[Benjamin]]></firstname><lastname><![CDATA[Alexandre]]></lastname><other>data</other></person><person><firstname><![CDATA[Damien]]></firstname><lastname><![CDATA[Clay]]></lastname><other>data</other></person></response>\n";
    let source = Value::Array(php_array![
        "person" => php_array![
            php_array!["firstname" => "Benjamin", "lastname" => "Alexandre", "other" => "data"],
            php_array!["firstname" => "Damien", "lastname" => "Clay", "other" => "data"],
        ]
    ]);

    assert_eq!(
        encode(
            &encoder.encoder,
            &source,
            &php_array![CDATA_WRAPPING_NAME_PATTERN => "/(firstname|lastname)/"]
        ),
        expected
    );
}

const PEOPLE_SOURCE: &str = r#"<?xml version="1.0"?>
<people>
    <person>
        <firstname>Benjamin</firstname>
        <lastname>Alexandre</lastname>
    </person>
    <person>
        <firstname>Damien</firstname>
        <lastname>Clay</lastname>
    </person>
</people>"#;

#[test]
fn testDecodeIgnoreWhiteSpace() {
    let encoder = set_up();
    assert_equals(
        &decode(&encoder.encoder, PEOPLE_SOURCE, &PhpArray::new()),
        &people(),
    );
}

#[test]
fn testDecodeIgnoreComments() {
    let encoder = set_up();
    let source = r#"<?xml version="1.0"?>
<!-- This comment should not become the root node. -->
<people>
    <person>
        <!-- Even if the first comment didn't become the root node, we don't
             want this comment either. -->
        <firstname>Benjamin</firstname>
        <lastname>Alexandre</lastname>
    </person>
    <person>
        <firstname>Damien</firstname>
        <lastname>Clay</lastname>
    </person>
</people>"#;

    assert_equals(
        &decode(&encoder.encoder, source, &PhpArray::new()),
        &people(),
    );
}

#[test]
fn testDecodeIgnoreDocumentType() {
    let encoder = set_up();
    let source = PEOPLE_SOURCE.replace(
        "<?xml version=\"1.0\"?>\n",
        "<?xml version=\"1.0\"?>\n<!DOCTYPE people>\n",
    );
    assert_equals(
        &decode(
            &encoder.encoder,
            &source,
            &php_array![DECODER_IGNORED_NODE_TYPES => php_array![XML_DOCUMENT_TYPE_NODE]],
        ),
        &people(),
    );
}

#[test]
fn testDecodePreserveComments() {
    let source = r#"<?xml version="1.0"?>
<people>
    <person>
        <!-- This comment should be decoded. -->
        <firstname>Benjamin</firstname>
        <lastname>Alexandre</lastname>
    </person>
    <person>
        <firstname>Damien</firstname>
        <lastname>Clay</lastname>
    </person>
</people>"#;

    let encoder = with_serializer(
        XmlEncoder::new(&php_array![
            ROOT_NODE_NAME => "people",
            DECODER_IGNORED_NODE_TYPES => php_array![XML_PI_NODE],
        ]),
        serializer(vec![Arc::new(CustomNormalizer::new())]),
    );

    let expected = Value::Array(php_array![
        "person" => php_array![
            php_array![
                "firstname" => "Benjamin",
                "lastname" => "Alexandre",
                "#comment" => " This comment should be decoded. ",
            ],
            php_array!["firstname" => "Damien", "lastname" => "Clay"],
        ]
    ]);

    assert_equals(
        &decode(&encoder.encoder, source, &PhpArray::new()),
        &expected,
    );
}

#[test]
fn testDecodeAlwaysAsCollection() {
    let encoder = with_serializer(
        XmlEncoder::new(&php_array![ROOT_NODE_NAME => "response"]),
        serializer(vec![Arc::new(CustomNormalizer::new())]),
    );

    let source = r#"<?xml version="1.0"?>
<order_rows nodeType="order_row" virtualEntity="true">
    <order_row>
        <id><![CDATA[16]]></id>
        <test><![CDATA[16]]></test>
    </order_row>
</order_rows>"#;
    let expected = Value::Array(php_array![
        "@nodeType" => "order_row",
        "@virtualEntity" => "true",
        "order_row" => php_array![php_array![
            "id" => php_array![16],
            "test" => php_array![16],
        ]],
    ]);

    assert_equals(
        &decode(
            &encoder.encoder,
            source,
            &php_array!["as_collection" => true],
        ),
        &expected,
    );
}

#[test]
fn testDecodeGivenAttributeAlwaysAsCollection() {
    let source = "<order_rows>
    <order_row>
        <id>1</id>
        <price>1200</price>
    </order_row>
</order_rows>";
    let encoder = set_up();

    assert_equals(
        &decode(
            &encoder.encoder,
            source,
            &php_array![FORCE_COLLECTION => php_array!["order_row"]],
        ),
        &Value::Array(php_array![
            "order_row" => php_array![php_array!["id" => 1, "price" => 1200]],
        ]),
    );
    assert_same(
        &decode(
            &encoder.encoder,
            source,
            &php_array![FORCE_COLLECTION => php_array!["order_row"], AS_COLLECTION => true],
        ),
        &php_array!["order_row" => php_array![
            php_array!["id" => php_array!["1"], "price" => php_array!["1200"]],
        ]],
    );
}

#[track_caller]
fn assert_same(actual: &Value, expected: &PhpArray) {
    let expected = Value::Array(expected.clone());
    assert!(actual.identical(&expected), "{actual:?} !== {expected:?}");
}

#[test]
fn testDecodeForceCollectionWithMultipleChildrenSiblingsCommentsAndAttributes() {
    let encoder = set_up();
    let context = php_array![FORCE_COLLECTION => php_array!["order_row", "tag"]];
    let source = r#"<order count="2">
    <!-- rows -->
    <id>42</id>
    <order_row>
        <id>1</id>
        <price>1200</price>
        <tag>sale</tag>
    </order_row>
    <order_row>
        <id>2</id>
        <price>1500</price>
    </order_row>
    <total>2700</total>
</order>"#;

    assert_same(
        &decode(&encoder.encoder, source, &context),
        &php_array![
            "@count" => 2,
            "id" => "42",
            "order_row" => php_array![
                php_array!["id" => "1", "price" => "1200", "tag" => php_array!["sale"]],
                php_array!["id" => "2", "price" => "1500"],
            ],
            "total" => "2700",
        ],
    );

    let single_with_comment_and_sibling = "<order>
    <!-- single row -->
    <order_row>
        <id>1</id>
        <tag>sale</tag>
    </order_row>
    <total>5</total>
</order>";

    assert_same(
        &decode(&encoder.encoder, single_with_comment_and_sibling, &context),
        &php_array![
            "order_row" => php_array![php_array!["id" => "1", "tag" => php_array!["sale"]]],
            "total" => "5",
        ],
    );
}

#[test]
fn testDecodeWithoutItemHash() {
    let encoder = set_up();
    let obj = scalar_dummy(Value::Array(php_array![
        "foo-bar" => php_array![
            "@key" => "value",
            "item" => php_array!["@key" => "key", "key-val" => "val"],
        ],
        "Foo" => php_array!["Bar" => "Test", "@Type" => "test"],
        "föo_bär" => "a",
        "Bar" => php_array![1, 2, 3],
        "a" => "b",
    ]));
    let expected = Value::Array(php_array![
        "foo-bar" => php_array![
            "@key" => "value",
            "key" => php_array!["@key" => "key", "key-val" => "val"],
        ],
        "Foo" => php_array!["Bar" => "Test", "@Type" => "test"],
        "föo_bär" => "a",
        "Bar" => php_array![1, 2, 3],
        "a" => "b",
    ]);
    let xml = encode(&encoder.encoder, &obj, &PhpArray::new());
    assert_equals(&decode(&encoder.encoder, &xml, &PhpArray::new()), &expected);
}

#[test]
fn testDecodeItemWithAdditionalAttributes() {
    let encoder = set_up();
    let source = "<?xml version=\"1.0\"?>\n<response><item key=\"0\" foo=\"bar\"/><item key=\"1\" foo=\"baz\">qux</item><item key=\"2\">quux</item></response>\n";

    let expected = Value::Array(php_array![
        0 => php_array!["@key" => 0, "@foo" => "bar", "#" => ""],
        1 => php_array!["@key" => 1, "@foo" => "baz", "#" => "qux"],
        2 => "quux",
    ]);

    assert_eq!(decode(&encoder.encoder, source, &PhpArray::new()), expected);
}

#[test]
fn testDecodeInvalidXml() {
    let encoder = set_up();
    let error = decode_error(
        &encoder.encoder,
        "<?xml version=\"1.0\"?><invalid><xml>",
        &PhpArray::new(),
    );
    assert!(error.is_a(UNEXPECTED_VALUE));
}

#[test]
fn testPreventsComplexExternalEntities() {
    let encoder = set_up();
    let error = decode_error(
        &encoder.encoder,
        "<?xml version=\"1.0\"?><!DOCTYPE scan[<!ENTITY test SYSTEM \"php://filter/read=convert.base64-encode/resource=XmlEncoderTest.php\">]><scan>&test;</scan>",
        &PhpArray::new(),
    );
    assert!(error.is_a(UNEXPECTED_VALUE));
}

#[test]
fn testDecodeEmptyXml() {
    let encoder = set_up();
    let error = decode_error(&encoder.encoder, " ", &PhpArray::new());
    assert!(error.is_a(UNEXPECTED_VALUE));
    assert_eq!(error.get_message(), "Invalid XML data, it cannot be empty.");
}

fn xml_source() -> String {
    concat!(
        "<?xml version=\"1.0\"?>\n",
        "<response>",
        "<foo>foo</foo>",
        "<bar>a</bar><bar>b</bar>",
        "<baz><key>val</key><key2>val</key2><item key=\"A B\">bar</item>",
        "<item><title>title1</title></item><item><title>title2</title></item>",
        "<Barry><FooBar id=\"1\"><Baz>Ed</Baz></FooBar></Barry></baz>",
        "<qux>1</qux>",
        "</response>\n"
    )
    .to_owned()
}

fn namespaced_xml_source() -> String {
    concat!(
        "<?xml version=\"1.0\"?>\n",
        "<response xmlns=\"http://www.w3.org/2005/Atom\" xmlns:app=\"http://www.w3.org/2007/app\" xmlns:media=\"http://search.yahoo.com/mrss/\" xmlns:gd=\"http://schemas.google.com/g/2005\" xmlns:yt=\"http://gdata.youtube.com/schemas/2007\">",
        "<qux>1</qux>",
        "<app:foo>foo</app:foo>",
        "<yt:bar>a</yt:bar><yt:bar>b</yt:bar>",
        "<media:baz><media:key>val</media:key><media:key2>val</media:key2><item key=\"A B\">bar</item>",
        "<item><title>title1</title></item><item><title>title2</title></item>",
        "<Barry size=\"large\"><FooBar gd:id=\"1\"><Baz>Ed</Baz></FooBar></Barry></media:baz>",
        "</response>\n"
    )
    .to_owned()
}

fn namespaced_array() -> PhpArray {
    php_array![
        "@xmlns" => "http://www.w3.org/2005/Atom",
        "@xmlns:app" => "http://www.w3.org/2007/app",
        "@xmlns:media" => "http://search.yahoo.com/mrss/",
        "@xmlns:gd" => "http://schemas.google.com/g/2005",
        "@xmlns:yt" => "http://gdata.youtube.com/schemas/2007",
        "qux" => "1",
        "app:foo" => "foo",
        "yt:bar" => php_array!["a", "b"],
        "media:baz" => php_array![
            "media:key" => "val",
            "media:key2" => "val",
            "A B" => "bar",
            "item" => php_array![
                php_array!["title" => "title1"],
                php_array!["title" => "title2"],
            ],
            "Barry" => php_array![
                "@size" => "large",
                "FooBar" => php_array!["Baz" => "Ed", "@gd:id" => 1],
            ],
        ],
    ]
}

/// `getObject()`.
fn get_object() -> Value {
    let obj = Value::Object(new_dummy());
    let dummy = fixture(&obj);
    dummy.set("foo", Value::from("foo"));
    dummy.set("bar", Value::Array(php_array!["a", "b"]));
    dummy.set(
        "baz",
        Value::Array(php_array![
            "key" => "val",
            "key2" => "val",
            "A B" => "bar",
            "item" => php_array![php_array!["title" => "title1"], php_array!["title" => "title2"]],
            "Barry" => php_array!["FooBar" => php_array!["Baz" => "Ed", "@id" => 1]],
        ]),
    );
    dummy.set("qux", Value::from("1"));
    obj
}

#[test]
fn testEncodeXmlWithBoolValue() {
    let encoder = set_up();
    let expected = "<?xml version=\"1.0\"?>\n<response><foo>1</foo><bar>0</bar></response>\n";

    let actual = encode(
        &encoder.encoder,
        &Value::Array(php_array!["foo" => true, "bar" => false]),
        &PhpArray::new(),
    );

    assert_eq!(actual, expected);
}

/// The document with the root `<response ...>` that `$data` gives.
#[track_caller]
fn assert_encoded(encoder: &XmlEncoder, response: &str, data: &Value, context: &PhpArray) {
    assert_eq!(
        format!("<?xml version=\"1.0\"?>\n{response}\n"),
        encode(encoder, data, context)
    );
}

#[test]
fn testEncodeXmlWithBooleanRepr() {
    assert_encoded(
        &set_up().encoder,
        r#"<response active="true"><foo>true</foo><bar>false</bar></response>"#,
        &Value::Array(php_array!["@active" => true, "foo" => true, "bar" => false]),
        &php_array![BOOLEAN_REPR => php_array!["true", "false"]],
    );
}

#[test]
fn testEncodeXmlWithCustomBooleanRepr() {
    assert_encoded(
        &XmlEncoder::new(&php_array![BOOLEAN_REPR => php_array!["yes", "no"]]),
        r#"<response enabled="yes"><foo>yes</foo><bar>no</bar></response>"#,
        &Value::Array(php_array!["@enabled" => true, "foo" => true, "bar" => false]),
        &PhpArray::new(),
    );
}

#[test]
fn testEncodeScalarRootBooleanWithBooleanRepr() {
    assert_encoded(
        &set_up().encoder,
        "<response>true</response>",
        &Value::Bool(true),
        &php_array![BOOLEAN_REPR => php_array!["true", "false"]],
    );
}

#[test]
fn testEncodeBooleansAsIntegersByDefault() {
    assert_encoded(
        &set_up().encoder,
        r#"<response active="1"><foo>1</foo><bar>0</bar></response>"#,
        &Value::Array(php_array!["@active" => true, "foo" => true, "bar" => false]),
        &PhpArray::new(),
    );
}

/// `provideInvalidBooleanRepr()`.
#[rstest]
#[case::not_an_array("true")]
#[case::one_element(php_array!["true"])]
#[case::three_elements(php_array!["true", "false", "maybe"])]
#[case::non_string_elements(php_array![1, 0])]
#[case::associative_array(php_array!["true" => "yes", "false" => "no"])]
#[case::empty_true(php_array!["", "no"])]
#[case::empty_false(php_array!["yes", ""])]
fn testEncodeWithInvalidBooleanReprThrows(#[case] boolean_repr: impl Into<Value>) {
    let context = php_array![BOOLEAN_REPR => boolean_repr.into()];
    let error = set_up()
        .encoder
        .encode(&Value::Array(php_array!["foo" => true]), "xml", &context)
        .unwrap_err();

    assert_eq!(error.class, Class::InvalidArgument);
    assert_eq!(
        error.message,
        "The \"xml_boolean_repr\" context option must be a list of the two non-empty strings representing true and false, e.g. [\"true\", \"false\"]."
    );
}

#[test]
fn testEncodeXmlWithBooleanReprDisabledInContext() {
    assert_encoded(
        &XmlEncoder::new(&php_array![BOOLEAN_REPR => php_array!["yes", "no"]]),
        r#"<response active="1"><foo>0</foo></response>"#,
        &Value::Array(php_array!["@active" => true, "foo" => false]),
        &php_array![BOOLEAN_REPR => Value::Null],
    );
}

#[test]
fn testEncodeXmlWithDomNodeValue() {
    let encoder = set_up();
    let expected =
        "<?xml version=\"1.0\"?>\n<response><foo>bar</foo><bar>foo &amp; bar</bar></response>\n";

    let actual = encode(
        &encoder.encoder,
        &Value::Array(php_array![
            "foo" => DomObject::node(Node::Text(b"bar".to_vec())),
            "bar" => DomObject::node(Node::Text(b"foo & bar".to_vec())),
        ]),
        &PhpArray::new(),
    );

    assert_eq!(actual, expected);
}

/// `createMockDateTimeNormalizer()`: normalizes the example date into its
/// string, once.
#[derive(Debug, Default)]
struct MockDateTimeNormalizer;

fn is_example_date(data: &Value) -> bool {
    data.as_object()
        .and_then(|o| o.downcast_ref::<DateTimeImmutable>())
        .is_some_and(|d| *d == example_date())
}

fn example_date() -> DateTimeImmutable {
    DateTimeImmutable::new(EXAMPLE_DATE_TIME_STRING, None).unwrap()
}

impl SupportedTypesInterface for MockDateTimeNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![("DateTimeImmutable".to_owned(), Some(true))]
    }
}

impl NormalizerInterface for MockDateTimeNormalizer {
    fn normalize(&self, data: &Value, format: Option<&str>, context: &Context) -> Result<Value> {
        assert!(is_example_date(data));
        assert_eq!(format, Some("xml"));
        assert!(context.is_empty());
        Ok(Value::from(EXAMPLE_DATE_TIME_STRING))
    }

    fn supports_normalization(
        &self,
        data: &Value,
        format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        assert!(is_example_date(data));
        assert_eq!(format, Some("xml"));
        Ok(true)
    }
}

impl SerializerComponent for MockDateTimeNormalizer {
    fn debug_type(&self) -> String {
        "MockObject_NormalizerInterface".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }
}

/// `createXmlEncoderWithDateTimeNormalizer()`.
fn xml_encoder_with_date_time_normalizer() -> Encoder {
    with_serializer(
        XmlEncoder::default(),
        serializer(vec![Arc::new(MockDateTimeNormalizer)]),
    )
}

#[test]
fn testEncodeXmlWithDateTimeObjectValue() {
    let encoder = xml_encoder_with_date_time_normalizer();

    let actual = encode(
        &encoder.encoder,
        &Value::Array(php_array!["dateTime" => Value::new_object(example_date())]),
        &PhpArray::new(),
    );

    assert_eq!(
        actual,
        format!(
            "<?xml version=\"1.0\"?>\n<response><dateTime>{EXAMPLE_DATE_TIME_STRING}</dateTime></response>\n"
        )
    );
}

#[test]
fn testEncodeXmlWithDateTimeObjectField() {
    let encoder = xml_encoder_with_date_time_normalizer();

    let actual = encode(
        &encoder.encoder,
        &Value::Array(php_array![
            "foo" => php_array!["@dateTime" => Value::new_object(example_date())]
        ]),
        &PhpArray::new(),
    );

    assert_eq!(
        actual,
        format!(
            "<?xml version=\"1.0\"?>\n<response><foo dateTime=\"{EXAMPLE_DATE_TIME_STRING}\"/></response>\n"
        )
    );
}

#[test]
fn testNotEncodableValueExceptionMessageForAResource() {
    let resource = php2rs_compatibility_tools::value::stream::tmpfile().unwrap();
    let error = XmlEncoder::default()
        .encode(&Value::Resource(resource), "xml", &PhpArray::new())
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Serializer\\Exception\\NotEncodableValueException"));
    assert_eq!(
        error.get_message(),
        "An unexpected value could not be serialized: \"stream\" resource"
    );
}

const ENVELOPE_OBJECT: &str = "Symfony\\Component\\Serializer\\Tests\\Fixtures\\EnvelopeObject";
const ENVELOPED_MESSAGE: &str = "Symfony\\Component\\Serializer\\Tests\\Fixtures\\EnvelopedMessage";

/// An object of `EnvelopeObject` (`message`) or `EnvelopedMessage`
/// (`text`).
fn plain_object(class: &str, property: &str, value: Value) -> Value {
    class_table::declare_class(ClassInfo::new(class));
    let object = php2rs_compatibility_tools::value::object::GenericObject::new(
        class,
        php_array![property => value],
    );
    Value::new_object(object)
}

/// `EnvelopeNormalizer`.
#[derive(Debug, Default)]
struct EnvelopeNormalizer {
    serializer: LinkSlot,
}

impl SupportedTypesInterface for EnvelopeNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![(ENVELOPE_OBJECT.to_owned(), Some(true))]
    }
}

impl NormalizerInterface for EnvelopeNormalizer {
    fn normalize(&self, data: &Value, _format: Option<&str>, _context: &Context) -> Result<Value> {
        let message = data.as_object().unwrap().property(b"message").unwrap();
        let serializer = self.serializer.get().unwrap();
        let xml_content =
            serializer
                .as_serializer()
                .unwrap()
                .serialize(&message, "xml", &PhpArray::new())?;

        let encoded_content =
            php2rs_compatibility_tools::value::base64::encode(xml_content.as_bytes());

        Ok(Value::Array(php_array!["message" => encoded_content]))
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(data
            .as_object()
            .is_some_and(|o| o.class() == ENVELOPE_OBJECT))
    }
}

impl SerializerAwareInterface for EnvelopeNormalizer {
    fn set_serializer(&self, serializer: Link) {
        self.serializer.set(serializer);
    }
}

impl SerializerComponent for EnvelopeNormalizer {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Tests\\Fixtures\\EnvelopeNormalizer".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }
}

/// `EnvelopedMessageNormalizer`.
#[derive(Debug, Default)]
struct EnvelopedMessageNormalizer;

impl SupportedTypesInterface for EnvelopedMessageNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![(ENVELOPED_MESSAGE.to_owned(), Some(true))]
    }
}

impl NormalizerInterface for EnvelopedMessageNormalizer {
    fn normalize(&self, data: &Value, _format: Option<&str>, _context: &Context) -> Result<Value> {
        let text = data.as_object().unwrap().property(b"text").unwrap();
        Ok(Value::Array(php_array!["text" => text]))
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(data
            .as_object()
            .is_some_and(|o| o.class() == ENVELOPED_MESSAGE))
    }
}

impl SerializerComponent for EnvelopedMessageNormalizer {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Tests\\Fixtures\\EnvelopedMessageNormalizer".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }
}

#[test]
fn testReentrantXmlEncoder() {
    let message = plain_object(ENVELOPED_MESSAGE, "text", Value::from("Symfony is great"));
    let envelope = plain_object(ENVELOPE_OBJECT, "message", message);

    // createXmlEncoderWithEnvelopeNormalizer(): the serializer's encoder is
    // the one under test.
    let envelope_normalizer = Arc::new(EnvelopeNormalizer::default());
    let encoder = Arc::new(XmlEncoder::default());
    let serializer: Component = Serializer::new(
        vec![
            Arc::clone(&envelope_normalizer) as Component,
            Arc::new(EnvelopedMessageNormalizer),
        ],
        vec![Arc::clone(&encoder) as Component],
        PhpArray::new(),
    )
    .unwrap();
    encoder.set_serializer(Link::Weak(Arc::downgrade(&serializer)));
    envelope_normalizer.set_serializer(Link::Weak(Arc::downgrade(&serializer)));

    let expected = "<?xml version=\"1.0\"?>\n<response><message>PD94bWwgdmVyc2lvbj0iMS4wIj8+CjxyZXNwb25zZT48dGV4dD5TeW1mb255IGlzIGdyZWF0PC90ZXh0PjwvcmVzcG9uc2U+Cg==</message></response>\n";

    assert_eq!(encode(&encoder, &envelope, &PhpArray::new()), expected);
}

#[test]
fn testEncodeComment() {
    let encoder = set_up();
    let expected = "<?xml version=\"1.0\"?>\n<response><!-- foo --></response>\n";

    let data = Value::Array(php_array!["#comment" => " foo "]);

    assert_eq!(encode(&encoder.encoder, &data, &PhpArray::new()), expected);
}

#[test]
fn testEncodeWithoutPi() {
    let encoder = XmlEncoder::new(&php_array![
        ROOT_NODE_NAME => "response",
        ENCODER_IGNORED_NODE_TYPES => php_array![XML_PI_NODE],
    ]);

    assert_eq!(
        encode(&encoder, &Value::Array(PhpArray::new()), &PhpArray::new()),
        "<response/>"
    );
}

#[test]
fn testEncodeWithoutComment() {
    let encoder = XmlEncoder::new(&php_array![
        ROOT_NODE_NAME => "response",
        ENCODER_IGNORED_NODE_TYPES => php_array![XML_COMMENT_NODE],
    ]);

    let expected = "<?xml version=\"1.0\"?>\n<response/>\n";

    let data = Value::Array(php_array!["#comment" => " foo "]);

    assert_eq!(encode(&encoder, &data, &PhpArray::new()), expected);
}

#[test]
fn testEncodeNan() {
    let encoder = set_up();
    let expected = "<?xml version=\"1.0\"?>\n<response>NAN</response>\n";

    assert_eq!(
        encode(&encoder.encoder, &Value::Float(f64::NAN), &PhpArray::new()),
        expected
    );
}

#[test]
fn testEncodeInfinite() {
    let encoder = set_up();
    let expected = "<?xml version=\"1.0\"?>\n<response>INF</response>\n";

    assert_eq!(
        encode(
            &encoder.encoder,
            &Value::Float(f64::INFINITY),
            &PhpArray::new()
        ),
        expected
    );
}

#[test]
fn testEncodeIgnoringEmptyAttribute() {
    let encoder = set_up();
    let expected = "<?xml version=\"1.0\"?>\n<response>Test</response>\n";

    let data = Value::Array(php_array![
        "#" => "Test",
        "@attribute" => "",
        "@attribute2" => Value::Null,
    ]);

    assert_eq!(
        encode(
            &encoder.encoder,
            &data,
            &php_array!["ignore_empty_attributes" => true]
        ),
        expected
    );
}

#[test]
fn testEncodeArrayAsItem() {
    let encoder = set_up();
    let expected = "<?xml version=\"1.0\"?>\n<response><person><item key=\"0\"><firstname>Benjamin</firstname><lastname>Alexandre</lastname></item><item key=\"1\"><firstname>Damien</firstname><lastname>Clay</lastname></item></person></response>\n";
    let source = Value::Array(php_array![
        "person" => php_array![
            php_array!["@key" => 0, "firstname" => "Benjamin", "lastname" => "Alexandre"],
            php_array!["@key" => 1, "firstname" => "Damien", "lastname" => "Clay"],
        ]
    ]);

    assert_eq!(
        encode(
            &encoder.encoder,
            &source,
            &php_array![PRESERVE_NUMERIC_KEYS => true]
        ),
        expected
    );
}

#[test]
fn testDecodeArrayAsItem() {
    let encoder = set_up();
    let source = r#"<?xml version="1.0"?>
<response>
    <person>
        <item key="0">
            <firstname>Benjamin</firstname>
            <lastname>Alexandre</lastname>
        </item>
        <item key="1">
            <firstname>Damien</firstname>
            <lastname>Clay</lastname>
        </item>
    </person>
</response>"#;
    let expected = Value::Array(php_array![
        "person" => php_array![
            php_array!["@key" => 0, "firstname" => "Benjamin", "lastname" => "Alexandre"],
            php_array!["@key" => 1, "firstname" => "Damien", "lastname" => "Clay"],
        ]
    ]);

    assert_eq!(
        decode(
            &encoder.encoder,
            source,
            &php_array![PRESERVE_NUMERIC_KEYS => true]
        ),
        expected
    );
}

#[test]
fn testEncodeEmptyArrayWithoutPreservingKeys() {
    let encoder = set_up();
    let source = Value::Array(php_array!["person" => PhpArray::new()]);
    let expected = "<?xml version=\"1.0\"?>\n<response><person/></response>\n";

    assert_eq!(
        encode(&encoder.encoder, &source, &PhpArray::new()),
        expected
    );
}

/// A `DOMDocument` given to `encode()` is saved as it is; the document
/// element alone when processing instructions are ignored.
#[test]
fn a_dom_document_is_saved_as_it_is() {
    let mut document = Document::new();
    let mut root = php2rs_rustfony_serializer::php::dom::Element::create(b"r").unwrap();
    root.append(Node::Comment(b"c".to_vec()));
    document.append(Node::Element(root));
    let value = DomObject::document(document);

    assert_eq!(
        encode(&XmlEncoder::default(), &value, &PhpArray::new()),
        "<?xml version=\"1.0\"?>\n<r><!--c--></r>\n"
    );
    assert_eq!(
        encode(
            &XmlEncoder::default(),
            &value,
            &php_array![ENCODER_IGNORED_NODE_TYPES => php_array![XML_PI_NODE]]
        ),
        "<r><!--c--></r>"
    );
}

/// `<?xml version="1.0"?>`, a line and a line break.
fn document(body: &str) -> String {
    format!("<?xml version=\"1.0\"?>\n{body}\n")
}

#[test]
fn testCarriageReturnsAreKept() {
    let encoder = set_up().encoder;
    let data = Value::Array(php_array![
        "plain" => "Paul\r\nMartha",
        "special" => "Paul &\r\n<Martha>\r",
    ]);

    let xml = encode(&encoder, &data, &PhpArray::new());

    assert_eq!(
        xml.replace("&#xD;", "&#13;"),
        document(
            "<response><plain>Paul&#13;\nMartha</plain><special>Paul &amp;&#13;\n&lt;Martha&gt;&#13;</special></response>"
        )
    );
    assert!(decode(&encoder, &xml, &PhpArray::new()).identical(&data));
}

#[test]
fn testDecodeNamespacesOfRootNode() {
    let source = concat!(
        r#"<app:response xmlns:app="http://www.w3.org/2007/app" xmlns="" xmlns:media="http://example.com/?a=1&amp;b=2" xmlns:xml="http://www.w3.org/XML/1998/namespace" app:foo="bar">"#,
        r#"<media:group xmlns:gd="http://schemas.google.com/g/2005"/>"#,
        "</app:response>",
    );
    let expected = Value::Array(php_array![
        "@app:foo" => "bar",
        "media:group" => "",
        "@xmlns:media" => "http://example.com/?a=1&b=2",
        "@xmlns" => Value::Null,
        "@xmlns:app" => "http://www.w3.org/2007/app",
    ]);
    let actual = decode(&set_up().encoder, source, &PhpArray::new());

    assert!(actual.identical(&expected), "{actual:?} !== {expected:?}");
}

#[test]
fn testDecodeManyNamespacesOfRootNodeInLinearTime() {
    let mut source = "<response".to_owned();
    for i in 0..25000 {
        let _ = write!(source, " xmlns:n{i}=\"urn:n\"");
    }
    source.push_str("><foo/></response>");

    let start = Instant::now();
    simplexml_load_string(source.as_bytes()).unwrap();
    let parsing_time = start.elapsed();

    let start = Instant::now();
    let data = decode(&set_up().encoder, &source, &PhpArray::new());
    let decoding_time = start.elapsed();

    let Value::Array(data) = data else {
        panic!("an array");
    };
    assert_eq!(
        data.get(&Key::from("@xmlns:n24999")),
        Some(&Value::from("urn:n"))
    );
    assert!(
        decoding_time < 10 * parsing_time + Duration::from_millis(100),
        "{decoding_time:?} for a document parsed in {parsing_time:?}"
    );
}

/// `pack('v*', ...unpack('C*', $text))` and its like: each byte as a unit
/// of `SIZE` bytes.
fn wide<const SIZE: usize>(text: &str, unit: fn(u8) -> [u8; SIZE]) -> Vec<u8> {
    text.bytes().flat_map(unit).collect()
}

const fn utf16le(byte: u8) -> [u8; 2] {
    [byte, 0]
}

const fn utf16be(byte: u8) -> [u8; 2] {
    [0, byte]
}

const fn ucs4be(byte: u8) -> [u8; 4] {
    [0, 0, 0, byte]
}

const fn ucs4le(byte: u8) -> [u8; 4] {
    [byte, 0, 0, 0]
}

const DOC_TYPE: &str = "<!DOCTYPE response><response>";
const UTF_16_DOCUMENT: &str =
    "<?xml version=\"1.0\" encoding=\"UTF-16\"?><!DOCTYPE response><response>";

/// `provideDocumentsWithDocType()`.
#[rstest]
#[case::without_declaration(DOC_TYPE)]
#[case::after_prolog_content(format!("\u{feff}<?xml version=\"1.0\"?><!-- comment --><?example value?>{DOC_TYPE}"))]
#[case::utf_16le_with_bom([b"\xFF\xFE".to_vec(), wide(UTF_16_DOCUMENT, utf16le)].concat())]
#[case::utf_16be_with_bom([b"\xFE\xFF".to_vec(), wide(UTF_16_DOCUMENT, utf16be)].concat())]
#[case::utf_16be_with_declaration(wide(UTF_16_DOCUMENT, utf16be))]
#[case::utf_32be(wide(UTF_16_DOCUMENT, ucs4be))]
#[case::malformed_processing_instruction(format!("<?<!-- ?> -->{DOC_TYPE}"))]
#[case::declaration_closed_without_question_mark(format!("<?xml version=\"1.0\">{DOC_TYPE}?><response/></response>"))]
#[case::declaration_closed_without_question_mark_after_encoding(format!("<?xml version=\"1.0\" encoding=\"UTF-8\" >{DOC_TYPE}<!-- ?><response> -->"))]
#[case::ebcdic(b"\x4C\x6F\xA7\x94\x93\x40\xA5\x85\x99\xA2\x89\x96\x95\x7E\x7F\xF1\x4B\xF0\x7F\x6F\x6E\x4C\x5A\xC4\xD6\xC3\xE3\xE8\xD7\xC5\x40\x99\x6E\x4C\x99\x6E")]
#[case::escape_sequence_in_iso_2022_jp(
    "<?xml version=\"1.0\" encoding=\"ISO-2022-JP\"?><!DOC\x1B(BTYPE response><response>"
)]
#[case::long_processing_instruction_target(format!("<?{}\u{e9} {DOC_TYPE}<!-- ?><response> -->", "a".repeat(50000)))]
#[case::long_processing_instruction_target_once_decoded([
    b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><?".to_vec(),
    vec![0xE9; 25001],
    format!(" {DOC_TYPE}<!-- ?><response> -->").into_bytes(),
].concat())]
#[case::too_long_prolog(format!("<!-- {} --><response><![CDATA[{DOC_TYPE}]]></response>", "a".repeat(50000)))]
#[case::ucs_4_with_a_byte_order_mark_in_the_keyword([
    wide("<!", ucs4be),
    b"\0\0\xFE\xFF".to_vec(),
    wide(&DOC_TYPE[2..], ucs4be),
].concat())]
#[case::ucs_4_with_a_reversed_byte_order_mark_in_the_keyword([
    wide("<!", ucs4be),
    b"\xFF\xFE\0\0".to_vec(),
    wide(&DOC_TYPE[2..], ucs4le),
].concat())]
#[case::utf_7(
    "<?xml version=\"1.0\" encoding=\"UTF-7\"?>+ADwAIQ-DOCTYPE response+AD4APA-response+AD4-"
)]
#[case::utf_7_without_white_space_before_the_encoding(
    "<?xml version=\"1.0\"encoding=\"UTF-7\"?>+ADwAIQ-DOCTYPE response+AD4APA-response+AD4-"
)]
#[case::utf_7_after_many_blanks(format!(
    "<?xml version=\"1.0\"{}encoding=\"UTF-7\"?>+ADwAIQ-DOCTYPE response+AD4APA-response+AD4-",
    " ".repeat(1_000_000)
))]
fn testDocTypeIsRefusedBeforeParsing(#[case] xml: impl AsRef<[u8]>) {
    let error = set_up()
        .encoder
        .decode(xml.as_ref(), "xml", &PhpArray::new())
        .unwrap_err();

    assert!(matches!(error.class, Class::NotEncodableValue), "{error:?}");
    assert_eq!(error.message, "Document types are not allowed.");
}

const DOC_TYPE_TEXT: &str = "<!-- <!DOCTYPE response> --><?example value?><response><![CDATA[<!DOCTYPE response>]]></response>";

/// `provideDocumentsWithDocTypeText()`.
#[rstest]
#[case::utf_8(DOC_TYPE_TEXT)]
#[case::iso_8859_1([
    b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><?ex\xE9mple value?>",
    DOC_TYPE_TEXT.as_bytes(),
].concat())]
#[case::windows_1252([
    b"<?xml version=\"1.0\" encoding=\"Windows-1252\"?><?ex\xE9mple \x80?>",
    DOC_TYPE_TEXT.as_bytes(),
].concat())]
#[case::long_prolog(format!("<!-- {} -->{DOC_TYPE_TEXT}", "a".repeat(40000)))]
#[case::long_prolog_in_iso_8859_1([
    b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><!-- ",
    &*vec![0xE9; 15000],
    b" -->",
    DOC_TYPE_TEXT.as_bytes(),
].concat())]
#[case::unicode_processing_instruction(format!("<?ex\u{e9}mple value?>{DOC_TYPE_TEXT}"))]
fn testDocTypeTextIsAllowed(#[case] xml: impl AsRef<[u8]>) {
    let decoded = set_up()
        .encoder
        .decode(xml.as_ref(), "xml", &PhpArray::new())
        .unwrap();

    assert_eq!(decoded, Value::from("<!DOCTYPE response>"));
}

#[test]
fn testDecodeUtf16WithBytesOfByteOrderMarks() {
    let text = "\u{FEFF}\u{FE44}\u{FF}\u{FF21}";
    let document = [
        b"\xFF\xFE".to_vec(),
        wide(
            "<?xml version=\"1.0\" encoding=\"UTF-16\"?><response>",
            utf16le,
        ),
        text.encode_utf16().flat_map(u16::to_le_bytes).collect(),
        wide("</response>", utf16le),
    ]
    .concat();

    assert_eq!(
        set_up()
            .encoder
            .decode(&document, "xml", &PhpArray::new())
            .unwrap(),
        Value::from(text)
    );
}

#[test]
fn testDecodeOtherDeclaredEncoding() {
    assert_eq!(
        decode(
            &set_up().encoder,
            "<?xml version=\"1.0\" encoding=\"UTF-7\"?><response>caf+AOk-</response>",
            &PhpArray::new()
        ),
        Value::from("caf\u{e9}")
    );
}

#[test]
fn testEncodeCommentWithHyphens() {
    assert_eq!(
        encode(
            &set_up().encoder,
            &Value::Array(php_array!["#comment" => " - foo-bar > "]),
            &PhpArray::new()
        ),
        document("<response><!-- - foo-bar > --></response>")
    );
}

/// `provideCommentsThatAreNotWellFormed()`.
#[rstest]
#[case::end_of_comment(" --></metadata><role>admin</role><metadata><!--")]
#[case::double_hyphen("foo--bar")]
#[case::trailing_hyphen("foo-")]
fn testEncodeCommentThatIsNotWellFormed(#[case] comment: &str) {
    let error = set_up()
        .encoder
        .encode(
            &Value::Array(php_array![
                "metadata" => php_array!["#comment" => comment],
                "role" => "user",
            ]),
            "xml",
            &PhpArray::new(),
        )
        .unwrap_err();

    assert!(matches!(error.class, Class::NotEncodableValue), "{error:?}");
    assert_eq!(
        error.message,
        "An XML comment cannot contain \"--\" nor end with \"-\"."
    );
}

#[test]
fn testEncodeArrayWithInvalidElementNameAsItem() {
    let source = Value::Array(php_array![
        "A B" => php_array!["foo" => "bar"],
        "1st" => php_array!["baz", "qux"],
    ]);

    assert_eq!(
        encode(&set_up().encoder, &source, &PhpArray::new()),
        document(
            r#"<response><item key="A B"><foo>bar</foo></item><item key="1st"><item key="0">baz</item><item key="1">qux</item></item></response>"#
        )
    );
}

#[test]
fn testEncodeArrayWithValidXmlNameAsElement() {
    // isElementNameValid() rejects these names, but XML allows combining marks and U+00B7 after the first character
    let source = Value::Array(php_array![
        "\u{928}\u{93e}\u{92e}" => php_array!["foo" => "bar"],
        "a\u{b7}b" => php_array!["baz", "qux"],
    ]);

    assert_eq!(
        encode(&set_up().encoder, &source, &PhpArray::new()),
        document(
            "<response><\u{928}\u{93e}\u{92e}><foo>bar</foo></\u{928}\u{93e}\u{92e}><a\u{b7}b>baz</a\u{b7}b><a\u{b7}b>qux</a\u{b7}b></response>"
        )
    );
}

#[test]
fn testEncodeNameRejectedByDomAsItem() {
    // \pL matches these letters, but XML names don't allow them
    let source = Value::Array(php_array![
        "\u{b5}" => "foo",
        "\u{aa}" => php_array!["bar" => "baz"],
        "a\n" => "qux",
        "@\u{ba}" => "quux",
    ]);

    assert_eq!(
        encode(&set_up().encoder, &source, &PhpArray::new()),
        document(
            "<response><item key=\"&#xB5;\">foo</item><item key=\"&#xAA;\"><bar>baz</bar></item><item key=\"a&#10;\">qux</item><item key=\"@&#xBA;\">quux</item></response>"
        )
    );
}

#[test]
fn testEncodeNameThatIsNotQualifiedAsItem() {
    let encoder = set_up().encoder;
    let source = php_array![
        ":a" => php_array!["foo" => "bar"],
        "b:" => "baz",
        "c:d:e" => "qux",
        "f:1" => "quux",
        "@g:" => "corge",
    ];

    let xml = encode(&encoder, &Value::Array(source.clone()), &PhpArray::new());

    assert_eq!(
        xml,
        document(
            r#"<response><item key=":a"><foo>bar</foo></item><item key="b:">baz</item><item key="c:d:e">qux</item><item key="f:1">quux</item><item key="@g:">corge</item></response>"#
        )
    );
    let mut expected = php_array![":a" => php_array!["@key" => ":a", "foo" => "bar"]];
    expected.union(&source);
    assert!(decode(&encoder, &xml, &PhpArray::new()).identical(&Value::Array(expected)));
}

#[test]
fn testEncodePrefixedNameAsElement() {
    let encoder = set_up().encoder;
    let source = Value::Array(php_array![
        "@xmlns:a" => "urn:a",
        "a:b" => "foo",
        "a:\u{928}\u{93e}\u{92e}" => php_array!["bar" => "baz"],
        "a:\u{30fd}" => "qux",
        "xml:lang" => "en",
    ]);

    let xml = encode(&encoder, &source, &PhpArray::new());

    assert_eq!(
        xml,
        document(
            "<response xmlns:a=\"urn:a\"><a:b>foo</a:b><a:\u{928}\u{93e}\u{92e}><bar>baz</bar></a:\u{928}\u{93e}\u{92e}><a:\u{30fd}>qux</a:\u{30fd}><xml:lang>en</xml:lang></response>"
        )
    );
    assert_equals(&decode(&encoder, &xml, &PhpArray::new()), &source);
}

#[rstest]
#[case::text(php_array!["reference" => "order\0suffix"])]
#[case::cdata(php_array!["reference" => "order&item\0suffix"])]
#[case::attribute(php_array!["@reference" => "order\0suffix"])]
fn testEncodeRejectsTruncatedXmlValues(#[case] data: PhpArray) {
    let error = set_up()
        .encoder
        .encode(&data.into(), "xml", &PhpArray::new())
        .unwrap_err();

    assert!(
        error.is_a("Symfony\\Component\\Serializer\\Exception\\NotEncodableValueException"),
        "{error:?}"
    );
}

#[test]
fn testCdataSectionEndsAreKept() {
    let encoder = set_up().encoder;
    let none = PhpArray::new();
    let data = php_array![
        "body" => "if (a[b[0]]>1) {}",
        "title" => php_array!["@lang" => "en", "#" => "<a>]]>]]>"],
        "mixed" => php_array!["#" => "]]>", "b" => "two"],
    ];

    let xml = encode(&encoder, &data.into(), &none);

    assert_eq!(
        "<?xml version=\"1.0\"?>\n<response><body><![CDATA[if (a[b[0]]]]><![CDATA[>1) {}]]></body><title lang=\"en\"><![CDATA[<a>]]]]><![CDATA[>]]]]><![CDATA[>]]></title><mixed><![CDATA[]]]]><![CDATA[>]]><b>two</b></mixed></response>\n",
        xml
    );
    assert_same(
        &decode(&encoder, &xml, &none),
        &php_array![
            "body" => "if (a[b[0]]>1) {}",
            "title" => php_array!["@lang" => "en", "#" => "<a>]]>]]>"],
            "mixed" => php_array!["#cdata-section" => "]]>", "b" => "two"],
        ],
    );
    assert_eq!(
        Value::from("]]>"),
        decode(
            &encoder,
            &encode(&encoder, &Value::from("]]>"), &none),
            &none
        )
    );
}

#[test]
fn testDecodeAdjacentCdataSections() {
    let xml = "<root><a><![CDATA[one]]> <![CDATA[two]]></a><b><![CDATA[one]]><c/><![CDATA[two]]><![CDATA[three]]></b></root>";

    assert_same(
        &decode(&set_up().encoder, xml, &PhpArray::new()),
        &php_array![
            "a" => "onetwo",
            "b" => php_array![
                "#cdata-section" => php_array!["one", "twothree"],
                "c" => "",
            ],
        ],
    );
}

/// `new \stdClass()`.
fn std_class() -> Value {
    php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new())
}

#[rstest]
#[case::root(std_class(), "buildXml")]
#[case::element(php_array!["foo" => std_class()].into(), "selectNodeType")]
#[case::attribute(
    php_array!["foo" => php_array!["@bar" => std_class(), "#" => "Test"]].into(),
    "buildXml"
)]
fn testEncodeObjectWithoutSerializer(#[case] data: Value, #[case] method: &str) {
    let error = XmlEncoder::default()
        .encode(&data, "xml", &PhpArray::new())
        .unwrap_err();

    assert!(error.is_a("Symfony\\Component\\Serializer\\Exception\\BadMethodCallException"));
    assert_eq!(
        format!(
            "The serializer needs to be set to allow \"Symfony\\Component\\Serializer\\Encoder\\XmlEncoder::{method}()\" to be used with object data."
        ),
        error.get_message()
    );
}

#[test]
fn testEncodeSeveralDecodedComments() {
    let none = PhpArray::new();
    let encoder = XmlEncoder::new(&php_array![DECODER_IGNORED_NODE_TYPES => PhpArray::new()]);
    let xml = "<?xml version=\"1.0\"?>\n<response><!-- foo --><!-- bar --><name>Benjamin</name></response>\n";

    let data = decode(&encoder, xml, &none);

    assert_same(
        &data,
        &php_array!["#comment" => php_array![" foo ", " bar "], "name" => "Benjamin"],
    );
    assert_eq!(xml, encode(&encoder, &data, &none));
}

#[test]
fn testEncodeNullAttributeAsEmptyString() {
    let expected =
        "<?xml version=\"1.0\"?>\n<response><foo bar=\"\" baz=\"1\">Test</foo></response>\n";

    let data: Value =
        php_array!["foo" => php_array!["@bar" => Value::Null, "@baz" => 1, "#" => "Test"]].into();

    let none = PhpArray::new();
    assert_eq!(expected, encode(&set_up().encoder, &data, &none));
    assert_eq!(expected, encode(&XmlEncoder::default(), &data, &none));
}

#[test]
fn testEncodeDecodedEmptyDefaultNamespace() {
    let encoder = set_up().encoder;
    let none = PhpArray::new();
    let data = decode(
        &encoder,
        "<response xmlns=\"\"><foo>1</foo></response>",
        &none,
    );

    assert_same(&data, &php_array!["foo" => "1", "@xmlns" => Value::Null]);
    assert_eq!(
        "<?xml version=\"1.0\"?>\n<response xmlns=\"\"><foo>1</foo></response>\n",
        encode(&encoder, &data, &none)
    );
}

#[test]
fn testNumericStringKeysSurviveXmlRoundTrip() {
    let encoder = set_up().encoder;
    let none = PhpArray::new();
    let data = php_array!["1.1" => "first", "1.2" => "second", "1e2" => "third", 100 => "fourth"];

    let xml = encode(&encoder, &data.clone().into(), &none);

    assert_same(&decode(&encoder, &xml, &none), &data);
}
