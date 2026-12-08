//! Port of Symfony\Bundle\FrameworkBundle\Tests\Kernel\MicroKernelTraitTest.php:
//! the tests that do not boot a kernel.
//! Booting one warms the cache through `cache_warmer`, which creates
//! services `ContainerBuilder` leaves to the emitted container; those
//! tests are pending (`kernel_recorded.rs` compiles such a kernel).
//!
//! Upstream: symfony/framework-bundle Tests/Kernel/MicroKernelTraitTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::{PhpArray, Value, php_array};
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractKernel, BundleClasses, BundleInterface, KernelInterface as _, KernelSubclass as _,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{ClosureLoader, SharedContainer};
use symfony_dotenv::Globals;
use symfony_framework_bundle::FrameworkBundle;
use symfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use symfony_http_kernel::kernel::Kernel;

/// A directory under the system's temporary one, removed when dropped.
struct TempDir(String);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir()
            .join(format!("{name}-{}", std::process::id()))
            .to_string_lossy()
            .replace('\\', "/");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `$_SERVER` holding `server`.
fn globals(server: &[(&str, &str)]) -> Arc<Mutex<Globals>> {
    let mut globals = Globals::new();
    for (name, value) in server {
        globals.server.insert(*name, Value::from(*value));
    }
    Arc::new(Mutex::new(globals))
}

fn kernel<K: MicroKernelSubclass>(
    environment: &str,
    subclass: K,
    server: &[(&str, &str)],
) -> Arc<MicroAppKernel<K>> {
    AbstractKernel::with_globals(
        environment,
        false,
        Kernel::wrap(MicroKernel::new(subclass)),
        globals(server),
    )
    .unwrap()
}

/// `$kernel->getKernelParameters()`.
fn parameters<K: MicroKernelSubclass>(kernel: &MicroAppKernel<K>) -> Result<PhpArray> {
    kernel.subclass().get_kernel_parameters(kernel)
}

/// `ConcreteMicroKernel`: its cache directory, and the configuration
/// directory in it.
struct ConcreteMicroKernel {
    cache_dir: String,
    bundles_file: Option<PhpArray>,
}

impl ConcreteMicroKernel {
    fn new(dir: &TempDir) -> Self {
        Self {
            cache_dir: dir.0.clone(),
            bundles_file: None,
        }
    }
}

impl MicroKernelSubclass for ConcreteMicroKernel {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\ConcreteMicroKernel"
    }

    /// PHP finds the package's root (its `composer.json`) from the
    /// kernel's file; no test asserts it.
    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.cache_dir.clone())
    }

    fn get_cache_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.cache_dir.clone())
    }

    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(self.cache_dir.clone()))
    }

    fn get_config_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!("{}/config", self.cache_dir))
    }

    /// symfony/console is installed.
    fn bundle_classes(&self) -> BundleClasses {
        BundleClasses::new().with(
            symfony_console_dependency_injection::CONSOLE_BUNDLE,
            symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
            || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
        )
    }

    fn bundles_file(&self, _path: &str) -> Option<PhpArray> {
        self.bundles_file.clone()
    }

    /// `configureContainer(ContainerBuilder $c, LoaderInterface $loader)`.
    fn configure_container_type(&self) -> Option<&'static str> {
        Some("Symfony\\Component\\DependencyInjection\\ContainerBuilder")
    }

    fn configure_container(
        &self,
        _kernel: &MicroAppKernel<Self>,
        _container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        builder: &SharedContainer,
    ) -> Result<()> {
        let mut c = builder.lock().unwrap_or_else(PoisonError::into_inner);
        c.register("logger", Some("Psr\\Log\\NullLogger"))?;
        c.load_from_extension("framework", Some(php_array!["secret" => "$ecret"]))?;

        c.set_parameter("halloween", "Have a great day!")?;
        c.register("halloween", Some("stdClass"))?.set_public(true);
        Ok(())
    }
}

