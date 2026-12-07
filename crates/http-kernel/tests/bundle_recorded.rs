//! Replays `data/bundle.json` (`oracle/recorders/http_kernel_bundle.php`,
//! `scripts/record.sh http-kernel-bundle`): `Bundle`, `AbstractBundle` and
//! `BundleAdapter` names, namespaces, paths and container extensions;
//! `ConfigurableExtension::load()`; the deprecations of the deprecated
//! classes and of `registerCommands()`; and the deprecated
//! `MergeExtensionConfigurationPass`.
//!
//! The recorder declares the classes in `{root}/src/...`; here each bundle
//! is a Rust subclass whose class file is that path (nothing reads it),
//! and the extension classes that exist there are Rust extensions the
//! subclass creates.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use serde_json::{Value as Json, json};
use symfony_config::definition::builder::TreeBuilder;
use symfony_config::definition::{
    ConfigurableInterface, ConfigurationInterface, DefinitionConfigurator,
};
use symfony_console::application::Application;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::{
    CONFIGURATION_INTERFACE, ConfigurableExtensionInterface, Extension, ExtensionInterface,
};
use symfony_dependency_injection::kernel::{
    AbstractBundle as BaseAbstractBundle, AbstractBundleSubclass,
    BundleInterface as BaseBundleInterface,
};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::{ClassMetadata, ClassRegistry};
use symfony_http_kernel::bundle::{
    AbstractBundle, Bundle, BundleAdapter, BundleInterface, BundleSubclass,
};
use symfony_http_kernel::dependency_injection::{
    ConfigurableExtension, ConfigurableExtensionSubclass, Extension as DeprecatedExtension,
    MergeExtensionConfigurationPass,
};

use crate::merge_extension_configuration_pass_test::TestExtension;

/// Where the recorder's classes are declared.
const ROOT: &str = "/tmp/http_kernel_bundle";

fn data() -> Json {
    serde_json::from_str(include_str!("data/bundle.json")).unwrap()
}

/// The recorder's extension classes: `load()` does nothing; `getAlias()`
/// is `Extension`'s or the overriding one.
struct RecordedExtension {
    base: Extension,
    alias: Option<&'static str>,
}

impl ExtensionInterface for RecordedExtension {
    fn class(&self) -> &str {
        self.base.class()
    }

    fn load(&self, _configs: &[PhpArray], _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }

    fn get_alias(&self) -> String {
        self.alias.map_or_else(
            || self.base.get_alias().unwrap_or_default(),
            ToOwned::to_owned,
        )
    }

    fn is_extension(&self) -> bool {
        true
    }
}

/// A `Bundle` subclass of the recorder: its class file, and the
/// extension class that exists next to it.
struct RecordedBundle {
    file: String,
    extension_class: Option<String>,
}

impl BundleSubclass for RecordedBundle {
    fn file_name(&self) -> String {
        self.file.clone()
    }

    fn create_container_extension(
        bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        let class = bundle.get_container_extension_class();
        Ok(bundle
            .subject()
            .extension_class
            .as_ref()
            .filter(|existing| **existing == class)
            .map(|_| {
                let alias = class.ends_with("\\WrongAliasExtension").then_some("other");
                Arc::new(RecordedExtension {
                    base: Extension::new(class.clone()),
                    alias,
                }) as Arc<dyn ExtensionInterface>
            }))
    }
}

/// An `AbstractBundle` subclass of the recorder that overrides nothing.
struct Plain {
    file: String,
}

impl ConfigurableInterface for Plain {
    fn configure(
        &self,
        _definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), symfony_config::Error> {
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        self.file.clone().into_bytes()
    }
}

impl ConfigurableExtensionInterface for Plain {
    fn prepend_extension(&self, _: &ContainerConfigurator, _: &SharedContainer) -> Result<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        _: &PhpArray,
        _: &ContainerConfigurator,
        _: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }
}

impl AbstractBundleSubclass for Plain {}

fn file(record: &Json) -> String {
    record["file"].as_str().unwrap().replace("{root}", ROOT)
}

fn rel(path: &str) -> String {
    path.replace(ROOT, "{root}")
}

