//! Port of PropertyInfoCacheWarmerTest.php.
//!
//! Upstream: symfony/property-info Tests/CacheWarmer/PropertyInfoCacheWarmerTest.php

use std::path::PathBuf;
use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::reflection::Visibility;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_property_info::cache_warmer::PropertyInfoCacheWarmer;
use php2rs_rustfony_property_info::extractor::php_doc_extractor::PhpDocExtractor;
use php2rs_rustfony_property_info::extractor::reflection_extractor::ReflectionExtractor;
use php2rs_rustfony_property_info::{
    Context, PropertyAccessExtractor as _, PropertyInfoCacheExtractor, PropertyInfoExtractor,
    PropertyListExtractor as _, PropertyNameExtractor as _, PropertyTypeExtractor as _,
};
use symfony_bundle_test::VarDir;
use symfony_cache::ArrayAdapter;
use symfony_cache::php_array_adapter::PhpArrayAdapter;
use symfony_type_info::class_table;

use crate::common::{declare_fixtures, fixture};

fn create_extractor() -> PropertyInfoExtractor {
    declare_fixtures();
    let reflection = Arc::new(ReflectionExtractor::default());
    let php_doc = Arc::new(PhpDocExtractor::default());
    PropertyInfoExtractor::new(
        vec![reflection.clone()],
        vec![php_doc.clone(), reflection.clone()],
        vec![php_doc],
        vec![reflection.clone()],
        vec![reflection.clone()],
    )
    .with_property_name_extractors(vec![reflection])
}

/// The directory, and the warmer of `$classes` that writes into it.
fn warmer(classes: &[&str], providers: PhpArray) -> (VarDir, PropertyInfoCacheWarmer) {
    let dir = VarDir::new();
    let warmer = PropertyInfoCacheWarmer::new(
        Arc::new(create_extractor()),
        classes.iter().map(|class| fixture(class)).collect(),
        file(&dir),
        Value::Array(providers),
    );
    (dir, warmer)
}

fn file(dir: &VarDir) -> String {
    format!("{}/property_info.php", dir.path())
}

#[test]
fn testRuntimeReadsAreServedByTheWarmedFile() {
    let classes = ["Dummy", "Php80PromotedDummy"];
    let extractor = create_extractor();
    let (dir, warmer) = warmer(&classes, PhpArray::new());
    let path = dir.path();
    warmer.warm_up(&path, Some(&path)).unwrap();

    let context = Context::default();
    let fallback_pool = ArrayAdapter::new();
    let cached_extractor = PropertyInfoCacheExtractor::new(
        create_extractor(),
        PhpArrayAdapter::new(file(&dir), fallback_pool.clone()),
    );
    for class in classes.map(fixture) {
        let properties = extractor.get_properties(&class, &context).unwrap().unwrap();
        assert_ne!(Vec::<String>::new(), properties);
        assert_eq!(
            Some(&properties),
            cached_extractor
                .get_properties(&class, &context)
                .unwrap()
                .as_ref()
        );
        for property in &properties {
            assert_eq!(
                extractor.is_readable(&class, property, &context).unwrap(),
                cached_extractor
                    .is_readable(&class, property, &context)
                    .unwrap()
            );
            assert_eq!(
                extractor.is_writable(&class, property, &context).unwrap(),
                cached_extractor
                    .is_writable(&class, property, &context)
                    .unwrap()
            );
            assert_eq!(
                extractor.get_type(&class, property, &context).unwrap(),
                cached_extractor
                    .get_type(&class, property, &context)
                    .unwrap(),
                "{property}"
            );
        }
        let entry = class_table::get(&class).unwrap();
        for method in &entry.info.methods {
            if method.visibility == Visibility::Public {
                assert_eq!(
                    extractor
                        .get_property_name(&class, &method.name, &context)
                        .unwrap(),
                    cached_extractor
                        .get_property_name(&class, &method.name, &context)
                        .unwrap()
                );
            }
        }
    }
    assert_eq!(0, fallback_pool.get_values(false).len());
}

#[test]
fn testMissingClassesAreIgnored() {
    let (dir, warmer) = warmer(&["Missing", "Php80PromotedDummy"], PhpArray::new());
    let path = dir.path();
    warmer.warm_up(&path, Some(&path)).unwrap();

    let fallback_pool = ArrayAdapter::new();
    let cached_extractor = PropertyInfoCacheExtractor::new(
        create_extractor(),
        PhpArrayAdapter::new(file(&dir), fallback_pool.clone()),
    );
    cached_extractor
        .get_properties(&fixture("Php80PromotedDummy"), &Context::default())
        .unwrap();
    assert_eq!(0, fallback_pool.get_values(false).len());
}

#[test]
fn testNothingIsWarmedWithoutBuildDir() {
    let (dir, warmer) = warmer(&["Dummy"], PhpArray::new());

    assert_eq!(
        Vec::<String>::new(),
        warmer.warm_up(&dir.path(), None).unwrap()
    );
    assert!(!PathBuf::from(file(&dir)).exists());
}

#[test]
fn testClassProviderMustBeIterable() {
    let providers = PhpArray::list([Value::new_object(StdClass::default())]);
    let (dir, warmer) = warmer(&[], providers);
    let path = dir.path();

    let e = warmer.warm_up(&path, Some(&path)).unwrap_err();

    assert_eq!("LogicException", e.class);
    assert_eq!(
        "Property info warmup class providers must be iterable, \"stdClass\" given.",
        e.message.to_string_lossy()
    );
}