#[test]
fn testGetShareDirDisabledByEnv() {
    let dir = TempDir::new("sf_micro_kernel_share_off");
    let kernel = kernel(
        "test",
        ConcreteMicroKernel::new(&dir),
        &[("APP_SHARE_DIR", "false")],
    );

    assert_eq!(None, kernel.get_share_dir());

    let parameters = parameters(&kernel).unwrap();
    assert!(parameters.get(&"kernel.share_dir".into()).is_none());
}

#[test]
fn testGetShareDirCustomPathFromEnv() {
    let dir = TempDir::new("sf_micro_kernel_share_env");
    // sys_get_temp_dir(): no trailing separator.
    let temp = std::env::temp_dir()
        .to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_owned();
    let kernel = kernel(
        "test",
        ConcreteMicroKernel::new(&dir),
        &[("APP_SHARE_DIR", temp.as_str())],
    );

    let expected = format!("{}/test", temp.trim_end_matches('/'));
    assert_eq!(Some(expected.clone()), kernel.get_share_dir());

    let parameters = parameters(&kernel).unwrap();
    let share_dir = parameters
        .get(&"kernel.share_dir".into())
        .and_then(Value::to_php_string)
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap();
    let realpath = |p: &str| std::fs::canonicalize(p).ok();
    assert_eq!(realpath(&expected), realpath(&share_dir));
}

/// The mock `framework` extension.
struct FrameworkExtensionMock;

impl ExtensionInterface for FrameworkExtensionMock {
    fn load(&self, _configs: &[PhpArray], _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }

    fn class(&self) -> &'static str {
        "Mock_ExtensionInterface"
    }

    fn get_alias(&self) -> String {
        "framework".to_owned()
    }
}

#[test]
fn testRoutingRouteLoaderTagIsAdded() {
    let dir = TempDir::new("sf_micro_kernel_route_loader");
    let mut container = ContainerBuilder::new();
    container.register_extension(Arc::new(FrameworkExtensionMock));
    let container: SharedContainer = Arc::new(Mutex::new(container));
    let kernel = kernel("test", ConcreteMicroKernel::new(&dir), &[]);
    let loader: Arc<dyn LoaderInterface> = ClosureLoader::new(container.clone(), None);

    kernel
        .subclass()
        .register_container_configuration(&kernel, &container, &loader)
        .unwrap();

    let container = container.lock().unwrap();
    let definition = container.get_definition("kernel").unwrap();
    assert!(definition.has_tag("routing.route_loader"));
}

#[test]
fn testGetKernelParameters() {
    let dir = TempDir::new("sf_micro_kernel_parameters");
    let kernel = kernel("test", ConcreteMicroKernel::new(&dir), &[]);

    let parameters = parameters(&kernel).unwrap();

    assert_eq!(
        Some(&Value::from(format!("{}/config", dir.0))),
        parameters.get(&".kernel.config_dir".into())
    );
    assert_eq!(
        Some(&Value::from("UTF-8")),
        parameters.get(&"kernel.charset".into())
    );
    assert_eq!(
        Some(&Value::Array(PhpArray::list([Value::from("test")]))),
        parameters.get(&".container.known_envs".into())
    );
    assert_eq!(
        Some(&Value::Array(php_array![
            FrameworkBundle::CLASS => php_array!["all" => true],
        ])),
        parameters.get(&".kernel.bundles_definition".into())
    );
}

#[test]
fn testGetKernelParametersPopulatesBundleMetadataNamespace() {
    let dir = TempDir::new("sf_micro_kernel_namespace");
    let kernel = kernel("test", ConcreteMicroKernel::new(&dir), &[]);

    kernel.subclass().initialize_bundles(&kernel).unwrap();

    let parameters = parameters(&kernel).unwrap();

    let Some(Value::Array(metadata)) = parameters.get(&"kernel.bundles_metadata".into()) else {
        panic!("kernel.bundles_metadata");
    };
    let Some(Value::Array(framework)) = metadata.get(&"FrameworkBundle".into()) else {
        panic!("FrameworkBundle");
    };
    assert_eq!(
        Some(&Value::from("Symfony\\Bundle\\FrameworkBundle")),
        framework.get(&"namespace".into())
    );
    assert!(framework.get(&"path".into()).is_some());
}

