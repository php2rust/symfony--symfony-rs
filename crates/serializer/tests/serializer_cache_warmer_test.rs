//! Port of `Tests/CacheWarmer/SerializerCacheWarmerTest.php`.
//! The fixture classes of `Tests/Fixtures/Serialization` are declared in
//! the class table, as PHP's autoloader finds them; the mapping files are
//! upstream's. Each test writes in its own temporary directory.
//!
//! testClassAutoloadExceptionWithUnrelatedException registers an
//! autoloader that declares the class and then throws: Rust has no
//! autoloader, so a class lookup cannot throw.
//!
//! Upstream: symfony/serializer Tests/CacheWarmer/SerializerCacheWarmerTest.php

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::object::ArrayIterator;
use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo};
use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_serializer::cache_warmer::SerializerCacheWarmer;
use php2rs_rustfony_serializer::mapping::loader::{
    AttributeLoader, LoaderChain, LoaderInterface, XmlFileLoader, YamlFileLoader,
};
use php2rs_rustfony_serializer::mapping::serialization::class_metadata_of;
use php2rs_rustfony_serializer::php::attribute::{self, Attribute, ClassAttributes};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use rstest::{fixture, rstest};
use symfony_cache::array_adapter::ArrayAdapter;
use symfony_cache::null_adapter::NullAdapter;
use symfony_cache::php_array_adapter::PhpArrayAdapter;
use symfony_type_info::class_table;

use crate::declared::upstream_tests;

const SERIALIZATION: &str = "Symfony\\Component\\Serializer\\Tests\\Fixtures\\Serialization\\";

const WARMUP_SUBJECT: &str =
    "Symfony\\Component\\Serializer\\Tests\\CacheWarmer\\SerializerWarmupSubject";

const PERSON: &str = "Symfony_Component_Serializer_Tests_Fixtures_Serialization_Person";
const AUTHOR: &str = "Symfony_Component_Serializer_Tests_Fixtures_Serialization_Author";

/// `Person` and `Author`, each with its `$eyeColor`.
fn declare_fixtures() {
    for name in ["Person", "Author"] {
        let class = format!("{SERIALIZATION}{name}");
        let mut info = ClassInfo::new(&class);
        let mut property = PropertyInfo::new("eyeColor");
        property.class.clone_from(&class);
        info.properties = vec![property];
        class_table::declare_class(info);
    }
}

/// `sys_get_temp_dir()`, one directory per test.
struct TempDir(String);

