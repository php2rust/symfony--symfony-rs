//! `FrameworkBundle`'s functional test kernel and test case:
//! `Tests/Functional/app/AppKernel.php` and
//! `Tests/Functional/AbstractWebTestCase.php`, on the class registry PHP's
//! autoloader gave when it booted the kernel for the test case
//! (`data/functional/<test case>.json`, `scripts/record.sh
//! framework-bundle-functional-kernel`) with the Rust constructors of the
//! run-time classes and of the test bundle's services
//! (`TestServiceContainer`'s here, `TestBundle` and `CustomMimeTypeGuesser`
//! in `functional_test_bundle.rs`).
//!
//! The kernel's project directory is a copy of upstream's `app/`
//! (`AppKernel.php` is not needed: the kernel is here), made under the
//! system's temporary directory; the tests skip, with a note on stderr,
//! when `upstream/` is not fetched. Each test case gets its own var
//! directory, since Rust runs the tests at the same time; the
//! environment's name is still made from upstream's var directory name.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/app/AppKernel.php Tests/Functional/AbstractWebTestCase.php Tests/Functional/Extension/TestDumpExtension.php Tests/Functional/Bundle/TestBundle/TestServiceContainer/PublicService.php Tests/Functional/Bundle/TestBundle/TestServiceContainer/ResettableService.php

use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use md5::{Digest as _, Md5};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_framework_bundle::FrameworkBundle;
use php2rs_rustfony_framework_bundle::dependency_injection::configuration::Platform;
use php2rs_rustfony_framework_bundle::test::{
    KernelTestCase, KernelTestCaseHooks, TestKernel, WebTestCase,
};
use serde_json::Value as Json;
use symfony_config::definition::ConfigurationInterface;
use symfony_config::definition::builder::TreeBuilder;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, FunctionMetadata, Implementation,
};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractKernel, BundleClasses, BundleInterface, SERVICES_BUNDLE, ServicesBundle,
};
use symfony_dependency_injection::loader::{PhpFileLoader, SharedContainer, from_config_error};
use symfony_dependency_injection::recorded_classes;
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_dotenv::Globals;
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelMethods as _, KernelSubclass};
use symfony_security_bundle::SecurityBundle;

use super::functional_bundle_paths::{LegacyBundle, ModernBundle};
use super::functional_config_bundles::ConfigBundle;
use super::functional_routing_condition_bundle::RoutingConditionServiceBundle;
use super::functional_test_bundle::{
    CUSTOM_MIME_TYPE_GUESSER, STATEFUL_ENV_VAR_LOADER, StatefulEnvVarLoader, TestBundle,
    VAULT_ENV_VAR_PRIMER, custom_mime_type_guesser, vault_env_var_primer,
};

/// What PHP gave for the test case `TestServiceContainer`.
static TEST_SERVICE_CONTAINER: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/TestServiceContainer.json"))
        .expect("data/functional/TestServiceContainer.json")
});

/// What PHP gave for the test case `MimeType`.
static MIME_TYPE: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/MimeType.json"))
        .expect("data/functional/MimeType.json")
});

/// What PHP gave for the test case `AnnotatedController`.
static ANNOTATED_CONTROLLER: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/AnnotatedController.json"))
        .expect("data/functional/AnnotatedController.json")
});

/// What PHP gave for the test case `Psr4Routing`.
static PSR4_ROUTING: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/Psr4Routing.json"))
        .expect("data/functional/Psr4Routing.json")
});

/// What PHP gave for the test case `ControllerServiceResolution`.
static CONTROLLER_SERVICE_RESOLUTION: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "data/functional/ControllerServiceResolution.json"
    ))
    .expect("data/functional/ControllerServiceResolution.json")
});

/// What PHP gave for the test case `Session`.
static SESSION: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/Session.json"))
        .expect("data/functional/Session.json")
});

/// What PHP gave for the test case `RoutingConditionService`.
static ROUTING_CONDITION_SERVICE: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/RoutingConditionService.json"))
        .expect("data/functional/RoutingConditionService.json")
});

/// What PHP gave for the test case `CachePoolClear`.
static CACHE_POOL_CLEAR: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/CachePoolClear.json"))
        .expect("data/functional/CachePoolClear.json")
});

/// What PHP gave for the test case `CachePools`.
static CACHE_POOLS: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/CachePools.json"))
        .expect("data/functional/CachePools.json")
});

/// What PHP gave for the test case `RouterDebug`.
static ROUTER_DEBUG: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/RouterDebug.json"))
        .expect("data/functional/RouterDebug.json")
});

/// What PHP gave for the test case `ConfigDump`.
static CONFIG_DUMP: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/ConfigDump.json"))
        .expect("data/functional/ConfigDump.json")
});

/// What PHP gave for the test case `ContainerDebug`.
static CONTAINER_DEBUG: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/ContainerDebug.json"))
        .expect("data/functional/ContainerDebug.json")
});

/// What PHP gave for the test case `Security`.
static SECURITY: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/Security.json"))
        .expect("data/functional/Security.json")
});

/// What PHP gave for the test case `CacheAttributeListener`.
static CACHE_ATTRIBUTE_LISTENER: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/CacheAttributeListener.json"))
        .expect("data/functional/CacheAttributeListener.json")
});

/// What PHP gave for the test case `BundlePaths`.
static BUNDLE_PATHS: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/BundlePaths.json"))
        .expect("data/functional/BundlePaths.json")
});

/// What PHP gave for the test case `ContainerLint`.
static CONTAINER_LINT: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/ContainerLint.json"))
        .expect("data/functional/ContainerLint.json")
});

/// What PHP gave for the test case `RunCommand`.
static RUN_COMMAND: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/RunCommand.json"))
        .expect("data/functional/RunCommand.json")
});

/// What PHP gave for the test case `ConsoleArgumentResolver`.
static CONSOLE_ARGUMENT_RESOLVER: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/ConsoleArgumentResolver.json"))
        .expect("data/functional/ConsoleArgumentResolver.json")
});

