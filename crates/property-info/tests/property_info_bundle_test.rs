//! Port of PropertyInfoBundleTest.php.
//!
//! Upstream: symfony/property-info Tests/PropertyInfoBundleTest.php

use std::path::Path;
use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo};
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_property_info::bundle::PropertyInfoBundle;
use php2rs_rustfony_property_info::dependency_injection::extractor_objects::{
    PROPERTY_INFO_CACHE_EXTRACTOR, PROPERTY_INFO_EXTRACTOR, PropertyInfoExtractorObject,
    PropertyInfoService,
};
use php2rs_rustfony_property_info::dependency_injection::extractor_service::ExtractorService;
use php2rs_rustfony_property_info::dependency_injection::register_classes;
use php2rs_rustfony_property_info::{Context, PropertyListExtractor};
use symfony_bundle_test::{TestKernel, get, load, public_aliases, registry, try_get};
use symfony_cache::ArrayAdapter;
use symfony_cache::array_adapter::ArrayAdapterObject;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::bundle_support::service::add_class;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::kernel::{AbstractKernel, KernelInterface as _};
use symfony_type_info::bundle::TypeInfoBundle;
use symfony_type_info::{Exception, Type, class_table};

use crate::common::{declare_fixtures, fixture};

const SUBJECT: &str = "Symfony\\Component\\PropertyInfo\\Tests\\PropertyInfoBundleSubject";
const LIST_EXTRACTOR: &str =
    "Symfony\\Component\\PropertyInfo\\Tests\\PropertyInfoBundleListExtractor";
const LIST_EXTRACTOR_INTERFACE: &str =
    "Symfony\\Component\\PropertyInfo\\PropertyListExtractorInterface";
const WARMUP_SUBJECT: &str = "Symfony\\Component\\PropertyInfo\\Tests\\PropertyInfoWarmupSubject";
const WARMUP_PROVIDER: &str = "Symfony\\Component\\PropertyInfo\\Tests\\PropertyInfoWarmupProvider";

type Kernel = Arc<AbstractKernel<TestKernel>>;

/// `PropertyInfoBundleListExtractor`.
#[derive(Debug)]
struct ListExtractor;

impl PropertyListExtractor for ListExtractor {
    fn get_properties(
        &self,
        class: &str,
        _context: &Context,
    ) -> Result<Option<Vec<String>>, Exception> {
        Ok((class == SUBJECT).then(|| vec!["foo".to_owned(), "bar".to_owned()]))
    }
}

fn classes(registry: &mut ClassRegistry) {
    static DECLARED: Once = Once::new();
    DECLARED.call_once(|| {
        for (class, property) in [(SUBJECT, "foo"), (WARMUP_SUBJECT, "bar")] {
            let property = PropertyInfo::new(property).typed("string");
            class_table::declare_class(ClassInfo::new(class).property(property));
        }
    });
    symfony_cache::dependency_injection::register_classes(registry);
    symfony_type_info::services::register_classes(registry);
    register_classes(registry);
    for class in [
        "PHPStan\\PhpDocParser\\Parser\\PhpDocParser",
        "phpDocumentor\\Reflection\\Types\\ContextFactory",
    ] {
        registry.add_class(ClassMetadata::class(class));
    }
    add_class(
        registry,
        LIST_EXTRACTOR,
        &[LIST_EXTRACTOR_INTERFACE],
        |_| {
            Ok(ExtractorService {
                class: LIST_EXTRACTOR.to_owned(),
                list: Some(Arc::new(ListExtractor)),
                ..ExtractorService::default()
            }
            .into_value())
        },
    );
    add_class(registry, WARMUP_PROVIDER, &["IteratorAggregate"], |_| {
        // `yield PropertyInfoWarmupSubject::class`
        Ok(Value::new_object(
            php2rs_compatibility_tools::value::object::ArrayObject::new(PhpArray::list([
                Value::from(WARMUP_SUBJECT),
            ])),
        ))
    });
}

/// A booted `TestPropertyInfoKernel`.
fn boot(with_cache_system: bool, type_info_aliases: Option<PhpArray>) -> Kernel {
    let with_type_info = type_info_aliases.is_some();
    TestKernel::new(
        "Symfony\\Component\\PropertyInfo\\Tests\\TestPropertyInfoKernel",
        &registry(classes),
        move || {
            let mut bundles = vec![Arc::new(PropertyInfoBundle::bundle()) as _];
            if with_type_info {
                bundles.push(Arc::new(TypeInfoBundle::bundle()) as _);
            }
            bundles
        },
    )
    .without_debug()
    .with_configuration(move |container| {
        if let Some(aliases) = type_info_aliases.clone() {
            container.extension("type_info", php_array!["aliases" => aliases], false)?;
        }
        let services = container.services()?;
        let _ = services
            .set(Some(LIST_EXTRACTOR), None)?
            .autoconfigure(true)?;
        public_aliases(container, &[("test.property_info", "property_info")])?;
        if with_cache_system {
            let services = container.services()?;
            services.set(Some("cache.system"), Some(ArrayAdapter::CLASS))?;
            services
                .set(Some(WARMUP_PROVIDER), None)?
                .tag("property_info.warmup_class_provider", PhpArray::new())?;
            public_aliases(
                container,
                &[
                    ("test.cache", "cache.property_info"),
                    ("test.cache_warmer", "property_info.cache_warmer"),
                ],
            )?;
        }
        Ok(())
    })
    .with_build(|container| {
        container.add_compiler_pass(
            symfony_dependency_injection::compiler::Pass::new(SubjectClassPass),
            symfony_dependency_injection::compiler::PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
    })
    .boot()
}

/// The compiler pass of the test kernel.
#[derive(Debug)]
struct SubjectClassPass;

impl symfony_dependency_injection::compiler::CompilerPassInterface for SubjectClassPass {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface@anonymous"
    }

    fn process(
        &mut self,
        container: &mut ContainerBuilder,
    ) -> symfony_dependency_injection::Result<()> {
        if container.has_definition("property_info.cache_warmer") {
            container
                .get_definition("property_info.cache_warmer")?
                .replace_argument(1, php_array![SUBJECT])?;
        }
        Ok(())
    }
}

