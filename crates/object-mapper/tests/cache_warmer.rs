//! Port of ObjectMapperCacheWarmerTest.php.
//!
//! Upstream: symfony/object-mapper Tests/CacheWarmer/ObjectMapperCacheWarmerTest.php

use std::path::PathBuf;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Object, Value};
use php2rs_rustfony_object_mapper::cache_warmer::ObjectMapperCacheWarmer;
use php2rs_rustfony_object_mapper::exception::Result;
use php2rs_rustfony_object_mapper::metadata::{
    Mapping, ObjectMapperMetadataFactoryInterface, PropertyReadability,
    ReflectionObjectMapperMetadataFactory,
};
use php2rs_rustfony_object_mapper::php::Callback;
use psr_cache::{CacheItemInterface as _, CacheItemPoolInterface as _};
use symfony_bundle_test::VarDir;
use symfony_cache::null_adapter::NullAdapter;
use symfony_cache::php_array_adapter::PhpArrayAdapter;
use symfony_property_access::PropertyAccessor;
use symfony_property_access::property_accessor::{
    MAGIC_GET, MAGIC_SET, THROW_ON_INVALID_PROPERTY_PATH,
};
use symfony_property_info::extractor::reflection_extractor::ReflectionExtractor;

use crate::declared::{declare, fixture};

fn file(dir: &VarDir) -> String {
    format!("{}/object_mapper.php", dir.path())
}

/// `new ObjectMapperCacheWarmer([$source => [$target], ...], $this->file,
/// $metadataFactory)`.
fn warmer(
    dir: &VarDir,
    pairs: &[(&str, &str)],
    metadata_factory: Arc<dyn ObjectMapperMetadataFactoryInterface>,
) -> ObjectMapperCacheWarmer {
    declare();
    let class_map = pairs
        .iter()
        .map(|(source, target)| (fixture(source), vec![fixture(target)]))
        .collect();
    ObjectMapperCacheWarmer::new(class_map, file(dir), metadata_factory)
}

fn warm_up(dir: &VarDir, warmer: &ObjectMapperCacheWarmer) {
    let path = dir.path();
    warmer.warm_up(&path, Some(&path)).unwrap();
}

fn encode(class: &str) -> String {
    let class = fixture(class).replace('\\', "_");
    let encoded = php2rs_compatibility_tools::value::url::rawurlencode(class.as_bytes());
    String::from_utf8(encoded).unwrap()
}

fn class_metadata_key(source: &str, target: &str) -> String {
    format!("class_metadata__{}__{}", encode(source), encode(target))
}

fn property_names_key(class: &str) -> String {
    format!("property_names__{}", encode(class))
}

fn property_metadata_key(source: &str, target: &str) -> String {
    format!("property_metadata__{}__{}", encode(source), encode(target))
}

/// `$this->getArrayPool()->getItem($key)`: the value of a hit.
fn item(dir: &VarDir, key: &str) -> Option<Value> {
    let pool = PhpArrayAdapter::new(file(dir), NullAdapter);
    let item = pool.get_item(key.as_bytes()).unwrap();
    item.is_hit().then(|| item.get())
}

/// `$metadata[$property][$name]`.
fn at(metadata: &Value, property: &str, name: &str) -> Value {
    let property = metadata.as_array().unwrap().get(&Key::from(property));
    let property = property.unwrap().as_array().unwrap();
    property.get(&Key::from(name)).unwrap().clone()
}

#[test]
fn testWarmUpStoresTheClassPropertyNamesAndPropertyMetadataOfEveryMappedPair() {
    let dir = VarDir::new();
    let factory = Arc::new(ReflectionObjectMapperMetadataFactory::new());
    warm_up(&dir, &warmer(&dir, &[("A", "B")], factory));

    assert!(PathBuf::from(file(&dir)).exists());
    assert!(item(&dir, &class_metadata_key("A", "B")).is_some());
    assert!(item(&dir, &property_names_key("A")).is_some());
    assert!(item(&dir, &property_names_key("B")).is_some());
    let metadata = item(&dir, &property_metadata_key("A", "B")).unwrap();
    assert!(metadata.as_array().unwrap().contains_key(&Key::from("foo")));
}

