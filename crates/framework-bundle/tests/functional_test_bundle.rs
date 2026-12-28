//! `FrameworkBundle`'s functional test bundle, `TestBundle`, with its
//! extension (`TestExtension`, alias `test`), the extension's
//! `Configuration` and `CustomConfig`, the test case `MimeType`'s
//! service `CustomMimeTypeGuesser`, `ConfigDump`'s env var services
//! (`StatefulEnvVarLoader`, whose static state is per thread here, since
//! Rust runs the tests at the same time, and `VaultEnvVarPrimer`), and `AnnotatedController`'s actions as
//! the program a kernel's controller resolver finds
//! (`symfony_http_kernel::program`; the `#[Route]` attributes are the
//! recorded class metadata).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/Bundle/TestBundle/TestBundle.php Tests/Functional/Bundle/TestBundle/Controller/AnnotatedController.php Tests/Functional/Bundle/TestBundle/DependencyInjection/TestExtension.php Tests/Functional/Bundle/TestBundle/DependencyInjection/Configuration.php Tests/Functional/Bundle/TestBundle/DependencyInjection/Config/CustomConfig.php Tests/Functional/Bundle/TestBundle/MimeType/CustomMimeTypeGuesser.php Tests/Functional/Bundle/TestBundle/EnvVarLoader/StatefulEnvVarLoader.php Tests/Functional/Bundle/TestBundle/EnvVarLoader/VaultEnvVarPrimer.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value, php_array};
use symfony_config::definition::ConfigurationInterface;
use symfony_config::definition::builder::TreeBuilder;
use symfony_dependency_injection::compiler::{CheckTypeDeclarationsPass, Pass, PassType};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::{Extension, ExtensionInterface};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter, as_request};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::program::Program;

/// The namespace of the test bundle.
const NAMESPACE: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\";

/// `TestBundle::class`.
pub const TEST_BUNDLE: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\TestBundle";

/// `CustomMimeTypeGuesser::class`.
pub const CUSTOM_MIME_TYPE_GUESSER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\MimeType\\CustomMimeTypeGuesser";

/// `CustomMimeTypeGuesser::FAKE_MIME_TYPE`.
pub const FAKE_MIME_TYPE: &str = "application/x-test-custom-guesser";

/// Upstream's `Tests/Functional/Bundle/TestBundle/TestBundle.php`, the
/// file the bundle's path comes from.
const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../upstream/symfony/framework-bundle/Tests/Functional/Bundle/TestBundle/TestBundle.php"
);

/// `new CustomMimeTypeGuesser()`: `isGuesserSupported()` is true and
/// `guessMimeType($path)` always gives `FAKE_MIME_TYPE`.
pub fn custom_mime_type_guesser() -> Value {
    ServiceObject::new(CUSTOM_MIME_TYPE_GUESSER)
        .implements(CUSTOM_MIME_TYPE_GUESSER)
        .implements("Symfony\\Component\\Mime\\MimeTypeGuesserInterface")
        .method("isGuesserSupported", |_, _| Ok(Value::Bool(true)))
        .method("guessMimeType", |_, _| Ok(Value::from(FAKE_MIME_TYPE)))
        .into_value()
}

/// `StatefulEnvVarLoader::class`.
pub const STATEFUL_ENV_VAR_LOADER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\EnvVarLoader\\StatefulEnvVarLoader";

/// `VaultEnvVarPrimer::class`.
pub const VAULT_ENV_VAR_PRIMER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\EnvVarLoader\\VaultEnvVarPrimer";

thread_local! {
    /// `StatefulEnvVarLoader::$envVars`.
    static STATEFUL_ENV_VARS: std::cell::RefCell<PhpArray> =
        std::cell::RefCell::new(PhpArray::new());
}

/// `StatefulEnvVarLoader`'s static methods.
pub struct StatefulEnvVarLoader;

impl StatefulEnvVarLoader {
    /// `setEnvVar($name, $value)`.
    pub fn set_env_var(name: &str, value: impl Into<PhpString>) {
        STATEFUL_ENV_VARS.with(|vars| vars.borrow_mut().insert(name, Value::String(value.into())));
    }

    /// `reset()`.
    pub fn reset() {
        STATEFUL_ENV_VARS.with(|vars| *vars.borrow_mut() = PhpArray::new());
    }

