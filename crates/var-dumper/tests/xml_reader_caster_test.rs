//! Port of Symfony\Component\VarDumper\Tests\Caster\XmlReaderCasterTest.php.
//!
//! The reader opens upstream's fixture; the test skips, with a note,
//! when `upstream/` is not fetched.
//!
//! Upstream: symfony/var-dumper Tests/Caster/XmlReaderCasterTest.php

use std::path::Path;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;
use php2rs_rustfony_var_dumper::xml_reader::{SUBST_ENTITIES, XmlReader};
use rstest::{fixture, rstest};

fn assert_dump_matches_format(expected: &str, data: &Value) {
    VarDumperTestTrait::new().assert_dump_matches_format(&Value::from(expected), data, 0, "");
}

/// `setUp()`: a reader on `Fixtures/xml_reader.xml`; `None` when
/// `upstream/` is not fetched.
#[fixture]
fn reader() -> Option<XmlReader> {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/var-dumper/Tests/Fixtures/xml_reader.xml");
    let reader = XmlReader::new();
    if !reader.open(&fixture.to_string_lossy()) {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
        return None;
    }
    Some(reader)
}

#[rstest]
fn testParserProperty(reader: Option<XmlReader>) {
    let Some(reader) = reader else {
        return;
    };
    reader.set_parser_property(SUBST_ENTITIES, true).unwrap();

    let expected_dump = r"XMLReader {%A
  +nodeType: ~ int
%A
  parserProperties: {
    SUBST_ENTITIES: true
     …3
  }
   …12
}";

    let reader = Value::Object(std::sync::Arc::new(reader));
    assert_dump_matches_format(expected_dump, &reader);
    reader.as_object().unwrap().call_method("close", &[]);
}

#[test]
fn testWithUninitializedXMLReader() {
    let reader = Value::Object(std::sync::Arc::new(XmlReader::new()));

    let expected_dump = r"XMLReader {%A
  +nodeType: ~ int
%A
   …13
}";

    assert_dump_matches_format(expected_dump, &reader);
}