#[test]
fn testGetKernelParametersWithBundlesFile() {
    let dir = TempDir::new("sf_micro_kernel_bundles_file");
    let config_dir = format!("{}/config", dir.0);
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::write(
        format!("{config_dir}/bundles.php"),
        "<?php\nreturn [\n    'Symfony\\Bundle\\FrameworkBundle\\FrameworkBundle' => ['all' => true],\n    'TestBundle' => ['test' => true, 'dev' => true],\n];",
    )
    .unwrap();
    let mut subclass = ConcreteMicroKernel::new(&dir);
    // What `require` of that file returns.
    subclass.bundles_file = Some(php_array![
        FrameworkBundle::CLASS => php_array!["all" => true],
        "TestBundle" => php_array!["test" => true, "dev" => true],
    ]);
    let kernel = kernel("test", subclass, &[]);

    let parameters = parameters(&kernel).unwrap();

    assert_eq!(
        Some(&Value::Array(PhpArray::list([
            Value::from("test"),
            Value::from("dev"),
        ]))),
        parameters.get(&".container.known_envs".into())
    );
    assert_eq!(
        Some(&Value::Array(php_array![
            "Symfony\\Component\\DependencyInjection\\Kernel\\ServicesBundle" => php_array!["all" => true],
            "Symfony\\Component\\Console\\ConsoleBundle" => php_array!["all" => true],
            FrameworkBundle::CLASS => php_array!["all" => true],
            "TestBundle" => php_array!["test" => true, "dev" => true],
        ])),
        parameters.get(&".kernel.bundles_definition".into())
    );
}

/// `AllowedEnvsKernel`.
struct AllowedEnvsKernel {
    allowed_envs: Vec<String>,
    temp_dir: String,
}

impl MicroKernelSubclass for AllowedEnvsKernel {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\AllowedEnvsKernel"
    }

    fn get_allowed_envs(&self) -> Vec<String> {
        self.allowed_envs.clone()
    }

    /// PHP finds the package's root (its `composer.json`) from the
    /// kernel's file; no test asserts it.
    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.temp_dir.clone())
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(Vec::new())
    }

    fn get_cache_dir(&self, kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!(
            "{}/sf_allowed_envs_kernel/{}",
            self.temp_dir,
            kernel.environment()
        ))
    }
}

fn allowed_envs_kernel(environment: &str, dir: &TempDir) -> Arc<MicroAppKernel<AllowedEnvsKernel>> {
    kernel(
        environment,
        AllowedEnvsKernel {
            allowed_envs: vec!["dev".to_owned(), "test".to_owned(), "prod".to_owned()],
            temp_dir: dir.0.clone(),
        },
        &[],
    )
}

#[test]
fn testAllowedEnvsRestrictsKnownEnvs() {
    let dir = TempDir::new("sf_allowed_envs_prod");
    let kernel = allowed_envs_kernel("prod", &dir);

    let parameters = parameters(&kernel).unwrap();

    assert_eq!(
        Some(&Value::Array(PhpArray::list([
            Value::from("dev"),
            Value::from("test"),
            Value::from("prod"),
        ]))),
        parameters.get(&".container.known_envs".into())
    );
}

#[test]
fn testAllowedEnvsThrowsWhenCurrentEnvNotAllowed() {
    let dir = TempDir::new("sf_allowed_envs_staging");
    let kernel = allowed_envs_kernel("staging", &dir);

    let error = parameters(&kernel).unwrap_err();

    assert_eq!("InvalidArgumentException", error.class());
    assert_eq!(
        "The environment \"staging\" is not registered as allowed by \"Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\AllowedEnvsKernel::getAllowedEnvs()\".",
        error.message()
    );
}

