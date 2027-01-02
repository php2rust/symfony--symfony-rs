//! CsvEncoderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Encoder/CsvEncoderTest.php

use std::time::{Duration, Instant};

use php2rs_compatibility_tools::value::object::{ArrayIterator, ArrayObject};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_serializer::encoder::csv_encoder::{
    AS_COLLECTION_KEY, CsvEncoder, DELIMITER_KEY, ENCLOSURE_KEY, END_OF_LINE, ESCAPE_FORMULAS_KEY,
    HEADERS_KEY, KEY_SEPARATOR_KEY, NO_HEADERS_KEY, OUTPUT_UTF8_BOM_KEY,
};
use php2rs_rustfony_serializer::encoder::{DecoderInterface, EncoderInterface};
use php2rs_rustfony_serializer::exception::Class;
use rstest::rstest;

use crate::fixtures::generator;

#[expect(
    clippy::needless_pass_by_value,
    reason = "the tests build the data in the call"
)]
fn encode(encoder: &CsvEncoder, data: Value, context: &PhpArray) -> String {
    String::from_utf8(
        encoder
            .encode(&data, "csv", context)
            .unwrap()
            .as_bytes()
            .to_vec(),
    )
    .unwrap()
}

fn enc(data: Value) -> String {
    encode(&CsvEncoder::default(), data, &PhpArray::new())
}

fn decode(encoder: &CsvEncoder, csv: &str, context: &PhpArray) -> Value {
    encoder.decode(csv.as_bytes(), "csv", context).unwrap()
}

fn dec(csv: &str) -> Value {
    decode(&CsvEncoder::default(), csv, &PhpArray::new())
}

fn single() -> PhpArray {
    php_array![AS_COLLECTION_KEY => false]
}

fn a(array: PhpArray) -> Value {
    Value::Array(array)
}

/// `assertSame()` on decoded data.
fn assert_same(actual: &Value, expected: &Value) {
    assert!(actual.identical(expected), "{actual:?} !== {expected:?}");
}

fn custom_settings() -> PhpArray {
    php_array![DELIMITER_KEY => ";", ENCLOSURE_KEY => "'", KEY_SEPARATOR_KEY => "-"]
}

#[test]
fn testTrueFalseValues() {
    let data = php_array![
        "string" => "foo",
        "int" => 2,
        "false" => false,
        "true" => true,
        "int_one" => 1,
        "string_one" => "1",
    ];

    // Check that true and false are appropriately handled
    let csv = enc(a(data));
    assert_eq!(
        csv,
        "string,int,false,true,int_one,string_one\nfoo,2,0,1,1,1\n"
    );

    assert_same(
        &decode(&CsvEncoder::default(), &csv, &single()),
        &a(php_array![
            "string" => "foo",
            "int" => "2",
            "false" => "0",
            "true" => "1",
            "int_one" => "1",
            "string_one" => "1",
        ]),
    );
}

#[test]
fn testDoubleQuotesAndSlashes() {
    let data = php_array!["", "\"", "foo\"", "\\\"", "\\", "foo\\"];
    let csv = enc(a(data.clone()));
    assert_eq!(
        csv,
        "0,1,2,3,4,5\n,\"\"\"\",\"foo\"\"\",\"\\\"\"\",\\,foo\\\n"
    );

    assert_same(&decode(&CsvEncoder::default(), &csv, &single()), &a(data));
}

#[test]
fn testSingleSlash() {
    let data = php_array!["\\"];
    let csv = enc(a(data.clone()));
    assert_eq!(csv, "0\n\\\n");
    assert_same(
        &decode(&CsvEncoder::default(), &csv, &single()),
        &a(data.clone()),
    );
    assert_same(
        &decode(&CsvEncoder::default(), csv.trim(), &single()),
        &a(data),
    );
}

#[test]
fn testSupportEncoding() {
    let encoder = CsvEncoder::default();
    assert!(encoder.supports_encoding("csv", &PhpArray::new()));
    assert!(!encoder.supports_encoding("foo", &PhpArray::new()));
}

#[test]
fn testEncode() {
    assert_eq!(
        enc(a(php_array!["foo" => "hello", "bar" => "hey ho"])),
        "foo,bar\nhello,\"hey ho\"\n"
    );
}

#[test]
fn testEncodeCollection() {
    let value = php_array![
        php_array!["foo" => "hello", "bar" => "hey ho"],
        php_array!["foo" => "hi", "bar" => "let's go"],
    ];
    assert_eq!(
        enc(a(value)),
        "foo,bar\nhello,\"hey ho\"\nhi,\"let's go\"\n"
    );
}

