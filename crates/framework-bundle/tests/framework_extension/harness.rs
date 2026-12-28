//! What `FrameworkExtensionTestCase` builds its containers with:
//! `createContainer()`, `createContainerFromFile()` and
//! `createContainerFromClosure()`, on the install PHP ran the test case in
//! (`data/extension_test_case.json`, recorded by
//! `oracle/recorders/framework_bundle_extension_test_case.php`,
//! `scripts/record.sh framework-bundle-extension-test-case`).
//!
//! The classes are the ones PHP declared while it ran the test case, with
//! their files in `upstream/` (the recorder's `ROOT`), so the extension
//! finds the same translation and validation files. `loadFromFile()` is
//! the subclass's loader: [`Loader::Yaml`] loads `Fixtures/yml` with the
//! YAML loader; [`Loader::Php`] loads `Fixtures/php` with the PHP loader,
//! each file's port replaying what PHP recorded the file did to its
//! container (the framework configs, parameters, services and aliases).
//!
//! The tests skip, with a note on stderr, when `upstream/` is not fetched.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock, PoisonError};

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::vectors::decode;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_framework_bundle::dependency_injection::compiler::{
    DefaultMessageBusPass, ReportMissingDependenciesPass,
};
use php2rs_rustfony_framework_bundle::dependency_injection::{FrameworkExtension, Platform};
use serde_json::Value as Json;
use symfony_asset_mapper::bundle::AssetMapperBundle;
use symfony_cache::bundle::CacheBundle;
use symfony_config::FileLocator;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{
    AddBehaviorDescribingTagsPass, MergeExtensionConfigurationPass, Pass, PassType,
    RemoveMissingDependenciesPass,
};
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::kernel::{BundleInterface, ServicesBundle};
use symfony_dependency_injection::loader::closure_loader::LoaderClosure;
use symfony_dependency_injection::loader::{
    ClosureLoader, PhpFile, PhpFileLoader, Returned, YamlFileLoader, lock, shared,
};
use symfony_dependency_injection::{
    ContainerBuilder, Error, ParameterBag, Result, recorded_classes,
};
use symfony_http_client::bundle::HttpClientBundle;
use symfony_http_kernel::dependency_injection::LoggerPass;
use symfony_json_streamer::bundle::JsonStreamerBundle;
use symfony_lock::bundle::LockBundle;
use symfony_mailer::bundle::MailerBundle;
use symfony_messenger::bundle::MessengerBundle;
use symfony_property_info::bundle::PropertyInfoBundle;
use symfony_rate_limiter_dependency_injection::{DefaultLockFactoryPass, RateLimiterBundle};
use symfony_scheduler::bundle::SchedulerBundle;
use symfony_validator::dependency_injection::AddConstraintValidatorsPass;
use symfony_webhook::bundle::WebhookBundle;
use symfony_yaml::inline::Environment;

static DATA: LazyLock<Json> = LazyLock::new(|| {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/extension_test_case.json"
    ))
    .expect("tests/data/extension_test_case.json");
    serde_json::from_str(&text).expect("JSON")
});

/// `ROOT`: the `upstream/` checkout, as an absolute path with forward
/// slashes; `None` when it is not fetched.
static ROOT: LazyLock<Option<String>> = LazyLock::new(|| {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../upstream");
    let tests = format!("{dir}/symfony/framework-bundle/Tests/DependencyInjection");
    if !std::path::Path::new(&tests).is_dir() {
        eprintln!("skipped: {tests} is not fetched (run scripts/fetch-upstream.sh)");
        return None;
    }
    let real = symfony_finder::fs::realpath(dir.as_bytes()).expect("realpath");
    Some(String::from_utf8(real).expect("UTF-8 root"))
});

/// `$tmpDir`: the cache, build and share directory.
static TMP_DIR: LazyLock<String> = LazyLock::new(|| {
    std::env::temp_dir()
        .join("sf_framework-bundle_extension")
        .to_string_lossy()
        .replace('\\', "/")
});

