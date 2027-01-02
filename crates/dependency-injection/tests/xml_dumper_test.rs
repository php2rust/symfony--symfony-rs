//! Tests/Dumper/XmlDumperTest.php at symfony/dependency-injection
//! v8.2.2. The fixture containers are built in Rust
//! (support/containers.rs). Where upstream compares XML documents
//! (`assertXmlStringEqualsXmlFile`) or a fixture file, the dump is
//! compared byte for byte with what PHP's XmlDumper writes for the same
//! container (tests/data/dumpers.json, `scripts/record.sh di-dumpers`),
//! which is that fixture file wherever upstream compares bytes;
//! upstream's literal expectations are kept as they are.
//!
//! testCompiledContainerCanBeDumped compiles container9 only up to the
//! dump: compiling its `Expression` in PHP needs symfony/cache, so its
//! compiled dump is not recorded.
//!
//! The test after the upstream ones is an extra: the recorder's "edge"
//! container.
//!
//! Upstream: symfony/dependency-injection Tests/Dumper/XmlDumperTest.php
#![allow(non_snake_case, clippy::unwrap_used, clippy::doc_markdown)]

use containers::*;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_dependency_injection::argument::{LazyProxyArgument, TaggedClassMapArgument};
use php2rs_rustfony_dependency_injection::dumper::{DumperInterface, XmlDumper};
use php2rs_rustfony_dependency_injection::{ContainerBuilder, InvalidBehavior, Reference};

use crate::{containers, loader_support, support};

fn dump(container: &mut ContainerBuilder) -> String {
    let out = XmlDumper::new(container).dump(&PhpArray::new()).unwrap();
    String::from_utf8(out.as_bytes().to_vec()).unwrap()
}

/// `assertXmlStringEqualsGeneratedXmlFile()`, against PHP's dump.
fn assert_recorded(case: &str, mut container: ContainerBuilder) {
    let expected = recorded(case).unwrap();
    let dumped = dump(&mut container);
    assert_eq!(
        String::from_utf8_lossy(&expected),
        String::from_utf8_lossy(&with_path_placeholder(dumped.as_bytes())),
        "{case}"
    );
}

/// `assertXmlStringEqualsGeneratedXmlFile()`, against the fixture file,
/// which is what PHP's dumper writes.
fn assert_fixture(file: &str, mut container: ContainerBuilder) {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let expected = std::fs::read_to_string(format!("{fixtures}/xml/{file}")).unwrap();
    assert_eq!(expected, dump(&mut container), "{file}");
}

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>
<container xmlns=\"http://symfony.com/schema/dic/services\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"http://symfony.com/schema/dic/services https://symfony.com/schema/dic/services/services-1.0.xsd\">
  <services>
    <service id=\"service_container\" class=\"Symfony\\Component\\DependencyInjection\\ContainerInterface\" public=\"true\" synthetic=\"true\"/>
";

#[test]
fn testDump() {
    // ->dump() dumps an empty container as an empty XML file
    assert_recorded("xml:empty", ContainerBuilder::new());
}

#[test]
fn testExportParameters() {
    // ->dump() dumps parameters
    assert_recorded("xml:container8", container8());
}

#[test]
fn testAddService() {
    // ->dump() dumps services
    assert_recorded("xml:container9", container9());

    let mut container = container_with_object_argument();
    let e = XmlDumper::new(&mut container)
        .dump(&PhpArray::new())
        .unwrap_err();
    assert!(e.instance_of("RuntimeException"));
    assert_eq!(
        "Unable to dump a service container if a parameter is an object or a resource, got \"stdClass\".",
        e.message()
    );
    assert_eq!(
        recorded("xml:object_argument").unwrap_err(),
        (e.class(), e.message())
    );
}