#[test]
fn testEncodePlainIndexedArray() {
    assert_eq!(enc(a(php_array!["a", "b", "c"])), "0,1,2\na,b,c\n");
}

#[test]
fn testEncodeNonArray() {
    assert_eq!(enc(Value::from("foo")), "0\nfoo\n");
}

#[test]
fn testEncodeNestedArrays() {
    let value = php_array![
        "foo" => "hello",
        "bar" => php_array![
            php_array!["id" => "yo", 1 => "wesh"],
            php_array!["baz" => "Halo", "foo" => "olá"],
        ],
    ];
    assert_eq!(
        enc(a(value)),
        "foo,bar.0.id,bar.0.1,bar.1.baz,bar.1.foo\nhello,yo,wesh,Halo,olá\n"
    );
}

#[test]
fn testEncodeCustomSettings() {
    let encoder = CsvEncoder::new(&custom_settings());
    let value = php_array!["a" => "he'llo", "c" => php_array!["d" => "foo"]];
    assert_eq!(
        encode(&encoder, a(value), &PhpArray::new()),
        "a;c-d\n'he''llo';foo\n"
    );
}

#[test]
fn testEncodeCustomSettingsPassedInContext() {
    let value = php_array!["a" => "he'llo", "c" => php_array!["d" => "foo"]];
    assert_eq!(
        encode(&CsvEncoder::default(), a(value), &custom_settings()),
        "a;c-d\n'he''llo';foo\n"
    );
}

#[test]
fn testEncodeCustomSettingsPassedInConstructor() {
    let encoder = CsvEncoder::new(&custom_settings());
    let value = php_array!["a" => "he'llo", "c" => php_array!["d" => "foo"]];
    assert_eq!(
        encode(&encoder, a(value), &PhpArray::new()),
        "a;c-d\n'he''llo';foo\n"
    );
}

#[test]
fn testEncodeEmptyArray() {
    assert_eq!(enc(a(PhpArray::new())), "\n\n");
    assert_eq!(enc(a(php_array![PhpArray::new()])), "\n\n");
    assert_eq!(enc(a(php_array![php_array!["" => Value::Null]])), "\n\n");
}

#[test]
fn testDecodeEmptyData() {
    assert_same(&dec("\n\n"), &a(php_array![php_array![0 => Value::Null]]));
}

#[test]
fn testMultipleEmptyHeaderNamesWithSeparator() {
    assert_same(
        &dec(",.\n,"),
        &a(php_array![php_array!["", php_array![1 => ""]]]),
    );
}

#[test]
fn testEncodeVariableStructure() {
    let value = php_array![
        php_array!["a" => php_array!["foo", "bar"]],
        php_array!["a" => PhpArray::new(), "b" => "baz"],
        php_array!["a" => php_array!["bar", "foo"], "c" => "pong"],
    ];
    assert_eq!(
        enc(a(value)),
        "a.0,a.1,c,b\nfoo,bar,,\n,,,baz\nbar,foo,pong,\n"
    );
}

#[test]
fn testEncodeCustomHeaders() {
    let context = php_array![HEADERS_KEY => php_array!["b", "c"]];
    let value = php_array![php_array!["a" => "foo", "b" => "bar"]];
    assert_eq!(
        encode(&CsvEncoder::default(), a(value), &context),
        "b,c,a\nbar,,foo\n"
    );
}

/// The formula cases of testEncodeFormulas and its siblings: the input
/// and the escaped and plain outputs.
const FORMULAS: [(&str, &str, &str); 8] = [
    ("=2+3", "0\n'=2+3\n", "0\n=2+3\n"),
    ("-2+3", "0\n'-2+3\n", "0\n-2+3\n"),
    ("+2+3", "0\n'+2+3\n", "0\n+2+3\n"),
    ("@MyDataColumn", "0\n'@MyDataColumn\n", "0\n@MyDataColumn\n"),
    ("\ttab", "0\n\"'\ttab\"\n", "0\n\"\ttab\"\n"),
    ("\nline feed", "0\n\"'\nline feed\"\n", ""),
    (
        "=1+2\";=1+2",
        "0\n\"'=1+2\"\";=1+2\"\n",
        "0\n\"=1+2\"\";=1+2\"\n",
    ),
    (
        "=1+2'\" ;,=1+2",
        "0\n\"'=1+2'\"\" ;,=1+2\"\n",
        "0\n\"=1+2'\"\" ;,=1+2\"\n",
    ),
];