/// The constants and enums the YAML fixtures name with `!php/const` and
/// `!php/enum` (PHP's `E_*` constants, `LogLevel`, the fixture enum).
static YAML_ENVIRONMENT: LazyLock<Arc<Environment>> = LazyLock::new(|| {
    const PLACES: &str =
        r"Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\Fixtures\Workflow\Places";
    let mut environment = Environment::new();
    environment.constants.define("E_WARNING", Value::Int(2));
    environment.constants.define("E_NOTICE", Value::Int(8));
    environment
        .constants
        .define(r"Psr\Log\LogLevel::ERROR", Value::from("error"));
    environment.constants.define_enum(
        PLACES,
        ["A", "B", "C"]
            .into_iter()
            .map(|case| {
                let value = Value::from(case.to_ascii_lowercase());
                EnumCase::new(PLACES, case, Some(value))
            })
            .collect(),
    );
    Arc::new(environment)
});

/// The recorded classes, with the Rust constructors of the run-time
/// classes (the compiler passes `FrameworkBundle::build()` adds).
static CLASSES: LazyLock<Option<Arc<ClassRegistry>>> = LazyLock::new(|| {
    let root = ROOT.as_ref()?;
    let mut registry = recorded_classes::registry(&DATA["classes"], root);
    registry.adopt_implementations(&php2rs_rustfony_framework_bundle::run_time_classes());
    // `$container->get()` of a compiled container (testValidationService).
    symfony_dependency_injection::service_locator::register_classes(&mut registry);
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    symfony_config::composer::set_installed_versions(
        versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())),
    );
    let dev: Vec<&str> = DATA["versions"]
        .as_object()
        .expect("versions")
        .iter()
        .filter(|(_, v)| v["dev_requirement"].as_bool() == Some(true))
        .map(|(name, _)| name.as_str())
        .collect();
    symfony_config::composer::set_dev_requirements(dev);
    symfony_config::composer::set_root_package("symfony/framework-bundle");
    Some(Arc::new(registry))
});

/// A recorded class (`new \ReflectionClass($class)`).
pub fn class_metadata(class: &str) -> Option<Arc<ClassMetadata>> {
    CLASSES.as_ref()?.class(class.trim_start_matches('\\'))
}

/// `class_exists($class)` (or `interface_exists`, `enum_exists`) in the
/// recorded run.
pub fn class_exists(class: &str) -> bool {
    class_metadata(class).is_some()
}

/// `(new \ReflectionClass($class))->getFileName()`.
pub fn class_file(class: &str) -> Option<String> {
    class_metadata(class)?.file.clone()
}

/// `__DIR__` of the test case, if `upstream/` is fetched.
pub fn dir() -> Option<String> {
    ROOT.as_ref()
        .map(|root| format!("{root}/symfony/framework-bundle/Tests/DependencyInjection"))
}

/// What the configuration tree and the extension read from PHP.
pub fn platform() -> Platform {
    Platform {
        extensions: DATA["extensions"]
            .as_array()
            .expect("extensions")
            .iter()
            .filter_map(|e| e.as_str().map(str::to_owned))
            .collect(),
    }
}

/// The subclass: which `loadFromFile()` it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loader {
    /// `PhpFrameworkExtensionTest`: `Fixtures/php/$file.php`.
    Php,
    /// `YamlFrameworkExtensionTest`: `Fixtures/yml/$file.yml`.
    Yaml,
}

/// A test of one subclass: the fixtures' directory and the containers.
/// Not `Copy`: the tests take it by reference, as PHPUnit's `$this`.
#[derive(Debug)]
pub struct Case {
    pub loader: Loader,
}

/// `createContainerFromFile()`'s options, with upstream's defaults.
#[derive(Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's createContainerFromFile() bool parameters"
)]
pub struct FromFile {
    pub data: PhpArray,
    pub reset_compiler_passes: bool,
    pub compile: bool,
    pub extension: Option<Arc<dyn ExtensionInterface>>,
    /// Extensions a forwarded configuration key needs.
    pub extra_extensions: Vec<Arc<dyn ExtensionInterface>>,
}