/// What PHP gave for the test case `Serializer`.
static SERIALIZER: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/Serializer.json"))
        .expect("data/functional/Serializer.json")
});

/// What PHP gave for the test case `AutowiringTypes`.
static AUTOWIRING_TYPES: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/AutowiringTypes.json"))
        .expect("data/functional/AutowiringTypes.json")
});

/// What PHP gave for the test case `ContainerDump`.
static CONTAINER_DUMP: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/ContainerDump.json"))
        .expect("data/functional/ContainerDump.json")
});

/// What PHP gave for the test case `ErrorHandler`.
static ERROR_HANDLER: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/ErrorHandler.json"))
        .expect("data/functional/ErrorHandler.json")
});

/// What PHP gave for the test case `Profiler`.
static PROFILER: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/Profiler.json"))
        .expect("data/functional/Profiler.json")
});

/// What PHP gave for the test case `ProfilerCollectParameter`.
static PROFILER_COLLECT_PARAMETER: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "data/functional/ProfilerCollectParameter.json"
    ))
    .expect("data/functional/ProfilerCollectParameter.json")
});

/// What PHP gave for the test case `ConsoleProfiler`.
static CONSOLE_PROFILER: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/ConsoleProfiler.json"))
        .expect("data/functional/ConsoleProfiler.json")
});

/// What PHP gave for the test case `HttpClient`.
static HTTP_CLIENT: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/HttpClient.json"))
        .expect("data/functional/HttpClient.json")
});

/// What PHP gave for the test case `Uid`.
static UID: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/Uid.json"))
        .expect("data/functional/Uid.json")
});

/// What PHP gave for the test case `Fragment`.
static FRAGMENT: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/Fragment.json"))
        .expect("data/functional/Fragment.json")
});

/// What PHP gave for the test case `TypeInfo`.
static TYPE_INFO: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/TypeInfo.json"))
        .expect("data/functional/TypeInfo.json")
});

/// What PHP gave for the test case `ApiAttributesTest`.
static API_ATTRIBUTES_TEST: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/ApiAttributesTest.json"))
        .expect("data/functional/ApiAttributesTest.json")
});

/// What PHP gave for the test case `Mailer`.
static MAILER: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/Mailer.json"))
        .expect("data/functional/Mailer.json")
});

/// What PHP gave for the test case `ObjectMapper`.
static OBJECT_MAPPER: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/ObjectMapper.json"))
        .expect("data/functional/ObjectMapper.json")
});
static SCHEDULER: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/Scheduler.json"))
        .expect("data/functional/Scheduler.json")
});
static JSON_STREAMER: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/JsonStreamer.json"))
        .expect("data/functional/JsonStreamer.json")
});
/// What PHP gave for `CachePoolsTest::testTagAwareEarlyExpiration` (the
/// `CachePools` directory; not in [`TEST_CASES`]).
static CACHE_POOLS_EARLY_EXPIRATION: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "data/functional/CachePoolsEarlyExpiration.json"
    ))
    .expect("data/functional/CachePoolsEarlyExpiration.json")
});
/// What PHP gave for `CachePoolsTest`'s Redis configs (the `CachePools`
/// directory; not in [`TEST_CASES`]).
static CACHE_POOLS_REDIS: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/CachePoolsRedis.json"))
        .expect("data/functional/CachePoolsRedis.json")
});
static SESSION_NATIVE: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/SessionNative.json"))
        .expect("data/functional/SessionNative.json")
});
static NOTIFIER: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/Notifier.json"))
        .expect("data/functional/Notifier.json")
});
static TRANS_DEBUG: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/TransDebug.json"))
        .expect("data/functional/TransDebug.json")
});
static SLUGGER: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/Slugger.json"))
        .expect("data/functional/Slugger.json")
});

/// What PHP gave for the test case `ConfigureContainer`.
static CONFIGURE_CONTAINER: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/ConfigureContainer.json"))
        .expect("data/functional/ConfigureContainer.json")
});
/// What PHP gave for the test case `ConsoleLocale`.
static CONSOLE_LOCALE: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/ConsoleLocale.json"))
        .expect("data/functional/ConsoleLocale.json")
});
/// What PHP gave for the test case `HttpClientRetry`.
static HTTP_CLIENT_RETRY: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/HttpClientRetry.json"))
        .expect("data/functional/HttpClientRetry.json")
});
/// What PHP gave for the test case `Messenger`.
static MESSENGER: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/Messenger.json"))
        .expect("data/functional/Messenger.json")
});
/// What PHP gave for the test case `ProfilerExclusions`.
static PROFILER_EXCLUSIONS: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/ProfilerExclusions.json"))
        .expect("data/functional/ProfilerExclusions.json")
});
/// What PHP gave for the test case `RateLimiter`.
static RATE_LIMITER: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/RateLimiter.json"))
        .expect("data/functional/RateLimiter.json")
});
/// What PHP gave for the test case `Secrets`.
static SECRETS: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/Secrets.json"))
        .expect("data/functional/Secrets.json")
});
/// What PHP gave for the test case `Webhook`.
static WEBHOOK: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/Webhook.json"))
        .expect("data/functional/Webhook.json")
});
/// What PHP gave for the test case `Workflow`.
static WORKFLOW: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/functional/Workflow.json"))
        .expect("data/functional/Workflow.json")
});

/// The test cases this port has: their directories in upstream's `app/`,
/// which the recordings are named after.
const TEST_CASES: [&str; 46] = [
    "TestServiceContainer",
    "MimeType",
    "AnnotatedController",
    "Psr4Routing",
    "RoutingConditionService",
    "Session",
    "Security",
    "CacheAttributeListener",
    "BundlePaths",
    "ControllerServiceResolution",
    "CachePoolClear",
    "CachePools",
    "RouterDebug",
    "ConfigDump",
    "ContainerDebug",
    "ContainerLint",
    "RunCommand",
    "ConsoleArgumentResolver",
    "Serializer",
    "AutowiringTypes",
    "ContainerDump",
    "ErrorHandler",
    "Profiler",
    "ProfilerCollectParameter",
    "ConsoleProfiler",
    "HttpClient",
    "Uid",
    "TypeInfo",
    "Fragment",
    "ApiAttributesTest",
    "Mailer",
    "ObjectMapper",
    "Scheduler",
    "JsonStreamer",
    "Notifier",
    "TransDebug",
    "Slugger",
    "ConfigureContainer",
    "ConsoleLocale",
    "HttpClientRetry",
    "Messenger",
    "ProfilerExclusions",
    "RateLimiter",
    "Secrets",
    "Webhook",
    "Workflow",
];

