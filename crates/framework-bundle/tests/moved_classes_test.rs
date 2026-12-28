//! Port of Symfony\Bundle\FrameworkBundle\Tests\MovedClassesTest.php.
//!
//! The classes are those of two recorded installs (`functional_app`), and
//! the old names are aliases in their class registry. Loading an old name
//! first is `trigger_class_deprecation()`. A service's class is looked up
//! in the registry of its container, as `is_a()` does with the classes
//! PHP loaded. No container is dumped here, so the injected loader comes
//! from the compiled container itself.
//!
//! Upstream: symfony/framework-bundle Tests/MovedClassesTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_framework_bundle::FrameworkBundle;
use php2rs_rustfony_framework_bundle::dependency_injection::configuration::Platform;
use php2rs_rustfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use php2rs_rustfony_framework_bundle::moved_classes::{
    register_aliases, trigger_class_deprecation,
};
use php2rs_rustfony_framework_bundle::test::TestContainer;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::InvalidBehavior;
use symfony_dependency_injection::bundle_support::service::typed_argument;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{
    AbstractKernel, BundleClasses, BundleInterface, KernelInterface as _,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{SharedContainer, shared};
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_dotenv::Globals;
use symfony_event_dispatcher::dependency_injection::declare_subscriber;
use symfony_http_kernel::disallow_robots_indexing_listener::DisallowRobotsIndexingListener;
use symfony_http_kernel::kernel::Kernel;
use symfony_routing::bundle::RouterBundle;
use symfony_routing::loader::configurator::RoutingConfigurator;

use crate::functional_app::recorded_kernel_parts;
use crate::micro_kernel_trait::TempDir;

const ATTRIBUTE_LOADER: &str =
    "Symfony\\Component\\Routing\\Loader\\AttributeRouteControllerLoader";
const LEGACY_ATTRIBUTE_LOADER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Routing\\AttributeRouteControllerLoader";
const CONSUMER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\LegacyAttributeLoaderConsumer";

/// The classes of the installs, the bundles and the platform; `None`, with
/// a note, without `upstream/`.
fn parts() -> Option<(ClassRegistry, BundleClasses, Platform)> {
    let (Some((cache, ..)), Some((mut classes, bundle_classes, platform))) = (
        recorded_kernel_parts("CachePoolClear"),
        recorded_kernel_parts("BundlePaths"),
    ) else {
        eprintln!("skipped: upstream/ is not fetched");
        return None;
    };
    let warmer = cache
        .class("Symfony\\Component\\Cache\\CacheWarmer\\CachePoolClearerCacheWarmer")
        .expect("CachePoolClearerCacheWarmer");
    classes.add_class((*warmer).clone());
    register_aliases(&mut classes);
    Some((classes, bundle_classes, platform))
}

/// The parent of the warmers that write a PHP file.
const ABSTRACT_WARMER: &str = "Symfony\\Component\\Cache\\CacheWarmer\\AbstractPhpFileCacheWarmer";

/// `provideMovedClasses()`: the old name in `Symfony\Bundle\FrameworkBundle`
/// and the class in `Symfony\Component`.
const MOVED_CLASSES: [(&str, &str); 16] = [
    (
        "Routing\\AttributeRouteControllerLoader",
        "Routing\\Loader\\AttributeRouteControllerLoader",
    ),
    ("Routing\\Router", "Routing\\DependencyInjection\\Router"),
    (
        "Routing\\DelegatingLoader",
        "Routing\\Loader\\DelegatingLoader",
    ),
    (
        "CacheWarmer\\RouterCacheWarmer",
        "Routing\\CacheWarmer\\RouterCacheWarmer",
    ),
    (
        "Controller\\RedirectController",
        "Routing\\Controller\\RedirectController",
    ),
    (
        "Command\\RouterMatchCommand",
        "Routing\\Command\\RouterMatchCommand",
    ),
    (
        "Translation\\Translator",
        "Translation\\DependencyInjection\\Translator",
    ),
    (
        "CacheWarmer\\TranslationsCacheWarmer",
        "Translation\\CacheWarmer\\TranslationsCacheWarmer",
    ),
    (
        "Command\\CachePoolDeleteCommand",
        "Cache\\Command\\CachePoolDeleteCommand",
    ),
    (
        "Command\\CachePoolInvalidateTagsCommand",
        "Cache\\Command\\CachePoolInvalidateTagsCommand",
    ),
    (
        "Command\\CachePoolListCommand",
        "Cache\\Command\\CachePoolListCommand",
    ),
    (
        "Command\\CachePoolPruneCommand",
        "Cache\\Command\\CachePoolPruneCommand",
    ),
    (
        "CacheWarmer\\AbstractPhpFileCacheWarmer",
        "Cache\\CacheWarmer\\AbstractPhpFileCacheWarmer",
    ),
    (
        "CacheWarmer\\CachePoolClearerCacheWarmer",
        "Cache\\CacheWarmer\\CachePoolClearerCacheWarmer",
    ),
    (
        "CacheWarmer\\SerializerCacheWarmer",
        "Serializer\\CacheWarmer\\SerializerCacheWarmer",
    ),
    (
        "CacheWarmer\\ValidatorCacheWarmer",
        "Validator\\CacheWarmer\\ValidatorCacheWarmer",
    ),
];

#[test]
fn testMovedClassesSatisfyLegacyTypes() {
    let Some((classes, ..)) = parts() else {
        return;
    };

    for (legacy_class, class) in MOVED_CLASSES {
        assert!(
            classes.is_a(
                &format!("Symfony\\Component\\{class}"),
                &format!("Symfony\\Bundle\\FrameworkBundle\\{legacy_class}")
            ),
            "{class}"
        );
    }
}

#[test]
fn testLoadingTheLegacyNameFirstTriggersADeprecation() {
    let mut classes = php2rs_rustfony_framework_bundle::run_time_classes();
    register_aliases(&mut classes);
    for (legacy_class, class) in MOVED_CLASSES {
        let replacement = match legacy_class {
            "Controller\\RedirectController" => {
                "the \"redirect_to_route\" or \"redirect_to\" routing option".to_owned()
            }
            _ => format!("\"Symfony\\Component\\{class}\""),
        };
        let legacy_class = format!("Symfony\\Bundle\\FrameworkBundle\\{legacy_class}");

        let ((), deprecations) =
            symfony_deprecation_contracts::collect(|| trigger_class_deprecation(&legacy_class));

        assert_eq!(
            vec![format!(
                "Since symfony/framework-bundle 8.2: The \"{legacy_class}\" class is deprecated, use {replacement} instead."
            )],
            deprecations
                .iter()
                .map(|d| String::from_utf8_lossy(&d.message).into_owned())
                .collect::<Vec<_>>()
        );
        let class = format!("Symfony\\Component\\{class}");
        if classes.class(&class).is_some() {
            assert_eq!(class, classes.class(&legacy_class).expect("the class").name);
        } else {
            // nothing creates this class in a container
            assert_eq!(ABSTRACT_WARMER, class);
        }
    }
}

/// `class LegacyAttributeLoaderConsumer`, whose constructor takes a
/// `LegacyAttributeRouteControllerLoader $loader`.
fn consumer(classes: &ClassRegistry) -> ClassMetadata {
    let known = classes.clone();
    ClassMetadata::class(CONSUMER).with_constructor(move |arguments| {
        let loader = typed_argument(
            arguments,
            CONSUMER,
            (0, "loader"),
            LEGACY_ATTRIBUTE_LOADER,
            |loader| {
                known
                    .is_a(&loader.debug_type(), LEGACY_ATTRIBUTE_LOADER)
                    .then(|| loader.clone())
            },
        )?;
        Ok(ServiceObject::new(CONSUMER)
            .with_property("loader", loader)
            .into_value())
    })
}

#[test]
fn testTheMovedLoaderCanBeInjectedFromADumpedContainer() {
    let Some((mut classes, ..)) = parts() else {
        return;
    };
    classes.adopt_implementations(&php2rs_rustfony_framework_bundle::run_time_classes());
    classes.add_class(consumer(&classes));
    let classes = Arc::new(classes);
    let services = symfony_bundle_test::load(
        &RouterBundle::bundle(),
        &[Value::Array(php_array!["resource" => "."])],
        symfony_bundle_test::container(
            &classes,
            &php_array![
                "kernel.debug" => false,
                "kernel.environment" => "test",
                "kernel.build_dir" => "/build",
                "kernel.cache_dir" => "/cache",
                "kernel.project_dir" => "/project",
            ],
        )
        .expect("a container"),
    )
    .expect("routing.php");

    let mut container = ContainerBuilder::default();
    container.set_class_registry(classes);
    container
        .set_parameter("kernel.environment", "test")
        .expect("setParameter");
    container
        .set_definition(
            "routing.loader.attribute",
            services
                .get_definition("routing.loader.attribute")
                .expect("routing.loader.attribute"),
        )
        .expect("setDefinition");
    container
        .register(CONSUMER, Some(CONSUMER))
        .expect("register")
        .set_arguments(php_array![Reference::new("routing.loader.attribute")])
        .set_public(true);
    container.compile(false).expect("compile");

    let container = shared(container);
    symfony_dependency_injection::loader::lock(&container).set_shared(Arc::downgrade(&container));
    let consumer = symfony_dependency_injection::loader::lock(&container)
        .get(CONSUMER, InvalidBehavior::Exception)
        .expect("get")
        .expect("the consumer");
    let consumer = consumer
        .as_object()
        .and_then(|object| object.downcast_ref::<ServiceObject>())
        .expect("the consumer");

    assert_eq!(
        ATTRIBUTE_LOADER,
        consumer.property("loader").expect("$loader").debug_type()
    );
}

/// `MovedClassesKernel::class`.
const MOVED_CLASSES_KERNEL: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\MovedClassesKernel";

/// `class MovedClassesKernel extends Kernel`.
struct MovedClassesKernel {
    cache_dir: String,
    classes: Arc<ClassRegistry>,
    bundle_classes: BundleClasses,
    platform: Platform,
}

impl MicroKernelSubclass for MovedClassesKernel {
    fn class(&self) -> &'static str {
        MOVED_CLASSES_KERNEL
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![Arc::new(FrameworkBundle::new(self.platform.clone()))])
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.cache_dir.clone())
    }

    fn get_cache_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.cache_dir.clone())
    }

    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(self.cache_dir.clone()))
    }

    fn configure_container(
        &self,
        _kernel: &MicroAppKernel<Self>,
        container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        container.extension(
            "framework",
            php_array![
                "secret" => "$ecret",
                "test" => true,
                "http_method_override" => false,
                "handle_all_throwables" => true,
                "serializer" => php_array!["enabled" => true],
                "translator" => php_array!["enabled" => true],
                "validation" => php_array!["enabled" => true],
            ],
            false,
        )?;
        container
            .services()?
            .set(Some("logger"), Some("Psr\\Log\\NullLogger"))?;
        Ok(())
    }

    fn configure_routes(
        &self,
        _kernel: &MicroAppKernel<Self>,
        _routes: &RoutingConfigurator,
    ) -> std::result::Result<(), symfony_config::Error> {
        Ok(())
    }

    fn bundle_classes(&self) -> BundleClasses {
        self.bundle_classes.clone()
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, kept in its order"
)]
fn testAnAppGetsTheMovedServicesAsInstancesOfTheirLegacyTypes() {
    let Some((mut classes, bundle_classes, platform)) = parts() else {
        return;
    };
    classes.add_class(
        ClassMetadata::class(MOVED_CLASSES_KERNEL)
            .with_interfaces(&["Symfony\\Component\\HttpKernel\\KernelInterface"]),
    );
    // PHP loads these classes in a kernel with debug
    let run_time_classes = php2rs_rustfony_framework_bundle::run_time_classes();
    for class in [
        "HttpKernel\\CacheClearer\\Psr6CacheClearer",
        "DependencyInjection\\ParameterBag\\ContainerBag",
        "Config\\Loader\\LoaderResolver",
        "Routing\\Loader\\DelegatingLoader",
        "Routing\\Loader\\XmlFileLoader",
        "Routing\\Loader\\YamlFileLoader",
        "Routing\\Loader\\PhpFileLoader",
        "Routing\\Loader\\GlobFileLoader",
        "Routing\\Loader\\DirectoryLoader",
        "Routing\\Loader\\ContainerLoader",
        "Routing\\Loader\\AttributeRouteControllerLoader",
        "Routing\\Loader\\AttributeDirectoryLoader",
        "Routing\\Loader\\AttributeFileLoader",
        "Routing\\Loader\\Psr4DirectoryLoader",
        "Routing\\Loader\\AttributeServicesLoader",
        "Routing\\Controller\\RedirectController",
        "HttpKernel\\Config\\FileLocator",
        "Console\\Command\\LazyCommand",
        "Cache\\Command\\CachePoolDeleteCommand",
        "Cache\\Command\\CachePoolInvalidateTagsCommand",
        "Cache\\Command\\CachePoolListCommand",
        "Cache\\Command\\CachePoolPruneCommand",
        "Routing\\Command\\RouterMatchCommand",
    ] {
        let class = format!("Symfony\\Component\\{class}");
        if classes.class(&class).is_some() {
            continue;
        }
        let Some(class) = run_time_classes.class(&class) else {
            continue;
        };
        let class = (*class).clone();
        for interface in &class.interfaces {
            if classes.class(interface).is_none() {
                classes.add_class(ClassMetadata::interface(interface));
            }
        }
        classes.add_class(class);
    }
    let listener = "Symfony\\Component\\HttpKernel\\EventListener\\DisallowRobotsIndexingListener";
    if let Some(class) = php2rs_rustfony_framework_bundle::run_time_classes().class(listener) {
        classes.add_class((*class).clone());
        declare_subscriber(
            &mut classes,
            listener,
            DisallowRobotsIndexingListener::get_subscribed_events(),
        );
    }
    let classes = Arc::new(classes);
    let dir = TempDir::new("sf_moved_classes");
    let kernel = AbstractKernel::with_globals(
        "test",
        true,
        Kernel::wrap(MicroKernel::new(MovedClassesKernel {
            cache_dir: dir.0.clone(),
            classes: Arc::clone(&classes),
            bundle_classes,
            platform,
        })),
        Arc::new(Mutex::new(Globals::new())),
    )
    .expect("a kernel");

    kernel.boot().expect("boot");
    let container: Value = kernel
        .get_container()
        .expect("getContainer")
        .get("test.service_container", InvalidBehavior::Exception)
        .expect("test.service_container")
        .expect("test.service_container");
    let container = TestContainer::from_value(&container).expect("a TestContainer");

    for (id, legacy_class) in [
        (
            "routing.loader.attribute",
            "Routing\\AttributeRouteControllerLoader",
        ),
        ("router.default", "Routing\\Router"),
        ("routing.loader", "Routing\\DelegatingLoader"),
        ("router.cache_warmer", "CacheWarmer\\RouterCacheWarmer"),
        (
            "console.command.router_match",
            "Command\\RouterMatchCommand",
        ),
        (
            "Symfony\\Component\\Routing\\Controller\\RedirectController",
            "Controller\\RedirectController",
        ),
        ("translator.default", "Translation\\Translator"),
        ("translation.warmer", "CacheWarmer\\TranslationsCacheWarmer"),
        (
            "console.command.cache_pool_delete",
            "Command\\CachePoolDeleteCommand",
        ),
        (
            "console.command.cache_pool_invalidate_tags",
            "Command\\CachePoolInvalidateTagsCommand",
        ),
        (
            "console.command.cache_pool_list",
            "Command\\CachePoolListCommand",
        ),
        (
            "console.command.cache_pool_prune",
            "Command\\CachePoolPruneCommand",
        ),
        (
            "cache_pool_clearer.cache_warmer",
            "CacheWarmer\\CachePoolClearerCacheWarmer",
        ),
        (
            "serializer.mapping.cache_warmer",
            "CacheWarmer\\SerializerCacheWarmer",
        ),
        (
            "serializer.mapping.cache_warmer",
            "CacheWarmer\\AbstractPhpFileCacheWarmer",
        ),
        (
            "validator.mapping.cache_warmer",
            "CacheWarmer\\ValidatorCacheWarmer",
        ),
    ] {
        let service = container
            .get(id, InvalidBehavior::Exception)
            .unwrap_or_else(|e| panic!("{id}: {e}"))
            .expect("a service");
        assert!(
            classes.is_a(
                &service.debug_type(),
                &format!("Symfony\\Bundle\\FrameworkBundle\\{legacy_class}")
            ),
            "The \"{id}\" service is a \"{}\", not a \"{legacy_class}\".",
            service.debug_type()
        );
    }
    kernel.shutdown().expect("shutdown");
}