/// `EnvDirKernel`.
struct EnvDirKernel {
    project_dir: String,
}

impl MicroKernelSubclass for EnvDirKernel {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Kernel\\EnvDirKernel"
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.project_dir.clone())
    }
}

#[test]
fn testRelativeEnvDirsAreResolvedFromProjectDir() {
    let project_dir = std::env::temp_dir()
        .join("sf_env_dir_kernel")
        .to_string_lossy()
        .replace('\\', "/");
    let kernel = kernel(
        "test",
        EnvDirKernel {
            project_dir: project_dir.clone(),
        },
        &[
            ("APP_CACHE_DIR", "var/custom-cache"),
            ("APP_BUILD_DIR", "var/custom-build"),
            ("APP_SHARE_DIR", "var/custom-share"),
        ],
    );

    assert_eq!(
        format!("{project_dir}/var/custom-cache/test"),
        kernel.get_cache_dir()
    );
    assert_eq!(
        format!("{project_dir}/var/custom-build/test"),
        kernel.get_build_dir()
    );
    assert_eq!(
        Some(format!("{project_dir}/var/custom-share/test")),
        kernel.get_share_dir()
    );
}

/// `registerBundles()` without a bundles file gives `FrameworkBundle`.
#[test]
fn register_bundles_without_a_bundles_file_gives_the_framework_bundle() {
    let dir = TempDir::new("sf_micro_kernel_register_bundles");
    let kernel = kernel("test", ConcreteMicroKernel::new(&dir), &[]);

    let bundles = kernel.subclass().register_bundles(&kernel).unwrap();

    assert_eq!(
        vec![FrameworkBundle::CLASS.to_owned()],
        bundles
            .iter()
            .map(|b| b.class().to_owned())
            .collect::<Vec<_>>()
    );
}

/// `getLogDir()`: `$_SERVER['APP_LOG_DIR']` as it is, else the project's
/// `var/log` (`Kernel`'s).
#[test]
fn get_log_dir_reads_app_log_dir() {
    let with_env = kernel(
        "test",
        EnvDirKernel {
            project_dir: "/project".to_owned(),
        },
        &[("APP_LOG_DIR", "relative/logs")],
    );
    assert_eq!(Some("relative/logs".to_owned()), with_env.get_log_dir());

    let without = kernel(
        "test",
        EnvDirKernel {
            project_dir: "/project".to_owned(),
        },
        &[],
    );
    assert_eq!(Some("/project/var/log".to_owned()), without.get_log_dir());
}

/// The closure `registerContainerConfiguration()` loads: the router's
/// resource and the `kernel` service's tags.
#[test]
fn register_container_configuration_configures_the_router_and_kernel() {
    let dir = TempDir::new("sf_micro_kernel_router");
    let mut container = ContainerBuilder::new();
    container.register_extension(Arc::new(FrameworkExtensionMock));
    let container: SharedContainer = Arc::new(Mutex::new(container));
    let kernel = kernel("test", ConcreteMicroKernel::new(&dir), &[]);
    let loader: Arc<dyn LoaderInterface> = ClosureLoader::new(container.clone(), None);

    kernel
        .subclass()
        .register_container_configuration(&kernel, &container, &loader)
        .unwrap();

    let mut container = container.lock().unwrap();
    let definition = container.get_definition("kernel").unwrap();
    assert!(definition.has_tag("controller.service_arguments"));
    assert!(definition.is_autoconfigured());
    assert_eq!(
        vec![
            php_array!["secret" => "$ecret"],
            php_array![
                "router" => php_array![
                    "resource" => "kernel::loadRoutes",
                    "type" => "service",
                ],
            ]
        ],
        container.get_extension_config("framework")
    );
}