#[test]
fn bundles_as_in_php() {
    for record in data()["bundles"].as_array().unwrap() {
        let class = record["class"].as_str().unwrap();
        let (bundle, base): (Arc<dyn BundleInterface>, _) = if record["base"] == "Bundle" {
            let bundle = Bundle::new(
                class,
                RecordedBundle {
                    file: file(record),
                    extension_class: record["extension_class"].as_str().map(str::to_owned),
                },
            );
            // The constructors' bodies.
            let bundle = match class {
                "Acme\\Named\\NamedBundle" => bundle.with_name("ExplicitlyNamedBundle"),
                "Acme\\Pathed\\PathedBundle" => bundle.with_path("/custom/path"),
                _ => bundle,
            };
            (Arc::new(bundle), "Bundle")
        } else {
            let bundle = AbstractBundle::new(class, Plain { file: file(record) });
            let bundle = match class {
                "Acme\\AbstractNamed\\OtherBundle" => bundle.with_name("CustomNameBundle"),
                "Acme\\AbstractAliased\\AliasedBundle" => bundle.with_extension_alias("my_alias"),
                _ => bundle,
            };
            (Arc::new(bundle), "AbstractBundle")
        };
        assert_eq!(record["base"], json!(base));
        assert_eq!(record["name"], json!(bundle.get_name()), "{class}");
        assert_eq!(
            record["namespace"],
            json!(bundle.get_namespace()),
            "{class}"
        );
        assert_eq!(record["path"], json!(rel(&bundle.get_path())), "{class}");
        if class == "Acme\\NotValid\\ExtensionNotValidBundle" {
            // `createContainerExtension()` returning an object that is no
            // `ExtensionInterface`: PHP's TypeError, which a Rust
            // subclass cannot return.
            assert!(record["error"].as_str().unwrap().starts_with("TypeError: "));
            continue;
        }
        match bundle.get_container_extension() {
            Ok(extension) => {
                assert_eq!(
                    record["extension"],
                    extension
                        .as_ref()
                        .map_or(Json::Null, |e| json!([e.class(), e.get_alias()])),
                    "{class}"
                );
                let again = bundle.get_container_extension().unwrap();
                let same = match (&extension, &again) {
                    (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                    (None, None) => true,
                    _ => false,
                };
                assert_eq!(record["same"], json!(same), "{class}");
            }
            Err(e) => {
                let error = format!("{}: {}", e.class(), e.message());
                assert_eq!(record["error"], json!(error), "{class}");
                let Err(again) = bundle.get_container_extension() else {
                    panic!("{class}: no error the second time");
                };
                assert_eq!(
                    record["again"],
                    json!(format!("{}: {}", again.class(), again.message())),
                    "{class}"
                );
            }
        }
    }
}

#[test]
fn adapters_as_in_php() {
    for record in data()["adapters"].as_array().unwrap() {
        let class = record["class"].as_str().unwrap();
        let inner: Arc<dyn BaseBundleInterface> =
            Arc::new(BaseAbstractBundle::new(class, Plain { file: file(record) }));
        let adapter = BundleAdapter::new(inner.clone());
        let extension = adapter.get_container_extension().unwrap().unwrap();
        assert_eq!(record["name"], json!(adapter.get_name()), "{class}");
        assert_eq!(
            record["namespace"],
            json!(adapter.get_namespace()),
            "{class}"
        );
        assert_eq!(record["path"], json!(rel(&adapter.get_path())), "{class}");
        assert_eq!(
            record["extension"],
            json!([extension.class(), extension.get_alias()]),
            "{class}"
        );
        assert_eq!(
            record["same"],
            json!(Arc::ptr_eq(
                &extension,
                &inner.get_container_extension().unwrap().unwrap()
            )),
            "{class}"
        );
        assert_eq!(
            record["inner"],
            json!(Arc::ptr_eq(&adapter.get_inner_bundle(), &inner)),
            "{class}"
        );
    }
}

/// `Acme\Configured\Configuration`.
struct Configured;

impl ConfigurationInterface for Configured {
    fn get_config_tree_builder(&self) -> std::result::Result<TreeBuilder, symfony_config::Error> {
        let tree_builder = TreeBuilder::new("configured")?;
        tree_builder
            .get_root_node()
            .children()
            .scalar_node("foo")?
            .default_value(Value::from("bar"))?
            .end()
            .array_node("list", None)?
            .scalar_prototype()?
            .end()
            .end()
            .end();
        Ok(tree_builder)
    }
}

/// `ConfiguredExtension` and `UnconfiguredExtension`: `loadInternal()`
/// keeps the merged config and sets it as `<alias>.merged`.
struct Recorded {
    base: Extension,
    configured: bool,
    merged: std::sync::Mutex<Vec<PhpArray>>,
}

impl ConfigurableExtensionSubclass for Recorded {
    fn extension(&self) -> &Extension {
        &self.base
    }

    fn load_internal(
        &self,
        merged_config: PhpArray,
        container: &mut ContainerBuilder,
    ) -> Result<()> {
        self.merged.lock().unwrap().push(merged_config.clone());
        container.set_parameter(
            &format!("{}.merged", self.get_alias()?),
            Value::Array(merged_config),
        )?;
        Ok(())
    }

    fn configuration(&self) -> Option<Box<dyn ConfigurationInterface>> {
        self.configured
            .then(|| Box::new(Configured) as Box<dyn ConfigurationInterface>)
    }
}

fn list(arrays: Vec<PhpArray>) -> Value {
    Value::Array(PhpArray::list(arrays.into_iter().map(Value::Array)))
}

#[test]
fn configurable_extensions_as_in_php() {
    for scenario in data()["configurable"].as_array().unwrap() {
        let name = scenario["name"].as_str().unwrap();
        let class = scenario["class"].as_str().unwrap();
        let extension = ConfigurableExtension::new(Recorded {
            base: Extension::new(class),
            configured: class == "Acme\\Configured\\ConfiguredExtension",
            merged: std::sync::Mutex::default(),
        });
        // The classes reflection finds.
        let mut classes = ClassRegistry::new();
        classes.add_class(ClassMetadata::interface(CONFIGURATION_INTERFACE));
        classes.add_class(
            ClassMetadata::class("Acme\\Configured\\Configuration")
                .with_interfaces(&[CONFIGURATION_INTERFACE]),
        );
        let mut container = ContainerBuilder::new();
        container.set_class_registry(Arc::new(classes));

        let configs = match php(&scenario["configs"]) {
            Value::Array(a) => a
                .values()
                .map(|v| match v {
                    Value::Array(a) => a.clone(),
                    other => panic!("not a config: {other:?}"),
                })
                .collect::<Vec<_>>(),
            other => panic!("not a list: {other:?}"),
        };
        match extension.load(&configs, &mut container) {
            Ok(()) => {
                assert!(
                    scenario.get("error").is_none(),
                    "{name}: {}",
                    scenario["error"]
                );
                let merged = extension.subject().merged.lock().unwrap().clone();
                assert_eq!(php(&scenario["merged"]), list(merged), "{name}");
                assert_eq!(
                    php(&scenario["processed"]),
                    list(extension.get_processed_configs().unwrap()),
                    "{name}"
                );
                assert_eq!(scenario["alias"], json!(extension.get_alias()), "{name}");
            }
            Err(e) => assert_eq!(
                scenario["error"],
                json!(format!("{}: {}", e.class(), e.message())),
                "{name}"
            ),
        }
    }
}

fn php(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => Value::Int(n.as_i64().unwrap()),
        Json::String(s) => Value::from(s.as_str()),
        Json::Object(o) => {
            let mut array = PhpArray::new();
            for pair in o["array"].as_array().unwrap() {
                let key = match &pair[0] {
                    Json::Number(n) => Key::Int(n.as_i64().unwrap()),
                    Json::String(s) => Key::from(s.as_str()),
                    other => panic!("not a key: {other}"),
                };
                array.insert(key, php(&pair[1]));
            }
            Value::Array(array)
        }
        Json::Array(_) => panic!("not a recorded value: {json}"),
    }
}

