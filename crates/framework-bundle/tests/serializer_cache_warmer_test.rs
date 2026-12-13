//! Port of Symfony\Bundle\FrameworkBundle\Tests\CacheWarmer\SerializerCacheWarmerTest.php.
//! The fixture classes of `Tests/Fixtures/Serialization` are declared in
//! the class table, as PHP's autoloader finds them; the mapping files are
//! upstream's. Each test writes in its own temporary directory.
//!
//! testClassAutoloadExceptionWithUnrelatedException registers an
//! autoloader that declares the class and then throws: Rust has no
//! autoloader, so a class lookup cannot throw.
//!
//! Upstream: symfony/framework-bundle Tests/CacheWarmer/SerializerCacheWarmerTest.php

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::reflection::{ClassInfo, PropertyInfo};
use php_value::{PhpArray, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use rstest::{fixture, rstest};
use symfony_cache::null_adapter::NullAdapter;
use symfony_cache::php_array_adapter::PhpArrayAdapter;
use symfony_framework_bundle::cache_warmer::SerializerCacheWarmer;
use symfony_serializer::dependency_injection::service_objects::Shared;
use symfony_serializer::mapping::loader::{
    LoaderChain, LoaderInterface, XmlFileLoader, YamlFileLoader,
};
use symfony_type_info::class_table;

const SERIALIZATION: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Serialization\\";
/// Upstream's `Tests/Fixtures/Serialization/Resources`.
const RESOURCES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../upstream/symfony/framework-bundle/Tests/Fixtures/Serialization/Resources"
);
const LOADER_TYPES: &[&str] = &["Symfony\\Component\\Serializer\\Mapping\\Loader\\LoaderInterface"];

const PERSON: &str = "Symfony_Bundle_FrameworkBundle_Tests_Fixtures_Serialization_Person";
const AUTHOR: &str = "Symfony_Bundle_FrameworkBundle_Tests_Fixtures_Serialization_Author";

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
    format!("{RESOURCES}/{name}")
}

fn xml_loader(name: &str) -> Arc<dyn LoaderInterface> {
    Arc::new(XmlFileLoader::new(resource(name)).unwrap())
}

fn yaml_loader(name: &str) -> Arc<dyn LoaderInterface> {
    Arc::new(YamlFileLoader::new(resource(name)).unwrap())
}

/// `$loaders`, as the PHP array of loader objects.
fn loaders(loaders: Vec<Arc<dyn LoaderInterface>>) -> Value {
    Value::Array(PhpArray::list(
        loaders
            .into_iter()
            .map(|loader| Shared::value(LOADER_TYPES, loader)),
    ))
}

/// The loaders of `loaderProvider()`.
#[derive(Debug, Clone, Copy)]
enum Loaders {
    Chain,
    List,
}

impl Loaders {
    fn value(self) -> Value {
        let person = xml_loader("person.xml");
        let author = yaml_loader("author.yml");
        match self {
            Self::Chain => loaders(vec![Arc::new(LoaderChain::new(vec![person, author]))]),
            Self::List => loaders(vec![person, author]),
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

    let warmer = SerializerCacheWarmer::new(loaders.value(), file.clone());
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

    let warmer = SerializerCacheWarmer::new(loaders.value(), file.clone());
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

    let warmer = SerializerCacheWarmer::new(loaders.value(), file.clone());
    warmer.warm_up(dirname(&file), None).unwrap();

    assert!(!Path::new(&file).exists());

    let array_pool = get_array_pool(&file);

    assert!(!is_hit(&array_pool, PERSON));
    assert!(!is_hit(&array_pool, AUTHOR));
}

#[rstest]
fn testWarmUpWithoutLoader(temp_dir: TempDir) {
    let file = format!("{}/cache-serializer-without-loader.php", temp_dir.path());

    let warmer = SerializerCacheWarmer::new(loaders(Vec::new()), file.clone());
    warmer
        .warm_up(dirname(&file), Some(dirname(&file)))
        .unwrap();

    assert!(Path::new(&file).exists());
}

/// Test that the cache warming process is not broken if a class loader
/// throws an exception (on class / file not found for example).
#[rstest]
fn testClassAutoloadException(temp_dir: TempDir) {
    let mapped_class = "AClassThatDoesNotExist_FWB_CacheWarmer_SerializerCacheWarmerTest";
    assert!(!class_table::exists(mapped_class));

    let file = format!("{}/testClassAutoloadException", temp_dir.path());

    let warmer = SerializerCacheWarmer::new(
        loaders(vec![yaml_loader("does_not_exist.yaml")]),
        file.clone(),
    );

    warmer
        .warm_up(dirname(&file), Some(dirname(&file)))
        .unwrap();

    assert!(Path::new(&file).exists());
}
