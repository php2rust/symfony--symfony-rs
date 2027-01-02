//! QtFileLoaderTest.php at symfony/translation v8.2.3. Names and
//! assertions are PHPUnit's; the fixtures are upstream's Tests/Fixtures,
//! copied to tests/fixtures. `getResources()` is compared as the
//! resources' class and `__toString()`.
//!
//! Upstream: symfony/translation Tests/Loader/QtFileLoaderTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_translation::exception::Previous;
use php2rs_rustfony_translation::{Class, LoaderInterface, QtFileLoader};
use rstest::rstest;
use symfony_config::resource::{FileResource, ResourceInterface, file_resource};

use crate::common::{load_contents, messages, resource_file};

fn fixture(name: &str) -> Vec<u8> {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR")).into_bytes()
}

fn load_err(resource: &[u8]) -> php2rs_rustfony_translation::Error {
    match QtFileLoader.load(resource, b"en", b"domain1") {
        Ok(c) => panic!("expected an exception, got {c:?}"),
        Err(e) => e,
    }
}

#[test]
fn testLoad() {
    let resource = fixture("resources.ts");
    let catalogue = QtFileLoader
        .load(&resource, b"en", b"resources")
        .expect("load");

    let mut want = PhpArray::new();
    for (k, v) in [("foo", "bar"), ("foo_bar", "foobar"), ("bar_foo", "barfoo")] {
        want.insert(Key::from_bytes(k.as_bytes()), Value::string(v));
    }
    assert_eq!(catalogue.all(Some(b"resources")), want);
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
    let resources = catalogue.get_resources();
    assert_eq!(resources.len(), 1);
    assert_eq!(resources[0].class(), file_resource::CLASS);
    assert_eq!(
        resources[0].to_string(),
        FileResource::new(&resource)
            .expect("FileResource")
            .to_string()
    );
}

#[test]
fn testLoadNonExistingResource() {
    assert_eq!(
        *load_err(&fixture("non-existing.ts")).class(),
        Class::NotFoundResource
    );
}

#[test]
fn testLoadNonLocalResource() {
    assert_eq!(
        *load_err(b"http://domain1.com/resources.ts").class(),
        Class::InvalidResource
    );
}

#[test]
fn testLoadInvalidResource() {
    assert_eq!(
        *load_err(&fixture("invalid-xml-resources.xlf")).class(),
        Class::InvalidResource
    );
}

#[test]
fn testLoadEmptyResource() {
    let resource = fixture("empty.xlf");
    let e = load_err(&resource);
    assert_eq!(*e.class(), Class::InvalidResource);
    let mut message = b"Unable to load \"".to_vec();
    message.extend_from_slice(&resource);
    message.extend_from_slice(b"\".");
    assert!(e.get_message().starts_with(&message));
}

#[test]
fn testLoadsOnlyMessagesFromTheRequestedContext() {
    let domain = br#"Customer "messages""#;
    let catalogue = QtFileLoader
        .load(&fixture("contexts.ts"), b"en", domain)
        .expect("load");

    assert_eq!(
        messages(&[("title", "Welcome")]),
        catalogue.all(Some(domain))
    );
}

#[test]
fn testLoadZeroTranslation() {
    let contents = r#"<?xml version="1.0" encoding="utf-8"?>
<TS version="2.1">
  <context>
    <name>messages</name>
    <message>
      <source>count</source>
      <translation>0</translation>
    </message>
    <message>
      <source>todo</source>
      <translation type="unfinished"></translation>
    </message>
  </context>
</TS>"#;
    assert_eq!(
        messages(&[("count", "0")]),
        load_contents(&QtFileLoader, contents.as_bytes())
    );
}

#[test]
fn testSkipObsoleteAndVanishedTranslations() {
    let contents = r#"<?xml version="1.0" encoding="utf-8"?>
<TS version="2.1">
  <context>
    <name>messages</name>
    <message>
      <source>old</source>
      <translation type="obsolete">ancien</translation>
    </message>
    <message>
      <source>gone</source>
      <translation type="vanished">parti</translation>
    </message>
    <message>
      <source>wip</source>
      <translation type="unfinished">brouillon</translation>
    </message>
    <message>
      <source>done</source>
      <translation>fini</translation>
    </message>
  </context>
</TS>"#;
    assert_eq!(
        messages(&[("wip", "brouillon"), ("done", "fini")]),
        load_contents(&QtFileLoader, contents.as_bytes())
    );
}

#[test]
fn testLoadByteElements() {
    let contents = r#"<?xml version="1.0" encoding="utf-8"?>
<TS version="2.1">
  <context>
    <name>messages</name>
    <message>
      <source>a<byte value="xd"/>b</source>
      <translation>c<byte value="x1f"/>d<byte value="9"/></translation>
    </message>
  </context>
</TS>"#;
    assert_eq!(
        messages(&[("a\rb", "c\x1fd\t")]),
        load_contents(&QtFileLoader, contents.as_bytes())
    );
}

#[test]
fn testLoadQtDoctype() {
    let contents = r#"<?xml version="1.0" encoding="utf-8"?>
<!DOCTYPE TS>
<TS version="2.1" language="fr_FR">
<context>
    <name>messages</name>
    <message>
        <location filename="main.cpp" line="12"/>
        <source>foo</source>
        <translation>bar</translation>
    </message>
</context>
</TS>"#;
    assert_eq!(
        messages(&[("foo", "bar")]),
        load_contents(&QtFileLoader, contents.as_bytes())
    );
}

#[rstest]
#[case::empty_internal_subset("<!DOCTYPE TS []>")]
#[case::entity_declaration(r#"<!DOCTYPE TS [<!ENTITY foo "bar">]>"#)]
#[case::external_entity(r#"<!DOCTYPE TS [<!ENTITY foo SYSTEM "foo.xml">]>"#)]
#[case::system_id(r#"<!DOCTYPE TS SYSTEM "ts.dtd">"#)]
#[case::public_id(r#"<!DOCTYPE TS PUBLIC "-//Qt//DTD TS//EN" "ts.dtd">"#)]
#[case::other_root_name("<!DOCTYPE foo>")]
#[case::second_doctype(r#"<!DOCTYPE TS><!DOCTYPE TS [<!ENTITY foo "bar">]>"#)]
fn testLoadRejectsOtherDoctypes(#[case] doctype: &str) {
    let contents = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n{doctype}\n<TS version=\"2.1\"><context><name>messages</name><message><source>foo</source><translation>bar</translation></message></context></TS>"
    );
    let (_dir, resource) = resource_file(contents.as_bytes());

    let error = load_err(&resource);

    assert_eq!(Class::InvalidResource, *error.class());
    let previous = match error.get_previous() {
        Some(Previous::Config(previous)) => previous.get_message().to_vec(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        "Document types are not allowed.",
        String::from_utf8_lossy(&previous)
    );
}