/// `$container->get('test.property_info')`, an instance of `$class`.
#[track_caller]
fn property_info(kernel: &Kernel, class: &str) -> Arc<dyn PropertyInfoService> {
    let service = get(kernel, "test.property_info");
    assert_eq!(class, service.debug_type());
    PropertyInfoExtractorObject::of(&service).unwrap()
}

#[track_caller]
fn assert_type(expected: &Type, info: &Arc<dyn PropertyInfoService>, class: &str, property: &str) {
    let ty = info.get_type(class, property, &Context::default()).unwrap();
    assert_eq!(Some(expected), ty.as_ref());
}

/// `$container->get('test.cache_warmer')->warmUp(...)`.
fn warm_up(kernel: &Kernel) -> String {
    let warmer = get(kernel, "test.cache_warmer");
    let build_dir = kernel.get_build_dir();
    let directories = [
        Value::from(kernel.get_cache_dir()),
        Value::from(build_dir.clone()),
    ];
    let warmer = warmer.as_object().unwrap();
    warmer.call_method("warmUp", &directories).unwrap().unwrap();
    build_dir
}

/// `$this->assertSame([], $container->get('test.cache')->getValues())`.
#[track_caller]
fn assert_cache_is_empty(kernel: &Kernel) {
    let pool = ArrayAdapterObject::adapter(&get(kernel, "test.cache")).unwrap();
    let keys: Vec<_> = pool.get_values(false).into_iter().map(|(k, _)| k).collect();
    assert_eq!(Vec::<Vec<u8>>::new(), keys);
}

#[test]
fn testTheExtractorIsRegisteredWithoutAnyCachePool() {
    let kernel = boot(false, None);

    try_get(&kernel, "cache.property_info").unwrap_err();
    let info = property_info(&kernel, PROPERTY_INFO_EXTRACTOR);
    assert_type(&Type::string(), &info, SUBJECT, "foo");
}

#[test]
fn testTheCachePoolIsRegisteredAlongsideTheSystemPool() {
    let kernel = boot(true, None);

    get(&kernel, "test.cache");
    let info = property_info(&kernel, PROPERTY_INFO_CACHE_EXTRACTOR);
    assert_type(&Type::string(), &info, SUBJECT, "foo");
}

#[test]
fn testThePropertyInfoOfTheGivenClassesIsReadFromTheBuild() {
    let kernel = boot(true, None);
    let build_dir = warm_up(&kernel);

    assert!(Path::new(&build_dir).join("property_info.php").exists());
    let info = property_info(&kernel, PROPERTY_INFO_CACHE_EXTRACTOR);
    assert_type(&Type::string(), &info, SUBJECT, "foo");
    assert_cache_is_empty(&kernel);
}

#[test]
fn testTaggedClassProviderWarmsAdditionalClasses() {
    let kernel = boot(true, None);
    warm_up(&kernel);

    let info = property_info(&kernel, PROPERTY_INFO_CACHE_EXTRACTOR);
    assert_eq!(
        Some(vec!["bar".to_owned()]),
        info.get_properties(WARMUP_SUBJECT, &Context::default())
            .unwrap()
    );
    assert_type(&Type::string(), &info, WARMUP_SUBJECT, "bar");
    assert_cache_is_empty(&kernel);
}

#[test]
fn testTaggedExtractorsAreCollectedThroughAutoconfiguration() {
    let kernel = boot(false, None);

    assert_eq!(
        Some(vec!["foo".to_owned(), "bar".to_owned()]),
        property_info(&kernel, PROPERTY_INFO_EXTRACTOR)
            .get_properties(SUBJECT, &Context::default())
            .unwrap()
    );
}

#[test]
fn testTheTypeAliasesOfTypeInfoAreResolved() {
    declare_fixtures();
    let kernel = boot(false, Some(php_array!["Email" => "non-empty-string"]));

    let info = property_info(&kernel, PROPERTY_INFO_EXTRACTOR);
    let class = fixture("TypeAliasDummy");
    assert_type(&Type::string(), &info, &class, "email");
    let emails = Type::list(Some(Type::string())).unwrap();
    assert_type(&emails, &info, &class, "emails");
}

#[test]
fn testNothingIsRegisteredWhenDisabled() {
    let configs = [Value::Array(php_array!["enabled" => false])];
    let container = load(
        &PropertyInfoBundle::bundle(),
        &configs,
        ContainerBuilder::new(),
    )
    .unwrap();

    for id in [
        "property_info",
        "property_info.reflection_extractor",
        "cache.property_info",
    ] {
        assert!(!container.has_definition(id), "{id}");
    }
}
