//! Port of Symfony\Component\Validator\Tests\CacheWarmer\ValidatorCacheWarmerTest.php.
//! The fixture classes of `Tests/Fixtures/Validation` are declared in
//! the class table, as PHP's autoloader finds them; `Article` is not
//! (it implements an interface that does not exist, so PHP cannot load
//! it). Each test writes in its own temporary directory.
//!
//! testClassAutoloadExceptionWithUnrelatedException registers an
//! autoloader that declares the class and then throws: Rust has no
//! autoloader, so a class lookup cannot throw.
//!
//! Upstream: symfony/validator Tests/CacheWarmer/ValidatorCacheWarmerTest.php

use std::sync::Once;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::object::ArrayIterator;
use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo};
use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_validator::ValidatorBuilder;
use php2rs_rustfony_validator::cache_warmer::ValidatorCacheWarmer;
use php2rs_rustfony_validator::dependency_injection::validator_services::ValidatorBuilderObject;
use php2rs_rustfony_validator::mapping::MetadataInterface as _;
use php2rs_rustfony_validator::mapping::factory::metadata_cache::ClassMetadataObject;
use php2rs_rustfony_validator::php::attribute::{self, Argument, Attribute, ClassAttributes};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use rstest::{fixture, rstest};
use symfony_cache::null_adapter::NullAdapter;
use symfony_cache::php_array_adapter::PhpArrayAdapter;
use symfony_type_info::class_table;

const VALIDATION: &str = "Symfony\\Component\\Validator\\Tests\\Fixtures\\Validation\\";
const RESOURCES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/validation");
const NOT_BLANK: &str = "Symfony\\Component\\Validator\\Constraints\\NotBlank";
const CLASS_METADATA: &str = "Symfony\\Component\\Validator\\Mapping\\ClassMetadata";

static DECLARED: Once = Once::new();

/// A fixture class with its public properties.
fn declare_class(name: &str, parent: Option<&str>, properties: &[(&str, &str)]) {
    let class = format!("{VALIDATION}{name}");
    let mut info = ClassInfo::new(&class);
    if let Some(parent) = parent {
        info.parents.push(format!("{VALIDATION}{parent}"));
    }
    info.properties = properties
        .iter()
        .map(|(property, declaring)| {
            let mut property = PropertyInfo::new(property);
            property.class = format!("{VALIDATION}{declaring}");
            property
        })
        .collect();
    class_table::declare_class(info);
}

/// The classes of `Tests/Fixtures/Validation` that PHP can load, and
/// their attributes.
fn declare_fixtures() {
    DECLARED.call_once(|| {
        declare_class("Person", None, &[("eyeColor", "Person")]);
        declare_class("Author", None, &[("eyeColor", "Author")]);
        declare_class(
            "Category",
            None,
            &[("id", "Category"), ("name", "Category")],
        );
        declare_class(
            "SubCategory",
            Some("Category"),
            &[
                ("main", "SubCategory"),
                ("id", "Category"),
                ("name", "Category"),
            ],
        );

        let type_string =
            |class: &str| Attribute::new(class).with(Argument::Value(Value::from("string")));
        attribute::declare(
            &format!("{VALIDATION}Category"),
            ClassAttributes {
                properties: vec![(
                    "name".to_owned(),
                    vec![type_string(
                        "Symfony\\Component\\Validator\\Constraints\\Type",
                    )],
                )],
                ..ClassAttributes::default()
            },
        );
        // Missing "use" for Assert\Type is on purpose
        attribute::declare(
            &format!("{VALIDATION}SubCategory"),
            ClassAttributes {
                properties: vec![(
                    "main".to_owned(),
                    vec![type_string(&format!("{VALIDATION}Assert\\Type"))],
                )],
                ..ClassAttributes::default()
            },
        );
    });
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
            "validator-cache-warmer-{}-{}",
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

/// The builder of most tests: the XML and YAML mappings, the method
/// mapping and the attribute mapping.
fn validator_builder() -> ValidatorBuilder {
    let mut validator_builder = ValidatorBuilder::new();
    validator_builder
        .add_xml_mapping(&resource("person.xml"))
        .unwrap();
    validator_builder
        .add_yaml_mapping(&resource("author.yml"))
        .unwrap();
    validator_builder
        .add_method_mapping("loadValidatorMetadata")
        .unwrap();
    validator_builder.enable_attribute_mapping().unwrap();
    validator_builder
}

fn warmer(validator_builder: ValidatorBuilder, file: &str) -> ValidatorCacheWarmer {
    ValidatorCacheWarmer::new(
        ValidatorBuilderObject::value(validator_builder),
        file,
        Value::Null,
    )
}

/// `getArrayPool($file)`.
fn get_array_pool(file: &str) -> PhpArrayAdapter<NullAdapter> {
    PhpArrayAdapter::new(file.as_bytes().to_vec(), NullAdapter)
}

fn is_hit(array_pool: &PhpArrayAdapter<NullAdapter>, key: &str) -> bool {
    array_pool.get_item(key.as_bytes()).unwrap().is_hit()
}

const PERSON: &str = "Symfony.Component.Validator.Tests.Fixtures.Validation.Person";
const AUTHOR: &str = "Symfony.Component.Validator.Tests.Fixtures.Validation.Author";

fn dirname(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(dir, _)| dir)
}

#[rstest]
fn testWarmUp(temp_dir: TempDir) {
    let file = format!("{}/cache-validator.php", temp_dir.path());

    let warmer = warmer(validator_builder(), &file);
    warmer
        .warm_up(dirname(&file), Some(dirname(&file)))
        .unwrap();

    assert!(std::path::Path::new(&file).exists());

    let array_pool = get_array_pool(&file);

    assert!(is_hit(&array_pool, PERSON));
    assert!(is_hit(&array_pool, AUTHOR));
}