impl Default for FromFile {
    fn default() -> Self {
        Self {
            data: PhpArray::new(),
            reset_compiler_passes: true,
            compile: true,
            extension: None,
            extra_extensions: Vec::new(),
        }
    }
}

/// Runs a test, or skips it when `upstream/` is not fetched.
pub fn run(loader: Loader, test: impl FnOnce(&Case)) {
    if CLASSES.is_some() {
        test(&Case { loader });
    }
}

impl Case {
    /// The fixtures' directory of the loader.
    fn fixtures(&self) -> String {
        let dir = dir().expect("upstream/");
        match self.loader {
            Loader::Php => format!("{dir}/Fixtures/php"),
            Loader::Yaml => format!("{dir}/Fixtures/yml"),
        }
    }

    /// `loadFromFile($container, $file)`, the container shared with the
    /// loader while it loads.
    pub fn load_from_file(
        &self,
        container: ContainerBuilder,
        file: &str,
    ) -> Result<ContainerBuilder> {
        let shared = shared(container);
        let locator = Arc::new(FileLocator::new([self.fixtures()]));
        let loader: Arc<dyn LoaderInterface> = match self.loader {
            Loader::Php => {
                let loader = PhpFileLoader::new(shared.clone(), locator, None, false);
                register_php_fixtures(&loader, &self.fixtures());
                loader
            }
            Loader::Yaml => {
                let loader = YamlFileLoader::new(shared.clone(), locator, None, false);
                loader.set_yaml_environment(YAML_ENVIRONMENT.clone());
                loader
            }
        };
        let extension = match self.loader {
            Loader::Php => "php",
            Loader::Yaml => "yml",
        };
        let result = loader.load(&Value::from(format!("{file}.{extension}")), None);
        drop(loader);
        let container = Arc::try_unwrap(shared)
            .map_err(|_| Error::logic("the loader kept the container"))?
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        result.map_err(|e| symfony_dependency_injection::loader::from_config_error(&e))?;
        Ok(container)
    }

    /// `createContainerFromFile($file)`.
    pub fn create_container_from_file(&self, file: &str) -> ContainerBuilder {
        self.try_create_container_from_file(file, FromFile::default())
            .unwrap_or_else(|e| panic!("{file}: {}: {}", e.class(), e.message()))
    }

    /// `createContainerFromFile($file, $data)`.
    pub fn create_container_from_file_with(&self, file: &str, data: PhpArray) -> ContainerBuilder {
        self.try_create_container_from_file(
            file,
            FromFile {
                data,
                ..FromFile::default()
            },
        )
        .unwrap_or_else(|e| panic!("{file}: {}: {}", e.class(), e.message()))
    }

    /// `createContainerFromFile($file, $data, true, true, null,
    /// $extraExtensions)`.
    pub fn create_container_from_file_and(
        &self,
        file: &str,
        data: PhpArray,
        extra_extensions: Vec<Arc<dyn ExtensionInterface>>,
    ) -> ContainerBuilder {
        self.try_create_container_from_file(
            file,
            FromFile {
                data,
                extra_extensions,
                ..FromFile::default()
            },
        )
        .unwrap_or_else(|e| panic!("{file}: {}: {}", e.class(), e.message()))
    }

    /// `createContainerFromFile($file, ...)`, or what it throws.
    pub fn try_create_container_from_file(
        &self,
        file: &str,
        options: FromFile,
    ) -> Result<ContainerBuilder> {
        let mut container = create_container(&options.data);
        container.register_extension(
            options
                .extension
                .unwrap_or_else(|| Arc::new(FrameworkExtension::new(platform()))),
        );
        for extension in options.extra_extensions {
            container.register_extension(extension);
        }
        let mut container = self.load_from_file(container, file)?;
        let config = container.get_compiler_pass_config();
        if options.reset_compiler_passes {
            config.set_optimization_passes(Vec::new());
            config.set_removing_passes(Vec::new());
            config.set_after_removing_passes(Vec::new());
        }
        let mut passes = vec![
            Pass::new(AddBehaviorDescribingTagsPass::default()),
            Pass::new(LoggerPass::new()),
        ];
        passes.extend(bundle_passes());
        config.set_before_optimization_passes(passes);
        config.set_before_removing_passes(vec![
            Pass::new(AddConstraintValidatorsPass),
            Pass::new(symfony_translation::dependency_injection::TranslatorPass),
        ]);
        if options.compile {
            container.compile(false)?;
        }
        Ok(container)
    }
}