/// `$this->encoder->encode($data, 'csv', $context)`.
fn encode_with(data: PhpArray, context: &PhpArray) -> String {
    encode(&CsvEncoder::default(), a(data), context)
}

/// Two rows with `firstName` and `lastName`.
fn names() -> PhpArray {
    php_array![
        php_array!["firstName" => "Alice", "lastName" => "A"],
        php_array!["firstName" => "Bob", "lastName" => "B"],
    ]
}

#[test]
fn testEncodeWithAssociativeHeaders() {
    let data = php_array![
        php_array!["firstName" => "Alice", "lastName" => "A", "age" => 30],
        php_array!["firstName" => "Bob", "lastName" => "B", "age" => 25],
    ];
    let headers = php_array!["Prénom" => "firstName", "Nom" => "lastName"];

    assert_eq!(
        encode_with(data, &php_array![HEADERS_KEY => headers]),
        "Prénom,Nom\nAlice,A\nBob,B\n"
    );
}

#[test]
fn testEncodeWithAssociativeHeadersAndNestedPaths() {
    let data = php_array![
        php_array!["user" => php_array!["first" => "Alice", "last" => "A"]],
        php_array!["user" => php_array!["first" => "Bob", "last" => "B"]],
    ];
    let headers = php_array!["firstName" => "user.first", "lastName" => "user.last"];

    assert_eq!(
        encode_with(data, &php_array![HEADERS_KEY => headers]),
        "firstName,lastName\nAlice,A\nBob,B\n"
    );
}

#[test]
fn testEncodeWithAssociativeHeadersFillsMissingPathsWithEmptyString() {
    let headers = php_array!["Prénom" => "firstName", "Missing" => "unknown"];

    assert_eq!(
        encode_with(names(), &php_array![HEADERS_KEY => headers]),
        "Prénom,Missing\nAlice,\nBob,\n"
    );
}

#[test]
fn testEncodeWithAssociativeHeadersHonorsKeySeparator() {
    let data = php_array![
        php_array!["user" => php_array!["first" => "Alice"]],
        php_array!["user" => php_array!["first" => "Bob"]],
    ];
    let headers = php_array!["firstName" => "user-first"];

    assert_eq!(
        encode_with(
            data,
            &php_array![KEY_SEPARATOR_KEY => "-", HEADERS_KEY => headers]
        ),
        "firstName\nAlice\nBob\n"
    );
}

#[test]
fn testEncodeWithAssociativeHeadersAndNoHeaders() {
    let headers = php_array!["Prénom" => "firstName", "Nom" => "lastName"];

    assert_eq!(
        encode_with(
            names(),
            &php_array![NO_HEADERS_KEY => true, HEADERS_KEY => headers]
        ),
        "Alice,A\nBob,B\n"
    );
}

#[test]
fn testEncodeFormulas() {
    let encoder = CsvEncoder::new(&php_array![ESCAPE_FORMULAS_KEY => true]);
    for (input, escaped, _) in FORMULAS {
        assert_eq!(
            encode(&encoder, a(php_array![input]), &PhpArray::new()),
            escaped
        );
    }
}

#[test]
fn testEncodeFormulasInHeaders() {
    let encoder = CsvEncoder::new(&php_array![ESCAPE_FORMULAS_KEY => true]);

    assert_eq!(
        encode(
            &encoder,
            a(php_array![php_array![
                "=1+2" => 1,
                "a" => php_array!["=3" => 2],
                "-b" => 3,
            ]]),
            &PhpArray::new()
        ),
        "'=1+2,a.=3,'-b\n1,2,3\n"
    );

    assert_eq!(
        encode(
            &encoder,
            a(php_array![PhpArray::new()]),
            &php_array![HEADERS_KEY => php_array!["@c", "d"]]
        ),
        "'@c,d\n,\n"
    );
}

#[test]
fn testDoNotEncodeFormulas() {
    for (input, _, plain) in FORMULAS {
        // The line feed case is not in this test.
        if plain.is_empty() {
            continue;
        }
        assert_eq!(enc(a(php_array![input])), plain);
    }
}

#[test]
fn testEncodeFormulasWithSettingsPassedInContext() {
    let context = php_array![ESCAPE_FORMULAS_KEY => true];
    for (input, escaped, _) in FORMULAS {
        assert_eq!(
            encode(&CsvEncoder::default(), a(php_array![input]), &context),
            escaped
        );
    }
}