#[rstest]
fn testWarmUpAbsoluteFilePath(temp_dir: TempDir) {
    let file = format!("{}/0/cache-validator.php", temp_dir.path());
    std::fs::create_dir_all(dirname(&file)).unwrap();

    let cache_dir = format!("{}/1", temp_dir.path());

    let warmer = warmer(validator_builder(), &file);
    warmer.warm_up(&cache_dir, Some(&cache_dir)).unwrap();

    assert!(std::path::Path::new(&file).exists());
    assert!(!std::path::Path::new(&format!("{cache_dir}/cache-validator.php")).exists());

    let array_pool = get_array_pool(&file);

    assert!(is_hit(&array_pool, PERSON));
    assert!(is_hit(&array_pool, AUTHOR));
}

#[rstest]
fn testWarmUpWithoutBuilDir(temp_dir: TempDir) {
    let file = format!("{}/cache-validator.php", temp_dir.path());

    let warmer = warmer(validator_builder(), &file);
    warmer.warm_up(dirname(&file), None).unwrap();

    assert!(!std::path::Path::new(&file).exists());

    let array_pool = get_array_pool(&file);

    assert!(!is_hit(&array_pool, PERSON));
    assert!(!is_hit(&array_pool, AUTHOR));
}

#[rstest]
fn testWarmUpWithAnnotations(temp_dir: TempDir) {
    let mut validator_builder = ValidatorBuilder::new();
    validator_builder
        .add_yaml_mapping(&resource("categories.yml"))
        .unwrap();
    validator_builder.enable_attribute_mapping().unwrap();

    let file = format!("{}/cache-validator-with-annotations.php", temp_dir.path());

    let warmer = warmer(validator_builder, &file);
    warmer
        .warm_up(dirname(&file), Some(dirname(&file)))
        .unwrap();

    assert!(std::path::Path::new(&file).exists());

    let array_pool = get_array_pool(&file);

    let item = array_pool
        .get_item(b"Symfony.Component.Validator.Tests.Fixtures.Validation.Category")
        .unwrap();
    assert!(item.is_hit());

    let value = item.get();
    let object = value.as_object().expect("an object");
    // assertInstanceOf(ClassMetadata::class, $item->get())
    assert!(
        object.class().eq_ignore_ascii_case(CLASS_METADATA) || object.instance_of(CLASS_METADATA),
        "{}",
        object.class()
    );
}

#[rstest]
fn testWarmUpWithoutLoader(temp_dir: TempDir) {
    let file = format!("{}/cache-validator-without-loaders.php", temp_dir.path());

    let warmer = warmer(ValidatorBuilder::new(), &file);
    warmer
        .warm_up(dirname(&file), Some(dirname(&file)))
        .unwrap();

    assert!(std::path::Path::new(&file).exists());
}

const WARMUP_SUBJECT: &str =
    "Symfony\\Component\\Validator\\Tests\\CacheWarmer\\ValidatorWarmupSubject";

/// `[new \ArrayIterator([ValidatorWarmupSubject::class])]`.
fn warmup_subject() -> Value {
    let mut info = ClassInfo::new(WARMUP_SUBJECT);
    let mut property = PropertyInfo::new("name").typed("string");
    WARMUP_SUBJECT.clone_into(&mut property.class);
    info.properties = vec![property];
    class_table::declare_class(info);
    attribute::declare(
        WARMUP_SUBJECT,
        ClassAttributes {
            properties: vec![("name".to_owned(), vec![Attribute::new(NOT_BLANK)])],
            ..ClassAttributes::default()
        },
    );
    let provider = ArrayIterator::new(php_array![WARMUP_SUBJECT]);
    Value::Array(php_array![Value::new_object(provider)])
}

#[rstest]
fn testWarmUpFromClassProvider(temp_dir: TempDir) {
    let mut validator_builder = ValidatorBuilder::new();
    validator_builder.enable_attribute_mapping().unwrap();

    let file = format!("{}/testWarmUpFromClassProvider", temp_dir.path());

    let warmer = ValidatorCacheWarmer::new(
        ValidatorBuilderObject::value(validator_builder),
        file.as_str(),
        warmup_subject(),
    );
    warmer
        .warm_up(dirname(&file), Some(dirname(&file)))
        .unwrap();

    let item = get_array_pool(&file)
        .get_item(WARMUP_SUBJECT.replace('\\', ".").as_bytes())
        .unwrap();
    assert!(item.is_hit());
    let metadata = ClassMetadataObject::metadata_of(&item.get()).unwrap();
    let name = metadata.get_property_metadata("name")[0];
    assert_eq!(NOT_BLANK, name.get_constraints()[0].class());
}

/// Test that the cache warming process is not broken if a class loader
/// throws an exception (on class / file not found for example).
#[rstest]
fn testClassAutoloadException(temp_dir: TempDir) {
    let mapped_class = "AClassThatDoesNotExist_FWB_CacheWarmer_ValidatorCacheWarmerTest";
    assert!(!class_table::exists(mapped_class));

    let file = format!("{}/testClassAutoloadException", temp_dir.path());

    let mut validator_builder = ValidatorBuilder::new();
    validator_builder
        .add_yaml_mapping(&resource("does_not_exist.yaml"))
        .unwrap();
    let warmer = warmer(validator_builder, &file);

    warmer
        .warm_up(dirname(&file), Some(dirname(&file)))
        .unwrap();

    assert!(std::path::Path::new(&file).exists());
}