/// The recording of a kernel of `test_case` with `root_config`: the
/// Redis configs of `CachePools` and the native session config have a
/// recording of their own (`CachePoolsEarlyExpiration`,
/// `CachePoolsRedis`, `SessionNative`), else
/// [`data()`].
fn recording(test_case: &str, root_config: &str) -> Option<&'static Json> {
    let file_name = root_config.rsplit('/').next().unwrap_or_default();
    if test_case == "CachePools" && CACHE_POOLS_REDIS["kernels"].get(file_name).is_some() {
        return Some(&CACHE_POOLS_REDIS);
    }
    if test_case == "CachePools"
        && CACHE_POOLS_EARLY_EXPIRATION["kernels"]
            .get(file_name)
            .is_some()
    {
        return Some(&CACHE_POOLS_EARLY_EXPIRATION);
    }
    if test_case == "Session" && SESSION_NATIVE["kernels"].get(file_name).is_some() {
        return Some(&SESSION_NATIVE);
    }
    // The configuration of `ApiAttributesTest` with one more service: the
    // classes are the same.
    if test_case == "ApiAttributesWithAppNormalizerTest" {
        return data("ApiAttributesTest");
    }
    data(test_case)
}

/// What PHP gave for the test case `test_case`
/// (`data/functional/<test case>.json`), if it was recorded.
pub fn data(test_case: &str) -> Option<&'static Json> {
    match test_case {
        "TestServiceContainer" => Some(&TEST_SERVICE_CONTAINER),
        "MimeType" => Some(&MIME_TYPE),
        "AnnotatedController" => Some(&ANNOTATED_CONTROLLER),
        "RoutingConditionService" => Some(&ROUTING_CONDITION_SERVICE),
        "Session" => Some(&SESSION),
        "Security" => Some(&SECURITY),
        "CacheAttributeListener" => Some(&CACHE_ATTRIBUTE_LISTENER),
        "BundlePaths" => Some(&BUNDLE_PATHS),
        "ControllerServiceResolution" => Some(&CONTROLLER_SERVICE_RESOLUTION),
        "Psr4Routing" => Some(&PSR4_ROUTING),
        "CachePoolClear" => Some(&CACHE_POOL_CLEAR),
        "CachePools" => Some(&CACHE_POOLS),
        "RouterDebug" => Some(&ROUTER_DEBUG),
        "ConfigDump" => Some(&CONFIG_DUMP),
        "ContainerDebug" => Some(&CONTAINER_DEBUG),
        "ContainerLint" => Some(&CONTAINER_LINT),
        "RunCommand" => Some(&RUN_COMMAND),
        "ConsoleArgumentResolver" => Some(&CONSOLE_ARGUMENT_RESOLVER),
        "Serializer" => Some(&SERIALIZER),
        "AutowiringTypes" => Some(&AUTOWIRING_TYPES),
        "ContainerDump" => Some(&CONTAINER_DUMP),
        "ErrorHandler" => Some(&ERROR_HANDLER),
        "Profiler" => Some(&PROFILER),
        "ProfilerCollectParameter" => Some(&PROFILER_COLLECT_PARAMETER),
        "ConsoleProfiler" => Some(&CONSOLE_PROFILER),
        "HttpClient" => Some(&HTTP_CLIENT),
        "Uid" => Some(&UID),
        "TypeInfo" => Some(&TYPE_INFO),
        "Fragment" => Some(&FRAGMENT),
        "ApiAttributesTest" => Some(&API_ATTRIBUTES_TEST),
        "Mailer" => Some(&MAILER),
        "ObjectMapper" => Some(&OBJECT_MAPPER),
        "Scheduler" => Some(&SCHEDULER),
        "JsonStreamer" => Some(&JSON_STREAMER),
        "Notifier" => Some(&NOTIFIER),
        "TransDebug" => Some(&TRANS_DEBUG),
        "Slugger" => Some(&SLUGGER),
        "ConfigureContainer" => Some(&CONFIGURE_CONTAINER),
        "ConsoleLocale" => Some(&CONSOLE_LOCALE),
        "HttpClientRetry" => Some(&HTTP_CLIENT_RETRY),
        "Messenger" => Some(&MESSENGER),
        "ProfilerExclusions" => Some(&PROFILER_EXCLUSIONS),
        "RateLimiter" => Some(&RATE_LIMITER),
        "Secrets" => Some(&SECRETS),
        "Webhook" => Some(&WEBHOOK),
        "Workflow" => Some(&WORKFLOW),
        "CachePoolsEarlyExpiration" => Some(&CACHE_POOLS_EARLY_EXPIRATION),
        "CachePoolsRedis" => Some(&CACHE_POOLS_REDIS),
        "SessionNative" => Some(&SESSION_NATIVE),
        _ => None,
    }
}

/// `Symfony\Bundle\FrameworkBundle\Tests\Functional\app\AppKernel`.
pub const APP_KERNEL: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\app\\AppKernel";

/// The namespace of the test bundle's `TestServiceContainer` services.
pub const SERVICES: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\TestServiceContainer\\";

/// Upstream's `Tests/Functional/app`.
const UPSTREAM_APP: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../upstream/symfony/framework-bundle/Tests/Functional/app"
);