#[test]
fn testEncodeWithoutHeader() {
    let context = php_array![NO_HEADERS_KEY => true];
    let data = || a(php_array![php_array!["a", "b"], php_array!["c", "d"]]);
    assert_eq!(
        encode(&CsvEncoder::default(), data(), &context),
        "a,b\nc,d\n"
    );
    let encoder = CsvEncoder::new(&php_array![NO_HEADERS_KEY => true]);
    assert_eq!(encode(&encoder, data(), &context), "a,b\nc,d\n");
}

#[test]
fn testEncodeArrayObject() {
    let value = Value::new_object(ArrayObject::new(
        php_array!["foo" => "hello", "bar" => "hey ho"],
    ));
    assert_eq!(enc(value), "foo,bar\nhello,\"hey ho\"\n");

    assert_eq!(
        enc(Value::new_object(ArrayObject::new(PhpArray::new()))),
        "\n"
    );
}

#[test]
fn testEncodeNestedArrayObject() {
    let value = Value::new_object(ArrayObject::new(php_array![
        "foo" => Value::new_object(ArrayObject::new(php_array!["nested" => "value"])),
        "bar" => Value::new_object(ArrayObject::new(php_array!["another" => "word"])),
    ]));
    assert_eq!(enc(value), "foo.nested,bar.another\nvalue,word\n");
}

#[test]
fn testEncodeEmptyArrayObject() {
    assert_eq!(
        enc(Value::new_object(ArrayObject::new(PhpArray::new()))),
        "\n"
    );

    let value = php_array!["foo" => Value::new_object(ArrayObject::new(PhpArray::new()))];
    assert_eq!(enc(a(value)), "\n\n");
}

#[test]
fn testSupportsDecoding() {
    let encoder = CsvEncoder::default();
    assert!(encoder.supports_decoding("csv", &PhpArray::new()));
    assert!(!encoder.supports_decoding("foo", &PhpArray::new()));
}

#[test]
fn testDecodeAsSingle() {
    assert_eq!(
        decode(&CsvEncoder::default(), "foo,bar\na,b", &single()),
        a(php_array!["foo" => "a", "bar" => "b"])
    );
}

#[test]
fn testDecodeCollection() {
    assert_eq!(
        dec("foo,bar\na,b\nc,d\nf\n"),
        a(php_array![
            php_array!["foo" => "a", "bar" => "b"],
            php_array!["foo" => "c", "bar" => "d"],
            php_array!["foo" => "f"],
        ])
    );
}

#[test]
fn testDecode() {
    assert_eq!(dec("foo\na\n"), a(php_array![php_array!["foo" => "a"]]));
}

#[test]
fn testDecodeSkipsEmptyLines() {
    let expected = a(php_array![
        php_array!["a" => "1", "b" => "2"],
        php_array!["a" => "3", "b" => "4"],
    ]);

    assert_same(&dec("a,b\n1,2\n\n3,4\n"), &expected);
    assert_same(&dec("a,b\n1,2\n\n\n3,4\n"), &expected);
    assert_same(
        &dec("a,b\n1,2\n\n"),
        &a(php_array![php_array!["a" => "1", "b" => "2"]]),
    );
}

#[test]
fn testDecodeSkipsEmptyLineBeforeHeader() {
    assert_same(
        &dec("\na,b\n1,2\n"),
        &a(php_array![php_array!["a" => "1", "b" => "2"]]),
    );
}

#[test]
fn testDecodeWithoutHeaderSkipsEmptyLines() {
    let context = php_array![NO_HEADERS_KEY => true];
    let expected = a(php_array![php_array!["1", "2"], php_array!["3", "4"]]);
    assert_same(
        &decode(&CsvEncoder::default(), "1,2\n\n3,4\n", &context),
        &expected,
    );
    assert_same(
        &decode(&CsvEncoder::default(), "\n1,2\n\n3,4\n", &context),
        &expected,
    );
}

#[test]
fn testDecodeKeepsEmptyLinesOfSingleColumnDocument() {
    assert_same(
        &dec("name\nalice\n\nbob\n\n"),
        &a(php_array![
            php_array!["name" => "alice"],
            php_array!["name" => Value::Null],
            php_array!["name" => "bob"],
            php_array!["name" => Value::Null],
        ]),
    );
    assert_same(
        &dec("name\n\n"),
        &a(php_array![php_array!["name" => Value::Null]]),
    );
    assert_same(
        &decode(
            &CsvEncoder::default(),
            "\nx\n\n",
            &php_array![NO_HEADERS_KEY => true],
        ),
        &a(php_array![
            php_array![Value::Null],
            php_array!["x"],
            php_array![Value::Null]
        ]),
    );
}