/// `$bundle->getContainerExtension()`.
pub fn extension_of(bundle: &dyn BundleInterface) -> Arc<dyn ExtensionInterface> {
    bundle
        .get_container_extension()
        .expect("extension")
        .expect("the bundle's extension")
}

/// `bundlePasses()`: the passes that the kernel's bundles add.
fn bundle_passes() -> Vec<Pass> {
    vec![
        Pass::new(RemoveMissingDependenciesPass),
        Pass::new(DefaultLockFactoryPass),
        Pass::new(DefaultMessageBusPass),
        Pass::new(symfony_messenger::dependency_injection::RemoveMissingDependenciesPass),
        Pass::new(symfony_asset_mapper::dependency_injection::RemoveMissingDependenciesPass),
        Pass::new(symfony_webhook::dependency_injection::RemoveMissingDependenciesPass),
        Pass::new(symfony_mailer::dependency_injection::RemoveMissingDependenciesPass),
        Pass::new(symfony_notifier::dependency_injection::RemoveMissingDependenciesPass),
        Pass::new(symfony_validator::dependency_injection::RemoveMissingDependenciesPass),
        Pass::new(symfony_translation::dependency_injection::RemoveMissingDependenciesPass),
        Pass::new(ReportMissingDependenciesPass),
    ]
}

/// `createContainer($data)`: the kernel parameters, `$data` over them,
/// `ServicesBundle`'s extension loaded and the extensions of the bundles
/// that `FrameworkBundle` requires registered.
pub fn create_container(data: &PhpArray) -> ContainerBuilder {
    let dir = dir().expect("upstream/");
    let mut parameters = php2rs_compatibility_tools::value::php_array! {
        "kernel.bundles" => php2rs_compatibility_tools::value::php_array! {
            "FrameworkBundle" => "Symfony\\Bundle\\FrameworkBundle\\FrameworkBundle",
        },
        "kernel.bundles_metadata" => php2rs_compatibility_tools::value::php_array! {
            "FrameworkBundle" => php2rs_compatibility_tools::value::php_array! {
                "namespace" => "Symfony\\Bundle\\FrameworkBundle",
                "path" => format!("{dir}/../.."),
            },
        },
        "kernel.cache_dir" => TMP_DIR.as_str(),
        "kernel.build_dir" => TMP_DIR.as_str(),
        "kernel.share_dir" => TMP_DIR.as_str(),
        "kernel.project_dir" => dir,
        "kernel.debug" => false,
        "kernel.environment" => "test",
        "kernel.runtime_mode.web" => true,
        "kernel.name" => "kernel",
        "kernel.container_class" => "testContainer",
        "container.build_hash" => "Abc1234",
        // hash('crc32', 'Abc123423456789')
        "container.build_id" => "2f41ab0f",
        "container.build_time" => 23_456_789,
    };
    for (key, value) in data.iter() {
        parameters.insert(key.clone(), value.clone());
    }
    let mut container = ContainerBuilder::with_parameter_bag(
        ParameterBag::env_placeholder(&parameters).expect("parameter bag"),
    );
    container.set_class_registry(CLASSES.clone().expect("upstream/"));
    ServicesBundle::bundle()
        .get_container_extension()
        .expect("extension")
        .expect("ServicesBundle's extension")
        .load(&[], &mut container)
        .expect("ServicesBundle's extension loads");
    let cache = CacheBundle::bundle();
    cache.build(&mut container).expect("CacheBundle builds");
    let bundles: [&dyn BundleInterface; 11] = [
        &cache,
        &LockBundle::bundle(),
        &MessengerBundle::bundle(),
        &SchedulerBundle::bundle(),
        &JsonStreamerBundle::bundle(),
        &PropertyInfoBundle::bundle(),
        &AssetMapperBundle::bundle(),
        &RateLimiterBundle::bundle(),
        &WebhookBundle::bundle(),
        &HttpClientBundle::bundle(),
        &MailerBundle::bundle(),
    ];
    for bundle in bundles {
        container.register_extension(extension_of(bundle));
    }
    container
        .get_compiler_pass_config()
        .set_merge_pass(Pass::new(MergeExtensionConfigurationPass::with_extensions(
            vec!["cache".to_owned()],
        )));
    container
}