/// `ROOT`: a directory under the system's temporary one, with the copy of
/// upstream's `app/` as `ROOT/project`; `None` (with a note on stderr)
/// when `upstream/` is not fetched.
static ROOT: LazyLock<Option<String>> = LazyLock::new(|| {
    let source = Path::new(UPSTREAM_APP);
    if !source.is_dir() {
        eprintln!("skipped: {UPSTREAM_APP} is not fetched (run scripts/fetch-upstream.sh)");
        return None;
    }
    let dir = std::env::temp_dir().join(format!(
        "symfony-rs-framework-functional-{}",
        std::process::id()
    ));
    let project = dir.join("project");
    // `templates`: Twig's default path (`%kernel.project_dir%/templates`).
    for name in ["config", "templates"]
        .into_iter()
        .chain(TEST_CASES)
        .chain(["ApiAttributesWithAppNormalizerTest"])
    {
        copy_dir(&source.join(name), &project.join(name));
    }
    // `../../Bundle/TestBundle/Workflow/`, which `Workflow` loads.
    let workflow = "Bundle/TestBundle/Workflow";
    copy_dir(&source.join("..").join(workflow), &dir.join(workflow));
    let real = symfony_finder::fs::realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    Some(String::from_utf8_lossy(&real).replace('\\', "/"))
});

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("directory");
    for entry in std::fs::read_dir(from).expect("read_dir") {
        let entry = entry.expect("entry");
        let target: PathBuf = to.join(entry.file_name());
        if entry.file_type().expect("file type").is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).expect("copy");
            installed_earlier(&target);
        }
    }
    directory_installed_earlier(to);
}

/// Dates a file one minute back, as an installed file is older than the
/// containers built from it: a resource changed in the second a cache is
/// built in is not fresh (symfony/config 8.2).
fn installed_earlier(file: &Path) {
    let earlier = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    std::fs::File::options()
        .write(true)
        .open(file)
        .and_then(|file| file.set_modified(earlier))
        .expect("modification time");
}

/// [`installed_earlier`] for a directory: a watched directory is dated
/// too. Windows opens no directory this way; its caches are then built a
/// little later than the directory, which is all the date is for.
fn directory_installed_earlier(dir: &Path) {
    let earlier = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    if let Ok(dir) = std::fs::File::open(dir) {
        let _ = dir.set_modified(earlier);
    }
}

/// Installs the packages' files a kernel reads. One test installs at a
/// time, and each file is written one time only: a kernel of another test
/// must not see, or watch, a directory that is only half there.
fn install_files(root: &str, data: &Json) {
    static INSTALLING: Mutex<()> = Mutex::new(());
    let _installing = INSTALLING.lock().unwrap_or_else(PoisonError::into_inner);
    validator_files(root, data);
    resource_dirs(root);
    test_bundle_files(root);
}

/// `ROOT/project`, the kernel's project directory, if upstream is fetched.
pub fn project_dir() -> Option<String> {
    ROOT.as_ref().map(|root| format!("{root}/project"))
}

/// The files of symfony/validator's constraint validators, empty:
/// `validator.php` loads `{validators_dir}/*Validator.php` as services,
/// which globs the directory.
fn validator_files(root: &str, data: &Json) {
    const DIR: &str = "ROOT/vendor/symfony/validator/Constraints/";

    let dir = DIR.replace("ROOT", root);
    std::fs::create_dir_all(&dir).expect("validator dir");
    let classes = data["classes"].as_array().expect("classes");
    for file in classes.iter().filter_map(|c| c["file"].as_str()) {
        if file.starts_with(DIR) && !file[DIR.len()..].contains('/') {
            let file = file.replace("ROOT", root);
            if Path::new(&file).exists() {
                continue;
            }
            std::fs::write(&file, b"").expect("validator file");
            installed_earlier(Path::new(&file));
        }
    }
    directory_installed_earlier(Path::new(&dir));
}

/// The PHP files of `TestBundle` (upstream's, as installed), which
/// `debug:translation` extracts messages from (`TransDebug`'s services
/// and controller, by their recorded files), and the translations of the
/// tests, which `lint:xliff` reads.
fn test_bundle_files(root: &str) {
    for (source, target) in [
        ("../Bundle/TestBundle", "Functional/Bundle/TestBundle"),
        (
            "../../DependencyInjection/translations",
            "DependencyInjection/translations",
        ),
    ] {
        let source = Path::new(UPSTREAM_APP).join(source);
        let target = format!("{root}/vendor/symfony/framework-bundle/Tests/{target}");
        if source.is_dir() && !Path::new(&target).is_dir() {
            copy_dir(&source, Path::new(&target));
        }
    }
}

/// The resource directories of the installed packages that a kernel
/// reads (upstream's, as installed): the translations of
/// symfony/validator, symfony/form and symfony/security-core, which the
/// translator registers, and the templates of symfony/twig-bridge, which
/// the Twig loader registers.
fn resource_dirs(root: &str) {
    let upstream = Path::new(UPSTREAM_APP).join("../../../..");
    // what a glob of a service file finds: the names only
    let sources = upstream.join("workflow/Validator");
    let validators = format!("{root}/vendor/symfony/workflow/Validator");
    if sources.is_dir() && !Path::new(&validators).is_dir() {
        std::fs::create_dir_all(&validators).expect("workflow's validators");
        for entry in std::fs::read_dir(&sources).expect("workflow's validators") {
            let name = entry.expect("a validator").file_name();
            std::fs::write(Path::new(&validators).join(name), b"").expect("a validator");
        }
    }
    for (package, dir) in [
        ("validator", "Resources/translations"),
        ("form", "Resources/translations"),
        ("security-core", "Resources/translations"),
        ("twig-bridge", "Resources/views"),
        // the form types that use the translator
        ("form", "Extension/Core/Type"),
    ] {
        let source = upstream.join(format!("{package}/{dir}"));
        let target = format!("{root}/vendor/symfony/{package}/{dir}");
        if source.is_dir() && !Path::new(&target).is_dir() {
            copy_dir(&source, Path::new(&target));
        }
    }
}