    /// `new StatefulEnvVarLoader()`: `loadEnvVars()` gives the static
    /// env vars.
    pub fn service() -> Value {
        ServiceObject::new(STATEFUL_ENV_VAR_LOADER)
            .implements("Symfony\\Component\\DependencyInjection\\EnvVarLoaderInterface")
            .method("loadEnvVars", |_, _| {
                Ok(Value::Array(
                    STATEFUL_ENV_VARS.with(|vars| vars.borrow().clone()),
                ))
            })
            .into_value()
    }
}

/// `new VaultEnvVarPrimer($value)`: the public `value`.
pub fn vault_env_var_primer(arguments: &PhpArray) -> Value {
    let value = arguments
        .get(&php2rs_compatibility_tools::value::Key::Int(0))
        .or_else(|| arguments.get(&php2rs_compatibility_tools::value::Key::from("value")))
        .cloned()
        .unwrap_or_default();
    ServiceObject::new(VAULT_ENV_VAR_PRIMER)
        .with_property("value", value)
        .into_value()
}

/// `CustomConfig`: `addConfiguration($rootNode)` adds the scalar
/// `custom`, the array `array` with the scalars `child1` and `child2`, and
/// the map `options` of arrays with the scalar `data`.
#[derive(Debug, Clone, Copy)]
struct CustomConfig;

/// `Configuration`: the tree `test`, to which the custom config, when
/// there is one, adds its nodes.
struct Configuration {
    custom_config: Option<CustomConfig>,
}

impl ConfigurationInterface for Configuration {
    fn get_config_tree_builder(&self) -> std::result::Result<TreeBuilder, symfony_config::Error> {
        let tree_builder = TreeBuilder::new("test")?;
        if self.custom_config.is_some() {
            // `$this->customConfig?->addConfiguration($treeBuilder->getRootNode())`
            tree_builder
                .get_root_node()
                .children()
                .scalar_node("custom")?
                .end()
                .array_node("array", None)?
                .children()
                .scalar_node("child1")?
                .end()
                .scalar_node("child2")?
                .end()
                .end()
                .end()
                .array_node("options", None)?
                .use_attribute_as_key("key", true)
                .array_prototype()?
                .children()
                .scalar_node("key")?
                .end()
                .scalar_node("data")?
                .end()
                .end()
                .end()
                .end()
                .end();
        }
        Ok(tree_builder)
    }
}

/// `class TestExtension extends Extension implements
/// PrependExtensionInterface`.
struct TestExtension {
    base: Extension,
    /// `$customConfig`, set by `setCustomConfig()`.
    custom_config: Mutex<Option<CustomConfig>>,
}

impl TestExtension {
    fn new() -> Self {
        Self {
            base: Extension::new(format!("{NAMESPACE}DependencyInjection\\TestExtension")),
            custom_config: Mutex::new(None),
        }
    }

    /// `setCustomConfig($customConfig)`.
    fn set_custom_config(&self, custom_config: CustomConfig) {
        *self
            .custom_config
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(custom_config);
    }

    /// `getConfiguration($config, $container)`: `new
    /// Configuration($this->customConfig)`.
    fn configuration(&self) -> Configuration {
        Configuration {
            custom_config: *self
                .custom_config
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        }
    }
}

impl ExtensionInterface for TestExtension {
    fn class(&self) -> &str {
        self.base.class()
    }

    /// `load($configs, $container)`: processes the configs, keeping
    /// nothing.
    fn load(&self, configs: &[Value], _container: &mut ContainerBuilder) -> Result<()> {
        self.base
            .process_configuration(&self.configuration(), configs)?;
        Ok(())
    }

    fn get_alias(&self) -> String {
        "test".to_owned()
    }

    /// `prepend($container)`: the config that the bundle gives itself.
    fn prepend(&self, container: &mut ContainerBuilder) -> Option<Result<()>> {
        container.prepend_extension_config(
            "test",
            php_array![
                "custom" => "foo",
                "options" => php_array![
                    "option.main" => php_array!["data" => "foo"],
                    "option.sub" => php_array!["data" => "bar"],
                ],
            ],
        );
        Some(Ok(()))
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn get_processed_configs(&self) -> Option<Vec<PhpArray>> {
        Some(self.base.get_processed_configs())
    }

    fn get_configuration_class(
        &self,
        _config: &[Value],
        _container: &mut ContainerBuilder,
    ) -> Option<String> {
        Some(format!("{NAMESPACE}DependencyInjection\\Configuration"))
    }

    fn get_configuration(
        &self,
        _config: &[Value],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some(Box::new(self.configuration()))
    }
}

/// `class TestBundle extends Bundle`; its extension is the
/// `TestExtension` it holds (`createContainerExtension()` finds that
/// class by name in PHP).
pub struct TestBundle {
    extension: Arc<TestExtension>,
}

impl TestBundle {
    /// `new TestBundle()`.
    pub fn bundle() -> Bundle<Self> {
        Bundle::new(
            TEST_BUNDLE,
            Self {
                extension: Arc::new(TestExtension::new()),
            },
        )
    }
}

impl BundleSubclass for TestBundle {
    fn file_name(&self) -> String {
        FILE.to_owned()
    }