#[test]
fn testEncodeDecodeSingleColumnWithEmptyValues() {
    let data = a(php_array![
        php_array!["name" => Value::Null],
        php_array!["name" => "alice"],
        php_array!["name" => Value::Null],
    ]);
    assert_same(&dec(&enc(data.clone())), &data);
}

#[test]
fn testDecodeToManyRelation() {
    let expected = a(php_array![
        php_array!["foo" => "bar", "relations" => php_array![php_array!["a" => "b"], php_array!["a" => "b"]]],
        php_array!["foo" => "bat", "relations" => php_array![php_array!["a" => "b"], php_array!["a" => ""]]],
        php_array!["foo" => "bat", "relations" => php_array![php_array!["a" => "b"]]],
        php_array!["foo" => "baz", "relations" => php_array![php_array!["a" => "c"], php_array!["a" => "c"]]],
    ]);
    assert_eq!(
        dec("foo,relations.0.a,relations.1.a\nbar,b,b\nbat,b,\nbat,b\nbaz,c,c"),
        expected
    );
}

#[test]
fn testDecodeNestedArrays() {
    let expected = a(php_array![
        php_array!["foo" => "a", "bar" => php_array!["baz" => php_array!["bat" => "b"]]],
        php_array!["foo" => "c", "bar" => php_array!["baz" => php_array!["bat" => "d"]]],
    ]);
    assert_eq!(dec("foo,bar.baz.bat\na,b\nc,d"), expected);
}

#[test]
fn testDecodeHeadersNestedUpToTheMaximumDepth() {
    let mut item = Value::from("a");
    for _ in 0..512 {
        item = a(php_array!["k" => item]);
    }

    let csv = format!("{}k\na\n", "k.".repeat(511));
    assert_same(&dec(&csv), &a(php_array![item]));
}

fn decode_error(csv: &str) -> php2rs_rustfony_serializer::Error {
    CsvEncoder::default()
        .decode(csv.as_bytes(), "csv", &PhpArray::new())
        .unwrap_err()
}

#[test]
fn testDecodeRejectsHeadersNestedDeeperThanTheMaximumDepth() {
    let error = decode_error(&format!("foo,{}k\na,b\n", "k.".repeat(512)));
    assert_eq!(error.class, Class::NotEncodableValue);
    assert_eq!(
        error.message,
        "CSV headers cannot be nested more than 512 levels deep."
    );
}

#[test]
fn testDecodeNestedHeadersOnManyRows() {
    let csv = format!("a.b.c,a.b.d,e.f.g,h\n{}", ",,,\n".repeat(10000));
    let rows = dec(&csv);
    let rows = rows.as_array().unwrap();

    assert_eq!(rows.len(), 10000);
    assert_same(
        rows.get(&9999.into()).unwrap(),
        &a(php_array![
            "a" => php_array!["b" => php_array!["c" => "", "d" => ""]],
            "e" => php_array!["f" => php_array!["g" => ""]],
            "h" => "",
        ]),
    );
}

#[test]
fn testDecodeRejectsRowsCreatingTooManyArraysForTheSizeOfTheData() {
    let csv = format!(
        "{}k\n{}",
        "k.".repeat(511),
        format!("{}\n", "a".repeat(39)).repeat(100)
    );
    let error = decode_error(&csv);
    assert_eq!(error.class, Class::NotEncodableValue);
    assert_eq!(
        error.message,
        "CSV headers are nested too deeply for the size of the data."
    );
}

#[test]
fn testDecodeRejectsRowsWalkingTooManyLevelsForTheSizeOfTheData() {
    let headers: Vec<String> = (0..64).map(|i| format!("{}{i}", "k.".repeat(63))).collect();
    let csv = format!(
        "{}\n{}",
        headers.join(","),
        format!("{}\n", ",".repeat(63)).repeat(100)
    );
    let error = decode_error(&csv);
    assert_eq!(error.class, Class::NotEncodableValue);
    assert_eq!(
        error.message,
        "CSV headers are nested too deeply for the size of the data."
    );
}

fn custom_expected() -> Value {
    a(php_array![php_array![
        "a" => "hell'o",
        "bar" => php_array!["baz" => "b"],
    ]])
}

const CUSTOM_CSV: &str = "a;bar-baz\n'hell''o';b;c";

#[test]
fn testDecodeCustomSettings() {
    let encoder = CsvEncoder::new(&custom_settings());
    assert_eq!(
        decode(&encoder, CUSTOM_CSV, &PhpArray::new()),
        custom_expected()
    );
}