impl TempDir {
    fn path(&self) -> &str {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[fixture]
fn temp_dir() -> TempDir {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    declare_fixtures();
    let dir = std::env::temp_dir()
        .join(format!(
            "serializer-cache-warmer-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ))
        .to_string_lossy()
        .into_owned();
    std::fs::create_dir_all(&dir).unwrap();
    TempDir(dir)
}

fn resource(name: &str) -> String {
    upstream_tests()
        .join("Fixtures/Serialization/Resources")
        .join(name)
        .to_string_lossy()
        .into_owned()
}

fn xml_loader(name: &str) -> Arc<dyn LoaderInterface> {
    Arc::new(XmlFileLoader::new(resource(name)).unwrap())
}

fn yaml_loader(name: &str) -> Arc<dyn LoaderInterface> {
    Arc::new(YamlFileLoader::new(resource(name)).unwrap())
}

/// The loaders of `loaderProvider()`.
#[derive(Debug, Clone, Copy)]
enum Loaders {
    Chain,
    List,
}

impl Loaders {
    fn value(self) -> Vec<Arc<dyn LoaderInterface>> {
        let person = xml_loader("person.xml");
        let author = yaml_loader("author.yml");
        match self {
            Self::Chain => vec![Arc::new(LoaderChain::new(vec![person, author]))],
            Self::List => vec![person, author],
        }
    }
}

/// `getArrayPool($file)`.
fn get_array_pool(file: &str) -> PhpArrayAdapter<NullAdapter> {
    PhpArrayAdapter::new(file.as_bytes().to_vec(), NullAdapter)
}

fn is_hit(array_pool: &PhpArrayAdapter<NullAdapter>, key: &str) -> bool {
    array_pool.get_item(key.as_bytes()).unwrap().is_hit()
}

fn dirname(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(dir, _)| dir)
}

#[rstest]
fn testWarmUp(temp_dir: TempDir, #[values(Loaders::Chain, Loaders::List)] loaders: Loaders) {
    let file = format!("{}/cache-serializer.php", temp_dir.path());

    let warmer = SerializerCacheWarmer::new(loaders.value(), file.clone(), Value::Null, None);
    warmer
        .warm_up(dirname(&file), Some(dirname(&file)))
        .unwrap();

    assert!(Path::new(&file).exists());

    let array_pool = get_array_pool(&file);

    assert!(is_hit(&array_pool, PERSON));
    assert!(is_hit(&array_pool, AUTHOR));
}

#[rstest]
fn testWarmUpAbsoluteFilePath(
    temp_dir: TempDir,
    #[values(Loaders::Chain, Loaders::List)] loaders: Loaders,
) {
    let file = format!("{}/0/cache-serializer.php", temp_dir.path());
    std::fs::create_dir_all(dirname(&file)).unwrap();

    let cache_dir = format!("{}/1", temp_dir.path());

    let warmer = SerializerCacheWarmer::new(loaders.value(), file.clone(), Value::Null, None);
    warmer.warm_up(&cache_dir, Some(&cache_dir)).unwrap();

    assert!(Path::new(&file).exists());
    assert!(!Path::new(&format!("{cache_dir}/cache-serializer.php")).exists());

    let array_pool = get_array_pool(&file);

    assert!(is_hit(&array_pool, PERSON));
    assert!(is_hit(&array_pool, AUTHOR));
}

#[rstest]
fn testWarmUpWithoutBuildDir(
    temp_dir: TempDir,
    #[values(Loaders::Chain, Loaders::List)] loaders: Loaders,
) {
    let file = format!("{}/cache-serializer.php", temp_dir.path());

    let warmer = SerializerCacheWarmer::new(loaders.value(), file.clone(), Value::Null, None);
    warmer.warm_up(dirname(&file), None).unwrap();

    assert!(!Path::new(&file).exists());

    let array_pool = get_array_pool(&file);

    assert!(!is_hit(&array_pool, PERSON));
    assert!(!is_hit(&array_pool, AUTHOR));
}

#[rstest]
fn testWarmUpWithoutLoader(temp_dir: TempDir) {
    let file = format!("{}/cache-serializer-without-loader.php", temp_dir.path());

    let warmer = SerializerCacheWarmer::new(Vec::new(), file.clone(), Value::Null, None);
    warmer
        .warm_up(dirname(&file), Some(dirname(&file)))
        .unwrap();

    assert!(Path::new(&file).exists());
}

/// `[new \ArrayIterator([SerializerWarmupSubject::class])]`, with the class
/// declared: `#[Groups(['api'])] public string $name`.
fn warmup_subject() -> Value {
    let mut info = ClassInfo::new(WARMUP_SUBJECT);
    let mut property = PropertyInfo::new("name").typed("string");
    WARMUP_SUBJECT.clone_into(&mut property.class);
    info.properties = vec![property];
    class_table::declare_class(info);
    attribute::declare(
        WARMUP_SUBJECT,
        ClassAttributes {
            properties: vec![(
                "name".to_owned(),
                vec![Attribute::new(
                    "Symfony\\Component\\Serializer\\Attribute\\Groups",
                    php_array![php_array!["api"]],
                )],
            )],
            ..ClassAttributes::default()
        },
    );
    let provider = ArrayIterator::new(php_array![WARMUP_SUBJECT]);
    Value::Array(php_array![Value::new_object(provider)])
}

/// `strtr(SerializerWarmupSubject::class, '\\', '_')`.
fn subject_key() -> String {
    WARMUP_SUBJECT.replace('\\', "_")
}

#[rstest]
fn testWarmUpFromClassProvider(temp_dir: TempDir) {
    let file = format!("{}/testWarmUpFromClassProvider", temp_dir.path());

    let warmer = SerializerCacheWarmer::new(
        vec![Arc::new(AttributeLoader::default())],
        file.clone(),
        warmup_subject(),
        None,
    );
    warmer
        .warm_up(dirname(&file), Some(dirname(&file)))
        .unwrap();

    let item = get_array_pool(&file)
        .get_item(subject_key().as_bytes())
        .unwrap();
    assert!(item.is_hit());
    let metadata = class_metadata_of(&item.get()).unwrap();
    let name = metadata.attribute("name").unwrap();
    assert_eq!(["api"], name.get_groups());
}

#[rstest]
fn testWarmUpRemovesFallbackCopies(temp_dir: TempDir) {
    let file = format!("{}/testWarmUpRemovesFallbackCopies", temp_dir.path());

    let fallback = ArrayAdapter::new();
    let key = subject_key();
    for (key, value) in [(key.as_str(), "stale"), ("other", "keep")] {
        let mut item = fallback.get_item(key.as_bytes()).unwrap();
        item.set(Value::from(value));
        assert!(fallback.save(&item));
    }

    let warmer = SerializerCacheWarmer::new(
        vec![Arc::new(AttributeLoader::default())],
        file.clone(),
        warmup_subject(),
        Some(Arc::new(fallback.clone())),
    );
    warmer
        .warm_up(dirname(&file), Some(dirname(&file)))
        .unwrap();

    assert!(!fallback.has_item(key.as_bytes()).unwrap());
    assert_eq!(
        Value::from("keep"),
        fallback.get_item(b"other").unwrap().get()
    );
    assert!(is_hit(&get_array_pool(&file), &key));
}

/// Test that the cache warming process is not broken if a class loader
/// throws an exception (on class / file not found for example).
#[rstest]
fn testClassAutoloadException(temp_dir: TempDir) {
    let mapped_class = "AClassThatDoesNotExist_FWB_CacheWarmer_SerializerCacheWarmerTest";
    assert!(!class_table::exists(mapped_class));

    let file = format!("{}/testClassAutoloadException", temp_dir.path());

    let warmer = SerializerCacheWarmer::new(
        vec![yaml_loader("does_not_exist.yaml")],
        file.clone(),
        Value::Null,
        None,
    );

    warmer
        .warm_up(dirname(&file), Some(dirname(&file)))
        .unwrap();

    assert!(Path::new(&file).exists());
}