    fn build(bundle: &Bundle<Self>, container: &mut ContainerBuilder) -> Result<()> {
        // `$container->getExtension('test')`: the extension
        // `createContainerExtension()` gave, which the kernel registered.
        container.get_extension("test")?;

        if !container.get_parameter_bag().is_frozen() {
            container.set_parameter("container.build_hash", "test_bundle")?;
            container.set_parameter(
                "container.build_time",
                php2rs_compatibility_tools::value::clock::time(),
            )?;
            container.set_parameter("container.build_id", "test_bundle")?;
        }

        bundle.subject().extension.set_custom_config(CustomConfig);

        container.add_compiler_pass(
            Pass::new(CheckTypeDeclarationsPass::new(true, Vec::new())),
            PassType::AfterRemoving,
            -100,
        )?;
        Ok(())
    }

    fn create_container_extension(
        bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(bundle.subject().extension.clone()))
    }
}

/// `AnnotatedController::class`.
pub const ANNOTATED_CONTROLLER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Controller\\AnnotatedController";

/// `Request::class`.
const REQUEST: &str = "Symfony\\Component\\HttpFoundation\\Request";

/// `new Response($content)`.
fn response(content: Option<PhpString>) -> Result<ControllerResult, Throwable> {
    let response = Response::new(content, 200, ResponseHeaderBag::empty())
        .map_err(|e| Arc::new(e) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// `$value` given as the content of a response: `null` or a string.
fn content(value: Option<&Value>) -> Option<PhpString> {
    match value {
        None | Some(Value::Null) => None,
        Some(value) => value.to_php_string(),
    }
}

/// The action `method` of `AnnotatedController`, with its parameters,
/// whose body is `body`.
fn action(
    method: &str,
    parameters: Vec<Parameter>,
    body: impl Fn(&[Value]) -> Result<ControllerResult, Throwable> + Send + Sync + 'static,
) -> Method {
    let name = format!("{ANNOTATED_CONTROLLER}::{method}");
    let message = format!("Non-static method {name}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&name)
    .with_parameters(parameters);
    Method::new(method, unbound).with_this(move |_, arguments| body(arguments))
}

/// The program `AnnotatedController` is.
pub fn annotated_controller_program() -> Program {
    let mut classes = ClassRegistry::new();
    let declared = classes.declare_class(
        Class::new(ANNOTATED_CONTROLLER)
            // `requestDefaultNullAction(?Request $request = null)`:
            // `new Response($request ? $request::class : null)`.
            .with_method(action(
                "requestDefaultNullAction",
                vec![
                    Parameter::new("request")
                        .typed(REQUEST)
                        .nullable()
                        .with_default(Value::Null),
                ],
                |arguments| {
                    let request = arguments.first().and_then(as_request);
                    response(request.map(|_| PhpString::from(REQUEST)))
                },
            ))
            // `argumentDefaultNullWithoutRouteParamAction($value = null)`
            .with_method(action(
                "argumentDefaultNullWithoutRouteParamAction",
                vec![Parameter::new("value").with_default(Value::Null)],
                |arguments| response(content(arguments.first())),
            ))
            // `argumentDefaultNullWithRouteParamAction($value = null)`
            .with_method(action(
                "argumentDefaultNullWithRouteParamAction",
                vec![Parameter::new("value").with_default(Value::Null)],
                |arguments| response(content(arguments.first())),
            ))
            // `argumentWithoutDefaultWithRouteParamAndDefaultAction($value)`
            .with_method(action(
                "argumentWithoutDefaultWithRouteParamAndDefaultAction",
                vec![Parameter::new("value")],
                |arguments| response(content(arguments.first())),
            ))
            // `createTransaction()`: `new Response()`.
            .with_method(action("createTransaction", Vec::new(), |_| response(None))),
    );
    if let Err(error) = declared {
        panic!("AnnotatedController: {error:?}");
    }
    Program::new(classes, Registry::default())
}