#[test]
fn testDecodeCustomSettingsPassedInContext() {
    assert_eq!(
        decode(&CsvEncoder::default(), CUSTOM_CSV, &custom_settings()),
        custom_expected()
    );
}

#[test]
fn testDecodeCustomSettingsPassedInConstructor() {
    let mut settings = custom_settings();
    // Can be removed in 5.0
    settings.insert(AS_COLLECTION_KEY, Value::Bool(true));
    let encoder = CsvEncoder::new(&settings);
    assert_eq!(
        decode(&encoder, CUSTOM_CSV, &PhpArray::new()),
        custom_expected()
    );
}

#[test]
fn testDecodeMalformedCollection() {
    assert_eq!(
        dec("foo,bar\na,b,e\nc,d,g,h\nf\n"),
        a(php_array![
            php_array!["foo" => "a", "bar" => "b"],
            php_array!["foo" => "c", "bar" => "d"],
            php_array!["foo" => "f"],
        ])
    );
}

#[test]
fn testDecodeEmptyArray() {
    assert_eq!(dec(""), a(PhpArray::new()));
}

#[test]
fn testDecodeWithoutHeader() {
    let context = php_array![NO_HEADERS_KEY => true];
    let expected = a(php_array![php_array!["a", "b"], php_array!["c", "d"]]);
    assert_eq!(
        decode(&CsvEncoder::default(), "a,b\nc,d\n", &context),
        expected
    );
    let encoder = CsvEncoder::new(&php_array![NO_HEADERS_KEY => true]);
    assert_eq!(decode(&encoder, "a,b\nc,d\n", &context), expected);
}

#[test]
fn testDecodeWithoutHeaderUsesProvidedHeadersAsKeys() {
    let encoder = CsvEncoder::default();
    let with = |headers: Option<PhpArray>| {
        let mut context = php_array![NO_HEADERS_KEY => true];
        if let Some(headers) = headers {
            context.insert(HEADERS_KEY, Value::Array(headers));
        }
        context
    };

    assert_same(
        &decode(&encoder, "abc\ndef\nxyz\n", &with(Some(php_array!["name"]))),
        &a(php_array![
            php_array!["name" => "abc"],
            php_array!["name" => "def"],
            php_array!["name" => "xyz"],
        ]),
    );
    assert_same(
        &decode(
            &encoder,
            "a,b\nc,d\n",
            &with(Some(php_array!["first", "last"])),
        ),
        &a(php_array![
            php_array!["first" => "a", "last" => "b"],
            php_array!["first" => "c", "last" => "d"],
        ]),
    );
    assert_same(
        &decode(&encoder, "a,b\nc,d\n", &with(Some(php_array!["first"]))),
        &a(php_array![
            php_array!["first" => "a", 1 => "b"],
            php_array!["first" => "c", 1 => "d"],
        ]),
    );
    assert_same(
        &decode(
            &encoder,
            "a,b",
            &with(Some(php_array!["user.first", "user.last"])),
        ),
        &a(php_array![php_array![
            "user" => php_array!["first" => "a", "last" => "b"]
        ]]),
    );
    assert_same(
        &decode(&encoder, "a,b\nc,d\n", &with(None)),
        &a(php_array![php_array!["a", "b"], php_array!["c", "d"]]),
    );
}

#[test]
fn testBOMIsAddedOnDemand() {
    let value = php_array!["foo" => "hello", "bar" => "hey ho"];
    assert_eq!(
        encode(
            &CsvEncoder::default(),
            a(value),
            &php_array![OUTPUT_UTF8_BOM_KEY => true]
        ),
        "\u{FEFF}foo,bar\nhello,\"hey ho\"\n"
    );
}

#[test]
fn testBOMCanNotBeAddedToNonUtf8Csv() {
    // mb_convert_encoding('ÄÖÜ', 'ISO-8859-1', 'UTF-8')
    let value = php_array![Value::String(b"\xC4\xD6\xDC".as_slice().into())];

    let error = CsvEncoder::default()
        .encode(&a(value), "csv", &php_array![OUTPUT_UTF8_BOM_KEY => true])
        .unwrap_err();
    assert_eq!(error.class, Class::UnexpectedValue);
    assert_eq!(
        error.message,
        "You are trying to add a UTF-8 BOM to a non UTF-8 text."
    );
}

#[test]
fn testBOMIsStripped() {
    let csv = "\u{FEFF}foo,bar\nhello,\"hey ho\"\n";
    assert_eq!(
        decode(&CsvEncoder::default(), csv, &single()),
        a(php_array!["foo" => "hello", "bar" => "hey ho"])
    );
}