#[test]
fn testDumpAnonymousServices() {
    let mut container = container11();
    assert_eq!(
        format!(
            "{HEAD}    <service id=\"foo\" class=\"FooClass\" public=\"true\">
      <argument type=\"service\">
        <service class=\"BarClass\">
          <argument type=\"service\">
            <service class=\"BazClass\"/>
          </argument>
        </service>
      </argument>
    </service>
  </services>
</container>
"
        ),
        dump(&mut container)
    );
}

#[test]
fn testDumpEntities() {
    let mut container = container12();
    assert_eq!(
        format!(
            "{HEAD}    <service id=\"foo\" class=\"FooClass\\Foo\" public=\"true\">
      <tag name=\"foo&quot;bar\\bar\" foo=\"foo&quot;barřž€\"/>
      <argument>foo&lt;&gt;&amp;bar</argument>
    </service>
  </services>
</container>
"
        ),
        dump(&mut container)
    );
}

#[test]
fn testDumpEncodesSpecialChars() {
    let mut container = ContainerBuilder::new();
    let foo = container.register("foo", Some("Foo")).unwrap();
    foo.add_tag(
        "foo",
        php_array![
            "cr" => "a\rb",
            "invalid" => Value::String(PhpString::from(b"a\xFFb".as_slice())),
            "quotes" => "a'b\"c",
            "whitespace" => "a\tb\nc",
            "utf8" => "é",
        ],
    );
    for argument in ["a'b\"c", "a\rb", "0x1F", "0b01", "0B01"] {
        foo.add_argument(argument);
    }

    let expected = "    <service id=\"foo\" class=\"Foo\">
      <tag name=\"foo\" cr=\"a&#13;b\" invalid=\"a\u{FFFD}b\" quotes=\"a'b&quot;c\" whitespace=\"a\tb
c\" utf8=\"é\"/>
      <argument>a'b\"c</argument>
      <argument>a&#13;b</argument>
      <argument type=\"string\">0x1F</argument>
      <argument type=\"string\">0b01</argument>
      <argument>0B01</argument>
    </service>";
    let dumped = dump(&mut container);
    assert!(dumped.contains(expected), "{dumped}");
}

#[test]
fn testDumpDecoratedServices() {
    for (expected, mut container) in [
        (
            format!(
                "{HEAD}    <service id=\"foo\" class=\"FooClass\\Foo\" public=\"true\" decorates=\"bar\" decoration-inner-name=\"bar.woozy\"/>
  </services>
</container>
"
            ),
            container15(),
        ),
        (
            format!(
                "{HEAD}    <service id=\"foo\" class=\"FooClass\\Foo\" public=\"true\" decorates=\"bar\"/>
  </services>
</container>
"
            ),
            container16(),
        ),
        (
            format!(
                "{HEAD}    <service id=\"decorator\" decorates=\"decorated\" decoration-on-invalid=\"null\" decoration-inner-name=\"decorated.inner\" decoration-priority=\"1\"/>
  </services>
</container>
"
            ),
            container34(),
        ),
    ] {
        assert_eq!(expected, dump(&mut container));
    }
}

#[test]
fn testCompiledContainerCanBeDumped() {
    for (name, mut container) in [
        ("container8", container8()),
        ("container9", container9()),
        ("container11", container11()),
        ("container12", container12()),
        ("container14", container14()),
    ] {
        container.compile(false).unwrap();
        let dumped = dump(&mut container);
        if name != "container9" {
            assert_eq!(
                String::from_utf8(recorded(&format!("xml:compiled_{name}")).unwrap()).unwrap(),
                dumped,
                "{name}"
            );
        }
    }
}

#[test]
fn testDumpInlinedServices() {
    assert_recorded("xml:container21", container21());
}

#[test]
fn testDumpAutowireData() {
    assert_recorded("xml:container24", container24());
}

#[test]
fn testTaggedArguments() {
    assert_recorded("xml:tagged_arguments", tagged_arguments(false));
}

