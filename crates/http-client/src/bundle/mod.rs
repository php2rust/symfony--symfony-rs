//! Port of `HttpClientBundle.php`: provides the HTTP client services.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-client HttpClientBundle.php

mod clients;
mod configuration;
mod http_client_config;
mod http_client_debug;
mod http_client_recorder;

use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::config::{array, get, string};
use symfony_dependency_injection::bundle_support::{BundleFiles, import};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::EnvFormat;
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{ContainerBuilder, Result};

use crate::dependency_injection::HttpClientPass;

/// `HttpClientBundle::class`.
pub const HTTP_CLIENT_BUNDLE: &str = "Symfony\\Component\\HttpClient\\HttpClientBundle";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/http-client",
    class_file: "HttpClientBundle.php",
    configs: &[
        (
            "Resources/config/http_client.php",
            http_client_config::configure,
        ),
        (
            "Resources/config/http_client_debug.php",
            http_client_debug::configure,
        ),
        (
            "Resources/config/http_client_recorder.php",
            http_client_recorder::configure,
        ),
    ],
};

/// `class HttpClientBundle extends AbstractBundle`: the subclass's
/// methods; [`HttpClientBundle::bundle`] is `new HttpClientBundle()`.
#[derive(Debug, Default)]
pub struct HttpClientBundle {
    framework_test: AtomicBool,
}

impl HttpClientBundle {
    /// `new HttpClientBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(HTTP_CLIENT_BUNDLE, Self::default()).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![RequiredBundle::new(SERVICES_BUNDLE, false)]
    }
}

impl ConfigurableInterface for HttpClientBundle {
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        configuration::configure(definition)
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for HttpClientBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        let mut container = lock(container);
        let mut test = Value::Bool(false);

        if container.has_extension("framework") {
            for config in container.get_extension_config("framework") {
                if let Some(given) = config
                    .as_array()
                    .and_then(|config| config.get(&Key::from("test")))
                {
                    // "test: ~" enables the option, like "test: true"
                    test = if given.is_null() {
                        Value::Bool(true)
                    } else {
                        given.clone()
                    };
                }
            }
        }

        // FrameworkBundle reports the error with the name of the option
        let test = container.resolve_env_placeholders(test, &EnvFormat::Resolve, None);
        self.framework_test
            .store(matches!(test, Ok(Value::Bool(true))), Ordering::Relaxed);
        Ok(())
    }

    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        shared: &SharedContainer,
    ) -> Result<()> {
        if !get(config, "enabled").is_truthy() {
            return Ok(());
        }

        import(configurator, "Resources/config/http_client.php")?;
        import(configurator, "Resources/config/http_client_debug.php")?;
        clients::register_clients(config, &mut lock(shared))?;

        let recorder = array(config, "recorder");
        let enabled = match get(&recorder, "enabled") {
            Value::Null => self.framework_test.load(Ordering::Relaxed),
            enabled => enabled.is_truthy(),
        };
        if enabled {
            import(configurator, "Resources/config/http_client_recorder.php")?;

            let mut container = lock(shared);
            let default_options = container
                .get_definition("http_client.transport")?
                .argument(0)?;
            container
                .get_definition("http_client.recorder")?
                .replace_argument(3, default_options)?;

            container
                .get_definition("http_client.recorder.redactor")?
                .set_arguments(PhpArray::list([
                    get(&recorder, "redact").clone(),
                    get(&recorder, "redact_except").clone(),
                ]));

            let redactor = get(&recorder, "redactor");
            if redactor.is_truthy() {
                container.set_alias("http_client.recorder.redactor", string(redactor))?;
            }
        }
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for HttpClientBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(HttpClientPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
    }
}