/// The bundles `FrameworkBundle` requires: `ConsoleBundle` when the test case
/// installs symfony/console, and the bundles of the components that PHP
/// declared (`registry`).
fn bundle_classes(data: &Json, registry: &ClassRegistry) -> BundleClasses {
    let framework_platform = platform(data);
    let mut bundle_classes = BundleClasses::new()
        .with(SERVICES_BUNDLE, Vec::new(), || {
            Arc::new(ServicesBundle::bundle())
        })
        .with(
            FrameworkBundle::CLASS,
            FrameworkBundle::required_bundles(),
            move || Arc::new(FrameworkBundle::new(framework_platform.clone())),
        );
    if data["versions"].get("symfony/console").is_some() {
        bundle_classes = bundle_classes.with(
            symfony_console_dependency_injection::CONSOLE_BUNDLE,
            symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
            || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
        );
    }
    FrameworkBundle::installed_component_bundles(bundle_classes, registry)
}

/// The class registry, the bundle classes and the platform of the
/// recorded test case
/// `test_case`, with its install's versions set, for a test's own kernel
/// (a kernel that is not `AppKernel`); `None` when upstream is not
/// fetched.
pub fn recorded_kernel_parts(test_case: &str) -> Option<(ClassRegistry, BundleClasses, Platform)> {
    let root = ROOT.as_deref()?;
    let data = data(test_case)?;
    {
        let _guard = INSTALL.lock().unwrap_or_else(PoisonError::into_inner);
        install(data);
    }
    let classes = classes(root, data);
    let bundle_classes = bundle_classes(data, &classes);
    Some((classes, bundle_classes, platform(data)))
}

/// `vendor/composer/installed.php` of the recorded install.
fn install(data: &Json) {
    let versions = recorded_classes::installed_versions(&data["versions"]);
    symfony_config::composer::set_installed_versions(
        versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())),
    );
}

/// The recorded PHP's loaded extensions.
fn platform(data: &Json) -> Platform {
    Platform {
        extensions: data["extensions"]
            .as_array()
            .expect("extensions")
            .iter()
            .filter_map(|e| e.as_str().map(str::to_owned))
            .collect(),
    }
}

/// `ResettableService`: `myCustomName()` counts its calls, `getCount()`
/// gives the count (the `count` property).
fn resettable_service() -> Value {
    fn count(object: &ServiceObject) -> i64 {
        match object.property("count") {
            Some(Value::Int(count)) => count,
            _ => 0,
        }
    }
    ServiceObject::new(format!("{SERVICES}ResettableService"))
        .with_property("count", Value::Int(0))
        .method("myCustomName", |object, _| {
            object.set_property("count", Value::Int(count(object) + 1));
            Ok(Value::Null)
        })
        .method("getCount", |object, _| Ok(Value::Int(count(object))))
        .into_value()
}

/// `new PublicService($nonPublicService, $privateService, $decorated,
/// $nonSharedService, $nonSharedAlias)`.
fn public_service(arguments: &PhpArray) -> Value {
    let argument = |i: i64| {
        arguments
            .get(&php2rs_compatibility_tools::value::Key::Int(i))
            .cloned()
            .unwrap_or_default()
    };
    ServiceObject::new(format!("{SERVICES}PublicService"))
        .with_property("nonPublicService", argument(0))
        .with_property("privateService", argument(1))
        .with_property("decorated", argument(2))
        .with_property("nonSharedService", argument(3))
        .with_property("nonSharedAlias", argument(4))
        .into_value()
}

/// The classes PHP declared, with the Rust constructors of the run-time
/// classes and of the test bundle's services.
fn classes(root: &str, data: &Json) -> ClassRegistry {
    let mut registry = recorded_classes::registry(&data["classes"], root);
    install_files(root, data);
    let run_time_classes = php2rs_rustfony_framework_bundle::run_time_classes();
    registry.adopt_implementations(&run_time_classes);
    // Classes of services that PHP had not made when it recorded the
    // declared classes: its autoloader loads them at their first use.
    symfony_bundle_test::declare_later_classes(&mut registry, &run_time_classes);
    registry.adopt_implementations(&symfony_security_bundle::run_time_classes());
    let mut twig_bundle = ClassRegistry::new();
    symfony_twig_bundle::register_classes(&mut twig_bundle);
    symfony_twig_bundle::services::register_classes(&mut twig_bundle);
    symfony_twig_bundle::bridge_services::register_classes(&mut twig_bundle);
    symfony_twig_bundle::form_services::register_classes(&mut twig_bundle);
    registry.adopt_implementations(&twig_bundle);
    // Twig makes its escaper runtime at the first render, after PHP's
    // recording of the declared classes.
    if let Some(escaper) = twig_bundle.class("Twig\\Runtime\\EscaperRuntime") {
        registry.add_implementation((*escaper).clone());
    }
    symfony_dependency_injection::env_var_classes::register_classes(&mut registry);
    symfony_dependency_injection::service_locator::register_classes(&mut registry);
    registry.add_implementation(
        ClassMetadata::class(&format!("{SERVICES}PublicService"))
            .with_constructor(|arguments| Ok(public_service(arguments))),
    );
    registry.add_implementation(
        ClassMetadata::class(&format!("{SERVICES}ResettableService"))
            .with_constructor(|_| Ok(resettable_service())),
    );
    registry.add_implementation(
        ClassMetadata::class(CUSTOM_MIME_TYPE_GUESSER)
            .with_constructor(|_| Ok(custom_mime_type_guesser())),
    );
    registry.add_implementation(
        ClassMetadata::class(STATEFUL_ENV_VAR_LOADER)
            .with_constructor(|_| Ok(StatefulEnvVarLoader::service())),
    );
    registry.add_implementation(
        ClassMetadata::class(VAULT_ENV_VAR_PRIMER)
            .with_constructor(|arguments| Ok(vault_env_var_primer(arguments))),
    );
    super::functional_controllers::register_services(&mut registry);
    super::workflow_test::register_services(&mut registry);
    super::console_profiler_test::register_services(&mut registry);
    super::slugger_locale_aware_test::register_services(&mut registry);
    super::functional_cache_attribute_controller::register_services(&mut registry);
    super::cache_pools_test::register_services(&mut registry);
    super::functional_email_controller::register_services(&mut registry);
    super::functional_notifier::register_services(&mut registry);
    super::functional_routing_condition_bundle::register_services(&mut registry);
    super::functional_security_controller::register_services(&mut registry);
    super::functional_session_controller::register_services(&mut registry);
    super::functional_sub_request_controller::register_services(&mut registry);
    super::functional_console_commands::register_services(&mut registry);
    super::functional_serializer::register_services(&mut registry);
    super::functional_http_client::register_services(&mut registry);
    super::functional_fragment_controller::register_services(&mut registry);
    super::functional_api_attributes::register_services(&mut registry);
    super::autowiring_types_test::register_services(&mut registry);
    super::object_mapper_test::register_services(&mut registry);
    super::scheduler_test::register_services(&mut registry);
    super::json_streamer_test::register_services(&mut registry);
    // PHP's internal functions and `Closure::fromCallable()`, which
    // reflection and `is_callable()` know without an autoloader.
    for name in data["functions"].as_array().expect("functions") {
        let name = name.as_str().expect("a function name");
        // the run-time classes implement some (`implode()`, ...)
        if registry.function(name).is_none() {
            registry.add_function(FunctionMetadata {
                name: name.to_owned(),
                ..FunctionMetadata::default()
            });
        }
    }
    // PHP's built-in `current($array)`, the factory of the argument
    // locators' entries that are not references (`#[Autowire('%param%')]`).
    registry.add_function(FunctionMetadata {
        name: "current".to_owned(),
        implementation: Some(Implementation::new(|arguments| {
            Ok(
                match arguments.get(&php2rs_compatibility_tools::value::Key::Int(0)) {
                    Some(Value::Array(array)) => array
                        .iter()
                        .next()
                        .map_or(Value::Bool(false), |(_, v)| v.clone()),
                    _ => Value::Null,
                },
            )
        })),
        ..FunctionMetadata::default()
    });
    symfony_dependency_injection::closure::register_classes(&mut registry);
    registry
}