/// `createContainerFromClosure($closure, $data)`.
pub fn create_container_from_closure(
    closure: impl Fn(&mut ContainerBuilder) -> Result<()> + Send + Sync + 'static,
) -> ContainerBuilder {
    try_create_container_from_closure(closure, &PhpArray::new(), true)
        .unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()))
}

/// `createContainerFromClosure($closure, $data, $compile)`, or what it
/// throws.
pub fn try_create_container_from_closure(
    closure: impl Fn(&mut ContainerBuilder) -> Result<()> + Send + Sync + 'static,
    data: &PhpArray,
    compile: bool,
) -> Result<ContainerBuilder> {
    let mut container = create_container(data);
    container.register_extension(Arc::new(FrameworkExtension::new(platform())));
    let shared = shared(container);
    let loader = ClosureLoader::new(shared.clone(), None);
    let resource = LoaderClosure::new(move |container, _| {
        closure(container)?;
        Ok(Value::Null)
    })
    .to_value();
    let result = loader.load(&resource, None);
    drop(loader);
    let mut container = Arc::try_unwrap(shared)
        .map_err(|_| Error::logic("the loader kept the container"))?
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner);
    result.map_err(|e| symfony_dependency_injection::loader::from_config_error(&e))?;
    for pass in bundle_passes() {
        container.add_compiler_pass(pass, PassType::BeforeOptimization, 0)?;
    }
    let config = container.get_compiler_pass_config();
    config.set_optimization_passes(Vec::new());
    config.set_removing_passes(Vec::new());
    config.set_after_removing_passes(Vec::new());
    if compile {
        container.compile(false)?;
    }
    Ok(container)
}

/// The ports of `Fixtures/php`: each file does to the container what PHP
/// recorded it did.
fn register_php_fixtures(loader: &PhpFileLoader, dir: &str) {
    for (name, effects) in DATA["fixtures"].as_object().expect("fixtures") {
        let effects = effects.clone();
        loader.register(
            &format!("{dir}/{name}.php"),
            PhpFile::new(move |scope| {
                let mut container = lock(scope.container);
                replay(&mut container, &effects)?;
                Ok(Returned::Nothing)
            }),
        );
    }
}

/// What a fixture did: `loadFromExtension('framework', ...)` for each
/// config, `setParameter()`, `register()` and `setAlias()`.
fn replay(container: &mut ContainerBuilder, effects: &Json) -> Result<()> {
    let Value::Array(configs) = decode(&effects["configs"]).expect("configs") else {
        panic!("configs");
    };
    for config in configs.values() {
        container.load_from_extension("framework", config.as_array().cloned())?;
    }
    for parameter in effects["parameters"].as_array().expect("parameters") {
        let name = parameter[0].as_str().expect("parameter name");
        container.set_parameter(name, decode(&parameter[1]).expect("parameter value"))?;
    }
    for definition in effects["definitions"].as_array().expect("definitions") {
        let id = definition[0].as_str().expect("id");
        let registered = container.register(id, definition[1].as_str())?;
        registered.set_public(definition[2].as_bool().expect("public"));
    }
    for alias in effects["aliases"].as_array().expect("aliases") {
        let id = alias[0].as_str().expect("id");
        let set = container.set_alias(id, alias[1].as_str().expect("target"))?;
        set.set_public(alias[2].as_bool().expect("public"));
    }
    Ok(())
}