#[test]
fn testEndOfLine() {
    let value = php_array!["foo" => "hello", "bar" => "test"];
    assert_eq!(
        encode(
            &CsvEncoder::default(),
            a(value),
            &php_array![END_OF_LINE => "\r\n"]
        ),
        "foo,bar\r\nhello,test\r\n"
    );
}

#[test]
fn testEmptyEndOfLine() {
    let value = || a(php_array!["foo" => "hello", "bar" => "test"]);

    assert_eq!(
        encode(
            &CsvEncoder::default(),
            value(),
            &php_array![END_OF_LINE => ""]
        ),
        "foo,barhello,test"
    );
    assert_eq!(
        encode(
            &CsvEncoder::default(),
            value(),
            &php_array![END_OF_LINE => "", NO_HEADERS_KEY => true]
        ),
        "hello,test"
    );

    let encoder = CsvEncoder::new(&php_array![END_OF_LINE => ""]);
    assert_eq!(
        encode(&encoder, value(), &PhpArray::new()),
        "foo,barhello,test"
    );
}

#[test]
fn testEndOfLinePassedInConstructor() {
    let encoder = CsvEncoder::new(&php_array![END_OF_LINE => "\r\n"]);
    assert_eq!(
        encode(
            &encoder,
            a(php_array!["foo" => "hello", "bar" => "test"]),
            &PhpArray::new()
        ),
        "foo,bar\r\nhello,test\r\n"
    );
}

/// `new \IteratorIterator($iterator)`.
#[derive(Debug)]
struct IteratorIterator(Value);

impl PhpObject for IteratorIterator {
    fn class(&self) -> &'static str {
        "IteratorIterator"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        matches!(class, "Traversable" | "Iterator" | "OuterIterator")
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        self.0.as_object().and_then(|o| o.traverse())
    }
}

#[test]
fn testIterable() {
    let data = || {
        php_array![
            php_array!["foo" => "hello", "bar" => "hey ho"],
            php_array!["foo" => "hi", "bar" => "let's go"],
        ]
    };
    let pairs = data()
        .iter()
        .map(|(k, v)| (k.to_value(), v.clone()))
        .collect();
    let cases = [
        // array
        a(data()),
        // array iterator
        Value::new_object(ArrayIterator::new(data())),
        // iterator aggregate
        Value::new_object(IteratorIterator(Value::new_object(ArrayIterator::new(
            data(),
        )))),
        // generator
        generator(pairs),
    ];
    for data in cases {
        assert_eq!(enc(data), "foo,bar\nhello,\"hey ho\"\nhi,\"let's go\"\n");
    }
}

/// `provideConflictingColumns()`.
#[rstest]
#[case(
    php_array!["user.name" => "Alice", "user" => php_array!["name" => "Bob"]],
    ".",
    "user.name"
)]
#[case(
    php_array!["user" => php_array!["name" => Value::Null], "user/name" => "Bob"],
    "/",
    "user/name"
)]
fn testEncodeRejectsConflictingColumns(
    #[case] row: PhpArray,
    #[case] separator: &str,
    #[case] column: &str,
) {
    let error = CsvEncoder::default()
        .encode(
            &a(php_array![row]),
            "csv",
            &php_array![KEY_SEPARATOR_KEY => separator],
        )
        .unwrap_err();

    assert!(matches!(error.class, Class::NotEncodableValue), "{error:?}");
    assert_eq!(
        error.message,
        format!("Multiple values map to the CSV column \"{column}\".")
    );
}

/// `provideConflictingHeaders()`.
#[rstest]
#[case("user,user.id")]
#[case("user.id,user")]
fn testDecodeRejectsConflictingHeaders(#[case] headers: &str) {
    let error = CsvEncoder::default()
        .decode(
            format!("{headers}\na,b\n").as_bytes(),
            "csv",
            &PhpArray::new(),
        )
        .unwrap_err();

    assert!(matches!(error.class, Class::NotEncodableValue), "{error:?}");
    assert_eq!(
        error.message,
        "CSV header \"user\" cannot be both a value and a nested array."
    );
}

#[test]
fn testDecodeWithoutHeaderKeepsColumnsMissingFromTheFirstRow() {
    let csv = "a\nb,c\nd\ne,f,g\n";
    let encoder = CsvEncoder::default();
    let mut context = php_array![NO_HEADERS_KEY => true];

    assert_same(
        &decode(&encoder, csv, &context),
        &a(php_array![
            php_array!["a"],
            php_array!["b", "c"],
            php_array!["d"],
            php_array!["e", "f", "g"],
        ]),
    );

    context.insert(HEADERS_KEY, a(php_array!["id", "user.name"]));
    assert_same(
        &decode(&encoder, csv, &context),
        &a(php_array![
            php_array!["id" => "a"],
            php_array!["id" => "b", "user" => php_array!["name" => "c"]],
            php_array!["id" => "d"],
            php_array!["id" => "e", "user" => php_array!["name" => "f"], 2 => "g"],
        ]),
    );
}