#[test]
fn testWarmUpLeavesToThePropertyAccessorOnlyThePropertiesItDoesNotAccessAsPublicOnes() {
    let dir = VarDir::new();
    let extractor = Arc::new(ReflectionExtractor::default());
    let accessor = PropertyAccessor::new(
        MAGIC_GET | MAGIC_SET,
        THROW_ON_INVALID_PROPERTY_PATH,
        None,
        Some(extractor.clone()),
        Some(extractor.clone()),
    );
    let factory = Arc::new(ReflectionObjectMapperMetadataFactory::new());
    let warmer = warmer(&dir, &[("A", "B")], factory).with_property_accessor(
        Some(Arc::new(accessor)),
        Some(extractor.clone()),
        Some(extractor),
    );
    warm_up(&dir, &warmer);

    let metadata = item(&dir, &property_metadata_key("A", "B")).unwrap();
    let readability = |property: &str| {
        let value = at(&metadata, property, "readability");
        PropertyReadability::from_value(php2rs_compatibility_tools::value::ops::to_int(&value))
            .unwrap()
    };
    assert_eq!(PropertyReadability::Initialized, readability("baz"));
    assert_eq!(Value::Bool(true), at(&metadata, "baz", "targetWritable"));
    assert_eq!(PropertyReadability::Accessor, readability("concat"));
}

/// The anonymous metadata factory of the test: a closure transforms
/// `ClosureTransformSource::$name`.
struct ClosureTransformFactory(ReflectionObjectMapperMetadataFactory);

impl ObjectMapperMetadataFactoryInterface for ClosureTransformFactory {
    fn create(
        &self,
        object: &Object,
        property: Option<&str>,
        context: &php2rs_compatibility_tools::value::PhpArray,
    ) -> Result<Vec<Mapping>> {
        let is_source = object.class() == fixture("CacheWarmer\\ClosureTransformSource");
        if is_source && property == Some("name") {
            let transform =
                Callback::value(|arguments| Ok(arguments.first().cloned().unwrap_or_default()));
            return Ok(vec![Mapping::new(None, None, Value::Null, transform, None)]);
        }
        self.0.create(object, property, context)
    }
}

#[test]
fn testWarmUpSkipsAPairWhoseMetadataCannotBeExportedAndKeepsTheOthers() {
    let dir = VarDir::new();
    let (source, target) = (
        "CacheWarmer\\ClosureTransformSource",
        "CacheWarmer\\ClosureTransformView",
    );
    let factory = ClosureTransformFactory(ReflectionObjectMapperMetadataFactory::new());
    let pairs = [(source, target), ("A", "B")];
    warm_up(&dir, &warmer(&dir, &pairs, Arc::new(factory)));

    assert_eq!(None, item(&dir, &class_metadata_key(source, target)));
    assert_eq!(None, item(&dir, &property_metadata_key(source, target)));
    assert!(item(&dir, &property_metadata_key("A", "B")).is_some());
}

#[test]
fn testWarmUpSkipsAnAbstractSource() {
    let dir = VarDir::new();
    let (source, target) = (
        "CacheWarmer\\AbstractSource",
        "CacheWarmer\\AbstractSourceView",
    );
    let factory = Arc::new(ReflectionObjectMapperMetadataFactory::new());
    warm_up(
        &dir,
        &warmer(&dir, &[(source, target), ("A", "B")], factory),
    );

    assert_eq!(None, item(&dir, &class_metadata_key(source, target)));
    assert_eq!(None, item(&dir, &property_names_key(source)));
    assert!(item(&dir, &class_metadata_key("A", "B")).is_some());
}

#[test]
fn testWarmUpWritesNothingWithoutABuildDir() {
    let dir = VarDir::new();
    let factory = Arc::new(ReflectionObjectMapperMetadataFactory::new());
    let warmer = warmer(&dir, &[("A", "B")], factory);

    assert_eq!(
        Vec::<String>::new(),
        warmer.warm_up(&dir.path(), None).unwrap()
    );
    assert!(!PathBuf::from(file(&dir)).exists());
}
