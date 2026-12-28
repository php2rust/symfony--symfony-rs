//! Port of Symfony\Component\Routing\Tests\Loader\AttributeFileLoaderTest.php.
//!
//! The fixture files are upstream's; their classes are PHP's reflection
//! of them, recorded (`attribute_fixtures.rs`).
//!
//! Upstream: symfony/routing Tests/Loader/AttributeFileLoaderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_routing::loader::{AttributeClassLoader, AttributeFileLoader};
use php2rs_rustfony_routing::route_collection::RouteCollection;
use symfony_config::file_locator::FileLocator;
use symfony_config::loader::LoaderInterface;

use crate::attribute_fixtures::{Traceable, traceable};
use crate::common::routing_fixtures;

struct Setup {
    class_loader: Arc<AttributeClassLoader<Traceable>>,
    loader: Arc<AttributeFileLoader<Traceable>>,
    fixtures: String,
}

fn set_up() -> Option<Setup> {
    let fixtures = routing_fixtures()?;
    let class_loader = traceable(None);
    let loader = AttributeFileLoader::new(
        Arc::new(FileLocator::new(Vec::<&str>::new())),
        Arc::clone(&class_loader),
    );
    Some(Setup {
        class_loader,
        loader,
        fixtures,
    })
}

impl Setup {
    fn load(&self, file: &str) -> Option<RouteCollection> {
        self.loader
            .load_file(&Value::string(format!("{}/{file}", self.fixtures)), None)
            .unwrap()
    }

    fn found(&self) -> Vec<String> {
        self.class_loader.subclass().found()
    }
}

const ATTRIBUTES_FIXTURES: &str =
    "Symfony\\Component\\Routing\\Tests\\Fixtures\\AttributesFixtures\\";

#[test]
fn testLoad() {
    let Some(t) = set_up() else { return };
    assert_eq!(0, t.load("AttributedClasses/FooClass.php").unwrap().count());
    assert_eq!(
        vec!["Symfony\\Component\\Routing\\Tests\\Fixtures\\AttributedClasses\\FooClass"],
        t.found()
    );
}

#[test]
fn testLoadTraitWithClassConstant() {
    let Some(t) = set_up() else { return };
    assert_eq!(0, t.load("AttributedClasses/FooTrait.php").unwrap().count());
    assert_eq!(Vec::<String>::new(), t.found());
}

#[test]
fn testLoadFileWithoutStartTag() {
    let Some(t) = set_up() else { return };
    let e = t
        .loader
        .load_file(
            &Value::string(format!(
                "{}/OtherAnnotatedClasses/NoStartTagClass.php",
                t.fixtures
            )),
            None,
        )
        .err()
        .unwrap();
    assert_eq!("InvalidArgumentException", e.class().name());
    assert!(
        String::from_utf8_lossy(e.get_message()).contains(
            "Did you forget to add the \"<?php\" start tag at the beginning of the file?"
        )
    );
}

#[test]
fn testLoadVariadic() {
    let Some(t) = set_up() else { return };
    assert_eq!(
        1,
        t.load("OtherAnnotatedClasses/VariadicClass.php")
            .unwrap()
            .count()
    );
    assert_eq!(
        vec!["Symfony\\Component\\Routing\\Tests\\Fixtures\\OtherAnnotatedClasses\\VariadicClass"],
        t.found()
    );
}

#[test]
fn testLoadAbstractClass() {
    let Some(t) = set_up() else { return };
    assert!(t.load("AttributedClasses/AbstractClass.php").is_none());
    assert_eq!(Vec::<String>::new(), t.found());
}

#[test]
fn testSupports() {
    let Some(t) = set_up() else { return };
    let fixture = Value::string(format!("{}/annotated.php", t.fixtures));

    assert!(
        t.loader.supports(&fixture, None),
        "->supports() returns true if the resource is loadable"
    );
    assert!(
        !t.loader.supports(&Value::string("foo.foo"), None),
        "->supports() returns true if the resource is loadable"
    );

    assert!(
        t.loader.supports(&fixture, Some(b"attribute")),
        "->supports() checks the resource type if specified"
    );
    assert!(
        !t.loader.supports(&fixture, Some(b"foo")),
        "->supports() checks the resource type if specified"
    );
}

/// `testLoadAttributes*`: the class of an attributes fixture, whose
/// attribute arguments name classes.
fn load_attributes_class(class: &str) {
    let Some(t) = set_up() else { return };
    assert_eq!(
        0,
        t.load(&format!("AttributesFixtures/{class}.php"))
            .unwrap()
            .count()
    );
    assert_eq!(vec![format!("{ATTRIBUTES_FIXTURES}{class}")], t.found());
}

#[test]
fn testLoadAttributesClassAfterComma() {
    load_attributes_class("AttributesClassParamAfterCommaController");
}

#[test]
fn testLoadAttributesInlineClassAfterComma() {
    load_attributes_class("AttributesClassParamInlineAfterCommaController");
}

#[test]
fn testLoadAttributesQuotedClassAfterComma() {
    load_attributes_class("AttributesClassParamQuotedAfterCommaController");
}

#[test]
fn testLoadAttributesInlineQuotedClassAfterComma() {
    load_attributes_class("AttributesClassParamInlineQuotedAfterCommaController");
}

#[test]
fn testLoadAttributesClassAfterParenthesis() {
    load_attributes_class("AttributesClassParamAfterParenthesisController");
}

#[test]
fn testLoadAttributesInlineClassAfterParenthesis() {
    load_attributes_class("AttributesClassParamInlineAfterParenthesisController");
}

#[test]
fn testLoadAttributesQuotedClassAfterParenthesis() {
    load_attributes_class("AttributesClassParamQuotedAfterParenthesisController");
}

#[test]
fn testLoadAttributesInlineQuotedClassAfterParenthesis() {
    load_attributes_class("AttributesClassParamInlineQuotedAfterParenthesisController");
}