#[test]
fn testEncodeDuplicateHeaders() {
    let context = php_array![HEADERS_KEY => php_array!["name", "id", "name"]];
    let rows = php_array![php_array!["id" => 1, "name" => "Alice", "city" => "Paris"]];

    assert_eq!(
        "name,id,city\nAlice,1,Paris\n",
        encode(&CsvEncoder::default(), a(rows), &context)
    );
}

/// `provideNullAndNestedValues()`.
#[rstest]
#[case::null_first(
    php_array![
        php_array!["id" => 1, "user" => Value::Null],
        php_array!["id" => 2, "user" => php_array!["name" => Value::Null, "city" => "Paris"]],
    ],
    "id,user.name,user.city,user\n1,,,\n2,,Paris,\n",
    php_array![
        php_array!["id" => "1", "user" => ""],
        php_array!["id" => "2", "user" => php_array!["name" => "", "city" => "Paris"]],
    ]
)]
#[case::nested_first(
    php_array![
        php_array!["id" => 2, "user" => php_array!["name" => Value::Null, "city" => "Paris"]],
        php_array!["id" => 1, "user" => Value::Null],
    ],
    "id,user,user.name,user.city\n2,,,Paris\n1,,,\n",
    php_array![
        php_array!["id" => "2", "user" => php_array!["name" => "", "city" => "Paris"]],
        php_array!["id" => "1", "user" => ""],
    ]
)]
#[case::several_levels(
    php_array![
        php_array!["a" => Value::Null],
        php_array!["a" => php_array!["b" => Value::Null, "c" => 1]],
        php_array!["a" => php_array!["b" => php_array!["d" => 2], "c" => 3]],
    ],
    "a,a.b,a.c,a.b.d\n,,,\n,,1,\n,,3,2\n",
    php_array![
        php_array!["a" => ""],
        php_array!["a" => php_array!["b" => "", "c" => "1"]],
        php_array!["a" => php_array!["b" => php_array!["d" => "2"], "c" => "3"]],
    ]
)]
fn testDecodeNullAndNestedValuesOfTheSameKey(
    #[case] data: PhpArray,
    #[case] csv: &str,
    #[case] expected: PhpArray,
) {
    assert_eq!(csv, enc(a(data)));
    assert_same(&dec(csv), &a(expected));
}

#[test]
fn testDecodeLongNestedHeadersOnManyRows() {
    let rows = "1,2\n".repeat(50_000);

    let start = Instant::now();
    dec(&format!("foo.a,foo.b\n{rows}"));
    let short_duration = start.elapsed();

    let name = "foo".repeat(200_000);

    let start = Instant::now();
    let result = dec(&format!("{name}.a,{name}.b\n{rows}"));
    let duration = start.elapsed();

    // The length of the names should not matter when reading the rows
    assert!(
        duration < Duration::from_secs(5) || duration < 5 * short_duration,
        "{duration:?}, {short_duration:?}"
    );
    let result = result.as_array().unwrap();
    assert_eq!(50_000, result.len());
    assert_same(
        result.get(&49_999.into()).unwrap(),
        &a(php_array![name.as_str() => php_array!["a" => "1", "b" => "2"]]),
    );
}

/// The pairs of `yield from $rows` for lists of rows.
fn yield_from(lists: &[PhpArray; 2]) -> Vec<(Value, Value)> {
    lists
        .iter()
        .flat_map(|list| {
            list.iter()
                .map(|(key, value)| (key.to_value(), value.clone()))
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn testEncodeRowsWithRepeatedIteratorKeys() {
    let rows = generator(yield_from(&[
        php_array![php_array!["id" => 1], php_array!["id" => 2]],
        php_array![php_array!["id" => 3], php_array!["id" => 4]],
    ]));

    assert_eq!("id\n1\n2\n3\n4\n", enc(rows));
}

#[test]
fn testEncodeAssociativeIteratorAsOneRow() {
    let row = Value::new_object(ArrayIterator::new(
        php_array!["user" => php_array!["id" => 1], "name" => "Alice"],
    ));

    assert_eq!("user.id,name\n1,Alice\n", enc(row));
}
