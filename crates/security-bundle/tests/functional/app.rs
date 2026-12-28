//! `SecurityBundle`'s functional test kernel and test case:
//! `Tests/Functional/app/AppKernel.php` and
//! `Tests/Functional/AbstractWebTestCase.php`, on the class registry PHP's
//! autoloader gave when it booted the kernel for the test class
//! (`data/functional/<test class>.json`, `scripts/record.sh
//! security-bundle-functional-kernel`) with the Rust constructors of the
//! run-time classes and of the test bundles' services (`bundles.rs`).
//!
//! The kernel's project directory is a copy of upstream's `app/`
//! (`AppKernel.php` is not needed: the kernel is here), made under the
//! system's temporary directory; the tests skip, with a note on stderr,
//! when `upstream/` is not fetched. Each test gets its own var directory,
//! since Rust runs the tests at the same time; the environment's name is
//! still made from upstream's var directory name.
//!
//! Upstream: symfony/security-bundle Tests/Functional/app/AppKernel.php Tests/Functional/AbstractWebTestCase.php

use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use md5::{Digest as _, Md5};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_security_bundle::SecurityBundle;
use serde_json::Value as Json;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{
    ClassRegistry, FunctionMetadata, Implementation,
};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::kernel::{
    AbstractKernel, BundleClasses, BundleInterface, SERVICES_BUNDLE, ServicesBundle,
};
use symfony_dependency_injection::loader::{SharedContainer, from_config_error};
use symfony_dependency_injection::recorded_classes;
use symfony_dotenv::Globals;
use symfony_framework_bundle::FrameworkBundle;
use symfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_framework_bundle::test::{
    KernelTestCase, KernelTestCaseHooks, TestKernel, WebTestCase,
};
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelMethods as _, KernelSubclass};

use super::bundles;

/// `Symfony\Bundle\SecurityBundle\Tests\Functional\app\AppKernel`.
pub const APP_KERNEL: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\app\\AppKernel";

/// The test classes PHP's recordings are of, by the file name of their
/// recording.
const RECORDINGS: [(&str, &str); 24] = [
    (
        "ExpressionLanguageProviderTest",
        include_str!("../data/functional/ExpressionLanguageProviderTest.json"),
    ),
    (
        "IsGrantedTest",
        include_str!("../data/functional/IsGrantedTest.json"),
    ),
    (
        "OidcBackChannelLogoutTest",
        include_str!("../data/functional/OidcBackChannelLogoutTest.json"),
    ),
    (
        "OidcLoginRouteLoaderTest",
        include_str!("../data/functional/OidcLoginRouteLoaderTest.json"),
    ),
    (
        "JsonLoginLdapTest",
        include_str!("../data/functional/JsonLoginLdapTest.json"),
    ),
    (
        "FormLoginTest",
        include_str!("../data/functional/FormLoginTest.json"),
    ),
    (
        "AuthenticationCommencingTest",
        include_str!("../data/functional/AuthenticationCommencingTest.json"),
    ),
    (
        "SecurityRoutingIntegrationTest",
        include_str!("../data/functional/SecurityRoutingIntegrationTest.json"),
    ),
    (
        "LocalizedRoutesAsPathTest",
        include_str!("../data/functional/LocalizedRoutesAsPathTest.json"),
    ),
    (
        "CsrfFormLoginTest",
        include_str!("../data/functional/CsrfFormLoginTest.json"),
    ),
    (
        "SwitchUserTest",
        include_str!("../data/functional/SwitchUserTest.json"),
    ),
    (
        "AccessTokenTest",
        include_str!("../data/functional/AccessTokenTest.json"),
    ),
    (
        "SecurityTest",
        include_str!("../data/functional/SecurityTest.json"),
    ),
    (
        "AuthenticatorTest",
        include_str!("../data/functional/AuthenticatorTest.json"),
    ),
    (
        "RememberMeTest",
        include_str!("../data/functional/RememberMeTest.json"),
    ),
    (
        "PreAuthenticatedTest",
        include_str!("../data/functional/PreAuthenticatedTest.json"),
    ),
    (
        "LoginLinkAuthenticationTest",
        include_str!("../data/functional/LoginLinkAuthenticationTest.json"),
    ),
    (
        "JsonLoginTest",
        include_str!("../data/functional/JsonLoginTest.json"),
    ),
    (
        "MissingUserProviderTest",
        include_str!("../data/functional/MissingUserProviderTest.json"),
    ),
    (
        "AutowiringTypesTest",
        include_str!("../data/functional/AutowiringTypesTest.json"),
    ),
    (
        "EventAliasTest",
        include_str!("../data/functional/EventAliasTest.json"),
    ),
    (
        "FirewallEntryPointTest",
        include_str!("../data/functional/FirewallEntryPointTest.json"),
    ),
    (
        "LogoutTest",
        include_str!("../data/functional/LogoutTest.json"),
    ),
    (
        "RememberMeCookieTest",
        include_str!("../data/functional/RememberMeCookieTest.json"),
    ),
];