/// `AppKernel`'s configuration (`getConfigTreeBuilder()`).
struct AppKernelConfiguration;

impl ConfigurationInterface for AppKernelConfiguration {
    fn get_config_tree_builder(&self) -> std::result::Result<TreeBuilder, symfony_config::Error> {
        let tree_builder = TreeBuilder::new("foo")?;
        tree_builder
            .get_root_node()
            .children()
            .scalar_node("foo")?
            .default_value(Value::from("bar"))?
            .end()
            .scalar_node("vault_test_secret")?
            .default_value(Value::from(""))?
            .end()
            .end();
        Ok(tree_builder)
    }
}

/// `AppKernel` as the extension it is (`implements ExtensionInterface,
/// ConfigurationInterface`; alias `foo`, `load()` does nothing).
struct AppKernelExtension;

impl ExtensionInterface for AppKernelExtension {
    fn class(&self) -> &str {
        APP_KERNEL
    }

    fn load(&self, _configs: &[Value], _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }

    fn get_alias(&self) -> String {
        "foo".to_owned()
    }

    fn is_extension(&self) -> bool {
        false
    }

    fn get_configuration(
        &self,
        _config: &[Value],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some(Box::new(AppKernelConfiguration))
    }
}

/// `TestDumpExtension` (alias `test_dump`, a boolean `enabled` that
/// defaults to true; `load()` does nothing).
struct TestDumpExtension;

/// `TestDumpExtension::getConfigTreeBuilder()`.
struct TestDumpConfiguration;

impl ConfigurationInterface for TestDumpConfiguration {
    fn get_config_tree_builder(&self) -> std::result::Result<TreeBuilder, symfony_config::Error> {
        let tree_builder = TreeBuilder::new("test_dump")?;
        tree_builder
            .get_root_node()
            .children()
            .boolean_node("enabled")?
            .default_true()?
            .end()
            .end();
        Ok(tree_builder)
    }
}

impl ExtensionInterface for TestDumpExtension {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Extension\\TestDumpExtension"
    }

    fn load(&self, _configs: &[Value], _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }

    fn get_alias(&self) -> String {
        "test_dump".to_owned()
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn get_configuration(
        &self,
        _config: &[Value],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some(Box::new(TestDumpConfiguration))
    }
}

/// What a subclass of `AppKernel` adds to `build()`, after
/// `parent::build($container)`.
pub type KernelBuild = Arc<dyn Fn(&mut ContainerBuilder) -> Result<()> + Send + Sync>;

/// `class AppKernel extends Kernel implements ExtensionInterface,
/// ConfigurationInterface`, or a test's subclass of it.
pub struct AppKernelSubclass {
    /// The kernel's class: `AppKernel` or a test's subclass.
    class: &'static str,
    /// The subclass's `build()` steps.
    build: Option<KernelBuild>,
    /// `sys_get_temp_dir().'/'.$varDir`, where the cache and logs go.
    var_dir: String,
    test_case: String,
    root_config: String,
    /// What PHP gave for the test case.
    data: &'static Json,
    classes: Arc<ClassRegistry>,
    bundle_classes: BundleClasses,
}

impl AppKernelSubclass {
    /// `new AppKernel($varDir, $testCase, $rootConfig, $environment,
    /// $debug)`'s checks and fields, the var directory being `var_dir`.
    pub fn new(var_dir: &str, test_case: &str, root_config: &str) -> Result<Self> {
        let root = ROOT
            .as_deref()
            .ok_or_else(|| Error::logic("upstream/ is not fetched"))?;
        let project = format!("{root}/project");
        if !Path::new(&format!("{project}/{test_case}")).is_dir() {
            return Err(Error::invalid_argument(format!(
                "The test case \"{test_case}\" does not exist."
            )));
        }
        let mut root_config = root_config.to_owned();
        if !root_config.starts_with('/') {
            root_config = format!("{project}/{test_case}/{root_config}");
            if !Path::new(&root_config).exists() {
                return Err(Error::invalid_argument(format!(
                    "The root config \"{root_config}\" does not exist."
                )));
            }
        }
        let data = recording(test_case, &root_config).ok_or_else(|| {
            Error::logic(format!("The test case \"{test_case}\" is not recorded."))
        })?;
        {
            let _guard = INSTALL.lock().unwrap_or_else(PoisonError::into_inner);
            install(data);
        }
        let classes = classes(root, data);
        let bundle_classes = bundle_classes(data, &classes);
        Ok(Self {
            class: APP_KERNEL,
            build: None,
            var_dir: var_dir.to_owned(),
            test_case: test_case.to_owned(),
            root_config,
            data,
            classes: Arc::new(classes),
            bundle_classes,
        })
    }
}