#[test]
fn testTaggedClassMapArguments() {
    let mut container = ContainerBuilder::new();
    for (id, index, exclude) in [
        ("foo_tagged_class_map", None, vec![]),
        ("foo2_tagged_class_map", Some("key"), vec!["baz"]),
        ("foo3_tagged_class_map", None, vec!["baz", "qux"]),
    ] {
        let exclude = exclude.into_iter().map(str::to_owned).collect();
        container
            .register(id, Some("Bar"))
            .unwrap()
            .set_public(true)
            .add_argument(TaggedClassMapArgument::new("foo_tag", index, exclude));
    }
    assert_fixture("services_with_tagged_class_map_arguments.xml", container);
}

#[test]
fn testLegacyTaggedArguments() {
    assert_recorded("xml:legacy_tagged_arguments", tagged_arguments(true));
}

#[test]
fn testServiceClosure() {
    assert_recorded("xml:service_closure", service_closure());
}

#[test]
fn testLazyProxyArgument() {
    let mut container = ContainerBuilder::new();
    let foo = container.register("foo", Some("Foo")).unwrap();
    for (behavior, interfaces) in [
        (InvalidBehavior::Ignore, Value::Array(PhpArray::new())),
        (InvalidBehavior::Exception, Value::from("BarInterface")),
        (
            InvalidBehavior::Exception,
            Value::Array(php_array!["BarInterface", "BazInterface"]),
        ),
    ] {
        let reference = Reference::with_behavior("bar", behavior);
        foo.add_argument(LazyProxyArgument::new(reference, &interfaces).unwrap());
    }
    assert_fixture("services_with_lazy_proxy_argument.xml", container);
}

#[test]
fn testLazyProxyArgumentOnCompiledContainer() {
    let mut container = ContainerBuilder::new();
    container.register("bar", Some("stdClass")).unwrap();
    let proxy =
        LazyProxyArgument::new(Reference::new("bar"), &Value::Array(PhpArray::new())).unwrap();
    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .add_argument(proxy);
    support::compile(&mut container, false).unwrap();

    let dump = dump(&mut container);

    assert!(
        dump.contains("<argument type=\"lazy_proxy\" id=\"bar\"/>"),
        "{dump}"
    );
    assert!(dump.contains("<service id=\".lazy.bar."), "{dump}");
}

#[test]
fn testEnvClosure() {
    assert_recorded("xml:env_closure", env_closure());
}

#[test]
fn testDumpAbstractServices() {
    assert_recorded("xml:container_abstract", container_abstract());
}

#[test]
fn testDumpHandlesEnumeration() {
    assert_recorded("xml:enumeration", enumeration());
}

#[test]
fn testDumpHandlesDefaultAttribute() {
    for (kind, case) in [
        ("array", "xml:default_array"),
        ("object", "xml:default_object"),
        ("enum", "xml:default_enumeration"),
    ] {
        // assertSame(file_get_contents($expectedFile), ...): the recording
        // is that file.
        assert_recorded(case, default_attribute(kind));
    }
}

#[test]
fn testDumpServiceWithAbstractArgument() {
    assert_recorded("xml:abstract_argument", abstract_argument());
}

#[test]
fn testDumpNonScalarTags() {
    assert_recorded("xml:non_scalar_tags", container_non_scalar_tags());
}

#[test]
fn edge_container_dumps_as_php_does() {
    assert_recorded("xml:edge", edge());
}

#[test]
fn testDumpAliasOfAliasKeepsItsOwnFlags() {
    let dumped = XmlDumper::new(&mut aliases_of_aliases())
        .dump(&PhpArray::new())
        .unwrap();

    let expected = "    <service id=\"private_alias\" alias=\"foo\"/>
    <service id=\"public_alias\" alias=\"foo\" public=\"true\"/>
    <service id=\"deprecated_alias\" alias=\"foo\">
      <deprecated package=\"vendor/package\" version=\"1.1\">The \"%alias_id%\" alias is deprecated.</deprecated>
    </service>
    <service id=\"alias_of_deprecated\" alias=\"foo\"/>
";
    assert!(dumped.to_string_lossy().contains(expected));
}