/// The parsed recordings, by test class.
static DATA: LazyLock<Vec<(&'static str, Json)>> = LazyLock::new(|| {
    RECORDINGS
        .iter()
        .map(|(name, json)| (*name, serde_json::from_str(json).expect("a recording")))
        .collect()
});

/// What PHP gave for the test class `class` (its short name,
/// `data/functional/<class>.json`), if it was recorded.
pub fn data(class: &str) -> Option<&'static Json> {
    let short = class.rsplit('\\').next().unwrap_or_default();
    DATA.iter()
        .find(|(name, _)| *name == short)
        .map(|(_, data)| data)
}

/// Upstream's `Tests/Functional/app`.
const UPSTREAM_APP: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../upstream/symfony/security-bundle/Tests/Functional/app"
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
        "symfony-rs-security-functional-{}",
        std::process::id()
    ));
    let project = dir.join("project");
    for entry in std::fs::read_dir(source).expect("read_dir") {
        let entry = entry.expect("entry");
        if entry.file_type().expect("file type").is_dir() {
            copy_dir(&entry.path(), &project.join(entry.file_name()));
        }
    }
    let real = symfony_finder::fs::realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    Some(String::from_utf8_lossy(&real).replace('\\', "/"))
});

/// Copies the directory `from` to `to`.
pub fn copy_dir(from: &Path, to: &Path) {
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
    installed_earlier(to);
}

/// Dates a file or a directory one minute back, as an installed one is
/// older than the containers built from it: a resource changed in the
/// second a cache is built in is not fresh (symfony/config 8.2). Windows
/// opens no directory this way.
fn installed_earlier(path: &Path) {
    let earlier = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    let file = if path.is_dir() {
        std::fs::File::open(path)
    } else {
        std::fs::File::options().write(true).open(path)
    };
    if let Ok(file) = file {
        let _ = file.set_modified(earlier);
    }
}

/// `ROOT/project`, the kernel's project directory, if upstream is fetched.
pub fn project_dir() -> Option<String> {
    ROOT.as_ref().map(|root| format!("{root}/project"))
}

/// `ROOT`, with the installed packages' files a kernel reads
/// ([`validator_files`], [`resource_dirs`]) for the classes of `data`;
/// `None` when `upstream/` is not fetched.
pub fn vendor_root(data: &Json) -> Option<&'static str> {
    let root = ROOT.as_deref()?;
    install_files(root, data);
    Some(root)
}

/// [`validator_files`] and [`resource_dirs`]. One test installs at a
/// time, and each file is written one time only: a kernel of another test
/// must not see, or watch, a directory that is only half there.
fn install_files(root: &str, data: &Json) {
    static INSTALLING: Mutex<()> = Mutex::new(());
    let _installing = INSTALLING.lock().unwrap_or_else(PoisonError::into_inner);
    validator_files(root, data);
    resource_dirs(root);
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
    installed_earlier(Path::new(&dir));
}

/// The resource directories of the installed packages that a kernel
/// reads (upstream's, as installed): the translations of
/// symfony/validator, symfony/form and symfony/security-core, which the
/// translator registers, the test bundles' resources, and the views of
/// symfony/twig-bridge (the form themes' directory, which `TwigBundle`
/// adds to the loader).
fn resource_dirs(root: &str) {
    let upstream = Path::new(UPSTREAM_APP).join("../../../..");
    for (package, dir) in [
        ("validator", "Resources/translations"),
        ("form", "Resources/translations"),
        ("security-core", "Resources/translations"),
        ("security-bundle", "Tests/Functional/Bundle"),
        ("twig-bridge", "Resources/views"),
    ] {
        let source = upstream.join(format!("{package}/{dir}"));
        let target = format!("{root}/vendor/symfony/{package}/{dir}");
        if source.is_dir() && !Path::new(&target).is_dir() {
            copy_dir(&source, Path::new(&target));
        }
    }
}