impl AppKernelSubclass {
    /// The test's subclass `class` of `AppKernel`, whose `build()` also
    /// runs `build`.
    #[must_use]
    pub fn subclass(mut self, class: &'static str, build: Option<KernelBuild>) -> Self {
        self.class = class;
        self.build = build;
        self
    }
}

impl KernelSubclass for AppKernelSubclass {
    fn class(&self) -> &'static str {
        self.class
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            APP_KERNEL,
            "Symfony\\Component\\DependencyInjection\\Extension\\ExtensionInterface",
            "Symfony\\Component\\Config\\Definition\\ConfigurationInterface",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }

    /// `parent::getContainerClass().substr(md5($this->rootConfig), -16)`.
    fn get_container_class(&self, kernel: &AppKernel<Self>) -> Result<String> {
        use std::fmt::Write as _;

        let mut class = kernel.do_get_container_class()?;
        // The last 16 hexadecimal digits are the last 8 bytes.
        for byte in &Md5::digest(self.root_config.as_bytes())[8..] {
            let _ = write!(class, "{byte:02x}");
        }
        Ok(class)
    }

    /// `include $this->getProjectDir().'/'.$this->testCase.'/bundles.php'`:
    /// the file's `new <Bundle>()` lines, of which this port has
    /// `FrameworkBundle`, `SecurityBundle`, `TestBundle`, `ConfigDump`'s bundles
    /// (`functional_config_bundles`) and a `MercureBundle` stand-in
    /// (`functional_notifier`).
    fn register_bundles(&self, kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        let filename = format!("{}/{}/bundles.php", kernel.project_dir()?, self.test_case);
        if !Path::new(&filename).exists() {
            return Err(Error::new(
                ErrorKind::Other("RuntimeException".to_owned()),
                format!("The bundles file \"{filename}\" does not exist."),
            ));
        }
        let mut contents = std::fs::read_to_string(&filename)
            .map_err(|e| Error::logic(format!("{filename}: {e}")))?;
        // `return require __DIR__.'/../<test case>/bundles.php';`
        let required = contents
            .lines()
            .find_map(|line| line.strip_prefix("return require __DIR__.'"))
            .and_then(|line| line.strip_suffix("';"));
        if let Some(required) = required {
            let file = format!("{}/{}{required}", kernel.project_dir()?, self.test_case);
            contents =
                std::fs::read_to_string(&file).map_err(|e| Error::logic(format!("{file}: {e}")))?;
        }
        contents
            .lines()
            .filter_map(|line| line.trim().strip_prefix("new "))
            .map(|bundle| -> Result<Arc<dyn BundleInterface>> {
                match bundle.trim_end_matches(',') {
                    // `lint:xliff` reads the directory of the bundle, which
                    // is inside the program otherwise.
                    "FrameworkBundle()" if self.test_case == "TransDebug" => {
                        let root = ROOT.as_deref().unwrap_or_default();
                        Ok(Arc::new(
                            FrameworkBundle::new(platform(self.data))
                                .with_path(format!("{root}/vendor/symfony/framework-bundle")),
                        ))
                    }
                    "FrameworkBundle()" => Ok(Arc::new(FrameworkBundle::new(platform(self.data)))),
                    "TestBundle()" => Ok(Arc::new(TestBundle::bundle())),
                    "SecurityBundle()" => Ok(Arc::new(SecurityBundle::new())),
                    "TwigBundle()" => Ok(Arc::new(symfony_twig_bundle::TwigBundle::new())),
                    "LegacyBundle()" => Ok(Arc::new(LegacyBundle::bundle())),
                    "ModernBundle()" => Ok(Arc::new(ModernBundle::bundle())),
                    "MercureBundle()" => {
                        Ok(Arc::new(super::functional_notifier::MercureBundle::bundle()))
                    }
                    "RoutingConditionServiceBundle()" => {
                        Ok(Arc::new(RoutingConditionServiceBundle::bundle()))
                    }
                    other => match other.strip_suffix("()").and_then(ConfigBundle::named) {
                        Some(bundle) => Ok(Arc::new(bundle.bundle())),
                        None => Err(Error::logic(format!(
                            "{filename}: the bundle `new {other}` is not ported"
                        ))),
                    },
                }
            })
            .collect()
    }

    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        project_dir().ok_or_else(|| Error::logic("upstream/ is not fetched"))
    }

    fn get_cache_dir(&self, kernel: &AppKernel<Self>) -> Result<String> {
        Ok(format!(
            "{}/{}/cache/{}",
            self.var_dir,
            self.test_case,
            kernel.environment()
        ))
    }

    fn get_log_dir(&self, _kernel: &AppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/{}/logs", self.var_dir, self.test_case)))
    }

    /// `$loader->load($this->rootConfig)`.
    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        _container: &SharedContainer,
        loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        loader
            .load(&Value::from(self.root_config.as_str()), None)
            .map_err(|e| from_config_error(&e))?;
        Ok(())
    }

    fn build(&self, _kernel: &AppKernel<Self>, container: &mut ContainerBuilder) -> Result<()> {
        container.register("logger", Some("Psr\\Log\\NullLogger"))?;
        container.register_extension(Arc::new(TestDumpExtension));
        if let Some(build) = &self.build {
            build(container)?;
        }
        Ok(())
    }

    fn get_kernel_parameters(&self, kernel: &AppKernel<Self>) -> Result<PhpArray> {
        let mut parameters = kernel.parent_get_kernel_parameters()?;
        parameters.insert("kernel.test_case", Value::from(self.test_case.as_str()));
        Ok(parameters)
    }

    fn extension(&self, _kernel: &AppKernel<Self>) -> Option<Arc<dyn ExtensionInterface>> {
        Some(Arc::new(AppKernelExtension))
    }

    fn bundle_classes(&self) -> &BundleClasses {
        &self.bundle_classes
    }

    fn register_php_files(&self, loader: &PhpFileLoader) {
        if self.test_case == "ContainerDebug" {
            super::debug_autoconfiguration_command_test::register_php_files(
                loader,
                &self.root_config,
            );
        }
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// `abstract class AbstractWebTestCase extends WebTestCase`, for the test
/// class `class` (`static::class`).
pub struct AbstractWebTestCase {
    class: &'static str,
    /// `getKernelClass()`, and the `build()` steps of that subclass of
    /// `AppKernel`.
    kernel_class: &'static str,
    build: Option<KernelBuild>,
    /// Where `sys_get_temp_dir().'/'.static::getVarDir()` is here.
    var_dir: String,
    /// The options of the last `createKernel()`.
    kernel_options: Mutex<PhpArray>,
}

impl AbstractWebTestCase {
    /// The options of the last `createKernel()`.
    pub fn kernel_options(&self) -> PhpArray {
        self.kernel_options
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `getVarDir()`: `'FB'` and the test class's short name.
    pub fn get_var_dir(&self) -> String {
        format!("FB{}", self.class.rsplit('\\').next().unwrap_or_default())
    }
}

impl KernelTestCaseHooks for AbstractWebTestCase {
    fn class(&self) -> &'static str {
        self.class
    }

    fn get_kernel_class(&self, _test: &KernelTestCase<Self>) -> Result<String> {
        Ok(self.kernel_class.to_owned())
    }

    fn create_kernel(&self, test: &KernelTestCase<Self>, options: &PhpArray) -> Result<TestKernel> {
        self.kernel_options
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone_from(options);
        let option = |name: &str| {
            options
                .get(&php2rs_compatibility_tools::value::Key::from(name))
                .filter(|v| !matches!(v, Value::Null))
                .map(|v| {
                    v.to_php_string()
                        .map_or_default(|s| s.to_string_lossy().into_owned())
                })
        };
        let Some(test_case) = option("test_case") else {
            return Err(Error::invalid_argument(
                "The option \"test_case\" must be set.",
            ));
        };
        let root_config = option("root_config").unwrap_or_else(|| "config.yml".to_owned());
        let environment = option("environment")
            .unwrap_or_else(|| format!("{}{test_case}", self.get_var_dir()).to_lowercase());
        let debug = options
            .get(&php2rs_compatibility_tools::value::Key::from("debug"))
            .is_some_and(Value::is_truthy);
        // The kernel reads the test's `$_ENV`, `$_SERVER` and `getenv()`:
        // PHP's process has one of each.
        let kernel: TestKernel = AbstractKernel::with_globals(
            &environment,
            debug,
            Kernel::wrap(
                AppKernelSubclass::new(&self.var_dir, &test_case, &root_config)?
                    .subclass(self.kernel_class, self.build.clone()),
            ),
            test.globals_handle(),
        )?;
        Ok(kernel)
    }
}

/// A test case of `AbstractWebTestCase`.
pub type Case = WebTestCase<AbstractWebTestCase>;

/// Serializes the tests that set the recorded install's versions.
static INSTALL: Mutex<()> = Mutex::new(());

/// The test case `class`: `setUpBeforeClass()`, the test, then
/// `tearDown()` and `tearDownAfterClass()`; `name` keeps its var
/// directory apart from the other tests'. Skips (`None`) when upstream is
/// not fetched.
pub fn with_test_case<R>(
    class: &'static str,
    name: &str,
    test: impl FnOnce(&WebTestCase<AbstractWebTestCase>) -> R,
) -> Option<R> {
    with_kernel_test_case(class, name, APP_KERNEL, |_| None, test)
}

/// [`with_test_case`] for a test class whose `getKernelClass()` is the
/// subclass `kernel_class` of `AppKernel`, which adds the `build()` steps
/// `build` gives for the test's var directory.
pub fn with_kernel_test_case<R>(
    class: &'static str,
    name: &str,
    kernel_class: &'static str,
    build: impl FnOnce(&str) -> Option<KernelBuild>,
    test: impl FnOnce(&WebTestCase<AbstractWebTestCase>) -> R,
) -> Option<R> {
    // A directory of the call's own: the cases of one test (rstest) run
    // at the same time, and each deletes its directory when it ends.
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    project_dir()?;
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let var_dir = std::env::temp_dir()
        .join(format!(
            "FB-{}-{name}-{}-{call}",
            class.rsplit('\\').next().unwrap_or_default(),
            std::process::id()
        ))
        .to_string_lossy()
        .replace('\\', "/");
    // `deleteTmpDir()`
    let _ = std::fs::remove_dir_all(&var_dir);
    let globals = Arc::new(Mutex::new(Globals::from_process(false)));
    let case = WebTestCase::new(KernelTestCase::with_globals(
        AbstractWebTestCase {
            class,
            kernel_class,
            build: build(&var_dir),
            var_dir: var_dir.clone(),
            kernel_options: Mutex::new(PhpArray::new()),
        },
        globals,
    ));
    let result = test(&case);
    case.tear_down().expect("tearDown");
    let _ = std::fs::remove_dir_all(&var_dir);
    Some(result)
}

/// The ids of the services a booted container holds, public then
/// private, over the ids of `ids`.
pub fn booted(container: &dyn ContainerInterface, ids: &[String]) -> (Vec<String>, Vec<String>) {
    let protected = container.as_container().expect("a Container");
    let mut services: Vec<String> = ids
        .iter()
        .filter(|id| protected.has_service(id))
        .cloned()
        .collect();
    services.sort();
    let mut privates: Vec<String> = ids
        .iter()
        .filter(|id| protected.has_private(id))
        .cloned()
        .collect();
    privates.sort();
    (services, privates)
}