fn messages(deprecations: &[symfony_deprecation_contracts::Deprecation]) -> Json {
    json!(
        deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message).into_owned())
            .collect::<Vec<_>>()
    )
}

/// The deprecated classes deprecate themselves the first time they are
/// used in the process (PHP: when their file is loaded). This is the only
/// test that makes an `HttpKernel` `Extension`; `MergeExtensionConfigurationPass`
/// is also made by `MergeExtensionConfigurationPassTest`, which may come
/// first.
#[test]
#[expect(deprecated, reason = "the deprecated classes are the ones under test")]
fn deprecations_and_merge_pass_as_in_php() {
    for record in data()["deprecations"].as_array().unwrap() {
        let class = record["class"].as_str().unwrap();
        let make = || match class {
            "Symfony\\Component\\HttpKernel\\DependencyInjection\\Extension" => {
                drop(DeprecatedExtension::new("Acme\\SomeExtension"));
            }
            "Symfony\\Component\\HttpKernel\\DependencyInjection\\MergeExtensionConfigurationPass" =>
            {
                drop(MergeExtensionConfigurationPass::new(Vec::new()));
            }
            _ => Bundle::new(
                "Acme\\Guessed\\GuessedNameBundle",
                RecordedBundle {
                    file: String::new(),
                    extension_class: None,
                },
            )
            .register_commands(&Application::new("UNKNOWN", "UNKNOWN")),
        };
        let ((), first) = symfony_deprecation_contracts::collect(make);
        let ((), again) = symfony_deprecation_contracts::collect(make);
        if class.ends_with("\\MergeExtensionConfigurationPass") && first.is_empty() {
            // Already made by another test.
        } else {
            assert_eq!(record["first"], messages(&first), "{class}");
        }
        let expected_again = if class == "registerCommands" {
            // A call, not a file load: every call deprecates.
            record["first"].clone()
        } else {
            record["again"].clone()
        };
        assert_eq!(expected_again, messages(&again), "{class}");
    }

    for record in data()["merge"].as_array().unwrap() {
        let name = record["name"].as_str().unwrap();
        let mut container = ContainerBuilder::new();
        container.register_extension(Arc::new(TestExtension::loaded()));
        container.register_extension(Arc::new(TestExtension::not_loaded()));
        container
            .load_from_extension("loaded", Some(PhpArray::new()))
            .unwrap();
        let extensions = record["extensions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e.as_str().unwrap().to_owned())
            .collect();
        match MergeExtensionConfigurationPass::new(extensions).process(&mut container) {
            Ok(()) => {
                let mut ids: Vec<String> = container
                    .get_definitions()
                    .iter()
                    .map(|(id, _)| id.to_string())
                    .collect();
                ids.sort();
                assert_eq!(record["definitions"], json!(ids), "{name}");
            }
            Err(e) => assert_eq!(
                record["error"],
                json!(format!("{}: {}", e.class(), e.message())),
                "{name}"
            ),
        }
    }
}