/// The bundles `FrameworkBundle` requires, those of the components as PHP
/// declared them (`registry`).
fn bundle_classes(data: &Json, registry: &ClassRegistry) -> BundleClasses {
    let framework_platform = platform(data);
    let bundle_classes = BundleClasses::new()
        .with(SERVICES_BUNDLE, Vec::new(), || {
            Arc::new(ServicesBundle::bundle())
        })
        .with(
            FrameworkBundle::CLASS,
            FrameworkBundle::required_bundles(),
            move || Arc::new(FrameworkBundle::new(framework_platform.clone())),
        );
    FrameworkBundle::installed_component_bundles(bundle_classes, registry)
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

/// The classes of web-token/jwt-library that the bundle's services use,
/// in the namespace `Jose\Component`.
const JOSE_CLASSES: &[&str] = &[
    "Core\\Algorithm",
    "Core\\AlgorithmManager",
    "Core\\AlgorithmManagerFactory",
    "Core\\JWK",
    "Core\\JWKSet",
    "Encryption\\Algorithm\\ContentEncryption\\A128CBCHS256",
    "Encryption\\Algorithm\\ContentEncryption\\A128GCM",
    "Encryption\\Algorithm\\ContentEncryption\\A192CBCHS384",
    "Encryption\\Algorithm\\ContentEncryption\\A192GCM",
    "Encryption\\Algorithm\\ContentEncryption\\A256CBCHS512",
    "Encryption\\Algorithm\\ContentEncryption\\A256GCM",
    "Encryption\\Algorithm\\KeyEncryption\\ECDHES",
    "Encryption\\Algorithm\\KeyEncryption\\ECDHSS",
    "Encryption\\Algorithm\\KeyEncryption\\RSAOAEP",
    "Signature\\Algorithm\\ES256",
    "Signature\\Algorithm\\ES384",
    "Signature\\Algorithm\\ES512",
    "Signature\\Algorithm\\PS256",
    "Signature\\Algorithm\\PS384",
    "Signature\\Algorithm\\PS512",
    "Signature\\Algorithm\\RS256",
    "Signature\\Algorithm\\RS384",
    "Signature\\Algorithm\\RS512",
];

/// The classes PHP declared, with the Rust constructors of the run-time
/// classes and of the test bundles' services.
fn classes(root: &str, data: &Json) -> ClassRegistry {
    let mut registry = recorded_classes::registry(&data["classes"], root);
    install_files(root, data);
    let run_time_classes = symfony_framework_bundle::run_time_classes();
    registry.adopt_implementations(&run_time_classes);
    symfony_bundle_test::declare_later_classes(&mut registry, &run_time_classes);
    let security_classes = php2rs_rustfony_security_bundle::run_time_classes();
    registry.adopt_implementations(&security_classes);
    symfony_bundle_test::declare_later_classes(&mut registry, &security_classes);
    // web-token/jwt-library is installed; PHP loads its classes only when
    // the extension or a service needs them.
    for class in JOSE_CLASSES {
        let class = format!("Jose\\Component\\{class}");
        if registry.class(&class).is_none()
            && let Some(declared) = security_classes.class(&class)
        {
            registry.add_class((*declared).clone());
        }
    }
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
    bundles::register_services(&mut registry);
    // PHP's internal functions, which reflection and `is_callable()` know
    // without an autoloader.
    for name in data["functions"].as_array().expect("functions") {
        let name = name.as_str().expect("a function name");
        if registry.function(name).is_none() {
            registry.add_function(FunctionMetadata {
                name: name.to_owned(),
                ..FunctionMetadata::default()
            });
        }
    }
    // PHP's built-in `current($array)`, the factory of the argument
    // locators' entries that are not references.
    registry.add_function(FunctionMetadata {
        name: "current".to_owned(),
        implementation: Some(Implementation::new(|arguments| {
            Ok(match arguments.get(&Key::Int(0)) {
                Some(Value::Array(array)) => array
                    .iter()
                    .next()
                    .map_or(Value::Bool(false), |(_, v)| v.clone()),
                _ => Value::Null,
            })
        })),
        ..FunctionMetadata::default()
    });
    symfony_dependency_injection::closure::register_classes(&mut registry);
    registry
}

/// `class AppKernel extends Kernel`.
pub struct AppKernelSubclass {
    /// `sys_get_temp_dir().'/'.$varDir`, where the cache and logs go.
    var_dir: String,
    test_case: String,
    /// `$rootConfig`: the absolute paths of the root configs.
    root_config: Vec<String>,
    /// What PHP gave for the test class.
    data: &'static Json,
    classes: Arc<ClassRegistry>,
    bundle_classes: BundleClasses,
}

impl AppKernelSubclass {
    /// `new AppKernel($varDir, $testCase, $rootConfig, $environment,
    /// $debug)`'s checks and fields, the var directory being `var_dir`,
    /// on the recording `data`.
    pub fn new(
        var_dir: &str,
        test_case: &str,
        root_configs: &[String],
        data: &'static Json,
    ) -> Result<Self> {
        let root = ROOT
            .as_deref()
            .ok_or_else(|| Error::logic("upstream/ is not fetched"))?;
        let project = format!("{root}/project");
        if !Path::new(&format!("{project}/{test_case}")).is_dir() {
            return Err(Error::invalid_argument(format!(
                "The test case \"{test_case}\" does not exist."
            )));
        }
        let mut root_config = Vec::with_capacity(root_configs.len());
        for config in root_configs {
            let mut config = config.clone();
            if !config.starts_with('/') {
                config = format!("{project}/{test_case}/{config}");
                if !Path::new(&config).is_file() {
                    return Err(Error::invalid_argument(format!(
                        "The root config \"{config}\" does not exist."
                    )));
                }
            }
            root_config.push(config);
        }
        {
            let _guard = INSTALL.lock().unwrap_or_else(PoisonError::into_inner);
            install(data);
        }
        let classes = classes(root, data);
        let bundle_classes = bundle_classes(data, &classes);
        Ok(Self {
            var_dir: var_dir.to_owned(),
            test_case: test_case.to_owned(),
            root_config,
            data,
            classes: Arc::new(classes),
            bundle_classes,
        })
    }
}

impl KernelSubclass for AppKernelSubclass {
    fn class(&self) -> &'static str {
        APP_KERNEL
    }

    fn instance_of(&self, class: &str) -> bool {
        APP_KERNEL.eq_ignore_ascii_case(class.trim_start_matches('\\'))
    }

    /// `parent::getContainerClass().substr(md5(implode('',
    /// $this->rootConfig)), -16)`.
    fn get_container_class(&self, kernel: &AppKernel<Self>) -> Result<String> {
        use std::fmt::Write as _;

        let mut class = kernel.do_get_container_class()?;
        // The last 16 hexadecimal digits are the last 8 bytes.
        for byte in &Md5::digest(self.root_config.concat().as_bytes())[8..] {
            let _ = write!(class, "{byte:02x}");
        }
        Ok(class)
    }

    /// `include $this->getProjectDir().'/'.$this->testCase.'/bundles.php'`:
    /// the file's `new <Bundle>()` lines.
    fn register_bundles(&self, kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        let filename = format!("{}/{}/bundles.php", kernel.project_dir()?, self.test_case);
        if !Path::new(&filename).is_file() {
            return Err(Error::new(
                ErrorKind::Other("RuntimeException".to_owned()),
                format!("The bundles file \"{filename}\" does not exist."),
            ));
        }
        let contents = std::fs::read_to_string(&filename)
            .map_err(|e| Error::logic(format!("{filename}: {e}")))?;
        contents
            .lines()
            .filter_map(|line| line.trim().strip_prefix("new "))
            .map(|bundle| -> Result<Arc<dyn BundleInterface>> {
                match bundle.trim_end_matches(',') {
                    "FrameworkBundle()" => Ok(Arc::new(FrameworkBundle::new(platform(self.data)))),
                    "SecurityBundle()" => Ok(Arc::new(SecurityBundle::new())),
                    "TwigBundle()" => Ok(Arc::new(symfony_twig_bundle::TwigBundle::new())),
                    other => other
                        .strip_suffix("()")
                        .and_then(bundles::named)
                        .ok_or_else(|| {
                            Error::logic(format!(
                                "{filename}: the bundle `new {other}` is not ported"
                            ))
                        }),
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

    /// `$loader->load($config)` for each root config.
    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        _container: &SharedContainer,
        loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        for config in &self.root_config {
            loader
                .load(&Value::from(config.as_str()), None)
                .map_err(|e| from_config_error(&e))?;
        }
        Ok(())
    }

    fn build(&self, _kernel: &AppKernel<Self>, _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }

    fn get_kernel_parameters(&self, kernel: &AppKernel<Self>) -> Result<PhpArray> {
        let mut parameters = kernel.parent_get_kernel_parameters()?;
        parameters.insert("kernel.test_case", Value::from(self.test_case.as_str()));
        Ok(parameters)
    }

    fn bundle_classes(&self) -> &BundleClasses {
        &self.bundle_classes
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// `abstract class AbstractWebTestCase extends WebTestCase`, for the test
/// class `class` (`static::class`).
pub struct AbstractWebTestCase {
    class: &'static str,
    /// Where `sys_get_temp_dir().'/'.static::getVarDir()` is here.
    var_dir: String,
}

impl AbstractWebTestCase {
    /// `getVarDir()`: `'SB'` and the test class's short name.
    pub fn get_var_dir(&self) -> String {
        format!("SB{}", self.class.rsplit('\\').next().unwrap_or_default())
    }
}

impl KernelTestCaseHooks for AbstractWebTestCase {
    fn class(&self) -> &'static str {
        self.class
    }

    fn get_kernel_class(&self, _test: &KernelTestCase<Self>) -> Result<String> {
        Ok(APP_KERNEL.to_owned())
    }

    fn create_kernel(&self, test: &KernelTestCase<Self>, options: &PhpArray) -> Result<TestKernel> {
        let option = |name: &str| {
            options
                .get(&Key::from(name))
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
        // `(array) $rootConfig`.
        let root_config = match options.get(&Key::from("root_config")) {
            Some(Value::Array(configs)) => configs
                .values()
                .map(|c| {
                    c.to_php_string()
                        .map_or_default(|s| s.to_string_lossy().into_owned())
                })
                .collect(),
            _ => vec![option("root_config").unwrap_or_else(|| "config.yml".to_owned())],
        };
        let environment = option("environment")
            .unwrap_or_else(|| format!("{}{test_case}", self.get_var_dir()).to_lowercase());
        let debug = options
            .get(&Key::from("debug"))
            .is_some_and(Value::is_truthy);
        let data = data(self.class)
            .ok_or_else(|| Error::logic(format!("{} is not recorded", self.class)))?;
        // The kernel reads the test's `$_ENV`, `$_SERVER` and `getenv()`:
        // PHP's process has one of each.
        let kernel: TestKernel = AbstractKernel::with_globals(
            &environment,
            debug,
            Kernel::wrap(AppKernelSubclass::new(
                &self.var_dir,
                &test_case,
                &root_config,
                data,
            )?),
            test.globals_handle(),
        )?;
        Ok(kernel)
    }
}

/// A test case of `AbstractWebTestCase`.
pub type Case = WebTestCase<AbstractWebTestCase>;

/// Serializes the tests that set the recorded install's versions.
static INSTALL: Mutex<()> = Mutex::new(());

/// The test class `class`: `setUpBeforeClass()`, the test, then
/// `tearDown()` and `tearDownAfterClass()`; `name` keeps its var
/// directory apart from the other tests'. Skips (`None`) when upstream is
/// not fetched.
pub fn with_test_case<R>(
    class: &'static str,
    name: &str,
    test: impl FnOnce(&Case) -> R,
) -> Option<R> {
    project_dir()?;
    let var_dir = std::env::temp_dir()
        .join(format!(
            "SB-{}-{name}-{}",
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
            var_dir: var_dir.clone(),
        },
        globals,
    ));
    let result = test(&case);
    case.tear_down().expect("tearDown");
    let _ = std::fs::remove_dir_all(&var_dir);
    Some(result)
}
