//! Port of `ValidationBundle.php`: the validator, its constraint validators and its metadata
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator ValidationBundle.php

mod validator_config;
mod validator_debug;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ExprType;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::{
    BundleFiles, Classes, attribute_argument, config, import, mapping_files, tree,
};
use symfony_dependency_injection::class_metadata::{AttributeMetadata, Reflector};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::{AttributeConfiguratorReflector, EnvFormat};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{ContainerBuilder, Definition, Parameter, Reference, Result};

use crate::dependency_injection::{
    AddAutoMappingConfigurationPass, AddConstraintValidatorsPass, AddValidatorInitializersPass,
    AddValidatorSecurityExpressionLanguageProviderPass, AttributeMetadataPass,
    RemoveMissingDependenciesPass,
};

/// `ValidationBundle::class`.
pub const VALIDATION_BUNDLE: &str = "Symfony\\Component\\Validator\\ValidationBundle";

const CONSTRAINT: &str = "Symfony\\Component\\Validator\\Constraint";
const EXTENDS_VALIDATION_FOR: &str =
    "Symfony\\Component\\Validator\\Attribute\\ExtendsValidationFor";
const EXPRESSION_LANGUAGE: &str = "Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage";
const FORM: &str = "Symfony\\Component\\Form\\Form";
const ATTRIBUTE_METADATA_TAG: &str = "validator.attribute_metadata";

/// The tags of the interfaces.
const AUTOCONFIGURED: [(&str, &str); 3] = [
    (
        "Symfony\\Component\\Validator\\ConstraintValidatorInterface",
        "validator.constraint_validator",
    ),
    (
        "Symfony\\Component\\Validator\\GroupProviderInterface",
        "validator.group_provider",
    ),
    (
        "Symfony\\Component\\Validator\\ObjectInitializerInterface",
        "validator.initializer",
    ),
];

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/validator",
    class_file: "ValidationBundle.php",
    configs: &[
        (
            "Resources/config/validator.php",
            validator_config::configure,
        ),
        (
            "Resources/config/validator_debug.php",
            validator_debug::configure,
        ),
    ],
};

/// `class ValidationBundle extends AbstractBundle`: the subclass's methods;
/// [`ValidationBundle::bundle`] is `new ValidationBundle()`.
#[derive(Debug, Default)]
pub struct ValidationBundle {
    /// `$this->frameworkTest`.
    framework_test: AtomicBool,
}

impl ValidationBundle {
    /// `new ValidationBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(VALIDATION_BUNDLE, Self::default()).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![RequiredBundle::new(SERVICES_BUNDLE, false)]
    }
}

impl ConfigurableInterface for ValidationBundle {
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
        .root_node()
    .can_be_disabled(None)?
    .children()
    .boolean_node("enable_attributes")?
    .resolves_at_compile_time(true)
    .default_true()?
    .end()
    .array_node("static_method", None)?
    .accept_and_wrap(&[ExprType::String], None)?
    .default_value(Value::from(php_array!["loadValidatorMetadata"]))?
    .prototype("scalar")?
    .end()
    .treat_false_like(PhpArray::new())
    .end()
    .scalar_node("translation_domain")?
    .default_value(Value::from("validators"))?
    .end()
    .enum_node("email_validation_mode")?
    .values(vec!["html5".into(), "html5-allow-no-tld".into(), "strict".into()])?
    .default_value(Value::from("html5"))?
    .end()
    .array_node("mapping", None)?
    .add_defaults_if_not_set()
    .children()
    .array_node("paths", Some("path"))?
    .resolves_at_compile_time(true)
    .prototype("scalar")?
    .end()
    .end()
    .end()
    .end()
    .array_node("not_compromised_password", None)?
    .add_defaults_if_not_set()
    .treat_false_like(php_array!["enabled" => false])
    .treat_true_like(php_array!["enabled" => true])
    .treat_null_like(php_array!["enabled" => true])
    .children()
    .boolean_node("enabled")?
    .info("When disabled, compromised passwords will be accepted as valid. Defaults to false when \"framework.test\" is enabled, to true otherwise.")
    .default_null()?
    .resolves_at_compile_time(true)
    .end()
    .scalar_node("endpoint")?
    .default_null()?
    .info("API endpoint for the NotCompromisedPassword Validator.")
    .end()
    .end()
    .end()
    .boolean_node("disable_translation")?
    .resolves_at_compile_time(true)
    .default_false()?
    .end()
    .boolean_node("property_metadata_existence_check")?
    .resolves_at_compile_time(true)
    .info("When enabled, validateProperty() and validatePropertyValue() throw an exception if no metadata is found for the given property.")
    .default_false()?
    .end()
    .array_node("auto_mapping", None)?
    .resolves_at_compile_time(true)
    .info("A collection of namespaces for which auto-mapping will be enabled by default, or null to opt-in with the EnableAutoMapping constraint.")
    .example(php_array!["App\\Entity\\" => PhpArray::new(), "App\\WithSpecificLoaders\\" => php_array!["validator.property_info_loader"]])?
    .use_attribute_as_key("namespace", true)
    .normalize_keys(false)
    .before_normalization()
    .if_array()
    .then(normalize_auto_mapping)
    .end()?
    .array_prototype()?
    .accept_and_wrap(&[ExprType::Array], Some(b"services"))?
    .children()
    .array_node("services", Some("service"))?
    .prototype("scalar")?
    .end()
    .end()
    .end()
    .end()
    .end()
    .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for ValidationBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        let mut container = lock(container);
        let mut test = Value::Bool(false);
        if container.has_extension("framework") {
            for config in container.get_extension_config("framework") {
                if let Some(value) = config.as_array().and_then(|c| c.get(&Key::from("test"))) {
                    // "test: ~" enables the option, like "test: true"
                    test = if value.is_null() {
                        Value::Bool(true)
                    } else {
                        value.clone()
                    };
                }
            }
        }

        // FrameworkBundle reports the error with the name of the option
        let resolved = container.resolve_env_placeholders(test, &EnvFormat::Resolve, None);
        let framework_test = matches!(resolved, Ok(Value::Bool(true)));
        self.framework_test.store(framework_test, Ordering::Relaxed);
        Ok(())
    }

    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        autoconfigure(&mut lock(container));
        if !config::truthy(config, "enabled") {
            return Ok(());
        }

        import(configurator, "Resources/config/validator.php")?;
        import(configurator, "Resources/config/validator_debug.php")?;

        let mut container = lock(container);
        let container = &mut *container;
        let validator_builder = container.get_definition("validator.builder")?;
        let call = |method: &str, arguments: PhpArray| -> Result<()> {
            validator_builder
                .add_method_call(method, arguments, false)
                .map(drop)
        };

        // FrameworkBundle defaults this parameter for the services that reference it whether or not
        // validation is enabled; the pass promotes the configured domain over it, whatever the load order
        container.set_parameter(
            ".validator.translation_domain",
            config::get(config, "translation_domain").clone(),
        )?;

        let mapping = Mapping::register(container, config)?;
        if !mapping.xml.is_empty() {
            call("addXmlMappings", php_array![mapping.xml])?;
        }
        if !mapping.yml.is_empty() {
            call("addYamlMappings", php_array![mapping.yml])?;
        }
        if !mapping.mapped_classes.is_empty() {
            call("addMappedClasses", php_array![mapping.mapped_classes])?;
        }

        container
            .find_definition("validator.email")?
            .replace_argument(0, config::get(config, "email_validation_mode").clone())?;

        let debug = container.get_parameter("kernel.debug")?.is_truthy();
        let enable_attributes = config::truthy(config, "enable_attributes");
        // When attributes are disabled, it means from runtime-discovery only; autoconfiguration should still happen.
        // And when runtime-discovery of attributes is enabled, we can skip compile-time autoconfiguration in debug mode.
        if !enable_attributes || !debug {
            tag_constraint_attributes(container);
        }
        tag_extended_classes(container);

        if enable_attributes {
            call("enableAttributeMapping", PhpArray::new())?;
        }
        for method_name in config::array(config, "static_method").values() {
            call("addMethodMapping", php_array![method_name.clone()])?;
        }
        if !debug {
            call(
                "setMappingCache",
                php_array![Reference::new("validator.mapping.cache.adapter")],
            )?;
            // the validators created by kernel resets share the metadata they load, until the container is rebuilt
            call(
                "setSharedMetadataKey",
                php_array![Parameter::new("container.build_id")],
            )?;
        }
        if config::truthy(config, "disable_translation") {
            call("disableTranslation", PhpArray::new())?;
        }
        if config::truthy(config, "property_metadata_existence_check") {
            call("enablePropertyMetadataExistenceCheck", PhpArray::new())?;
        }

        container.set_parameter(
            "validator.auto_mapping",
            config::get(config, "auto_mapping").clone(),
        )?;
        // `class_exists(PropertyInfoLoader::class)`
        if cfg!(not(feature = "property-info")) {
            container.remove_definition("validator.property_info_loader");
        }

        let not_compromised_password = config::array(config, "not_compromised_password");
        let enabled = match config::get(&not_compromised_password, "enabled") {
            Value::Null => Value::Bool(!self.framework_test.load(Ordering::Relaxed)),
            enabled => enabled.clone(),
        };
        container
            .get_definition("validator.not_compromised_password")?
            .set_argument(2, enabled)
            .set_argument(
                3,
                config::get(&not_compromised_password, "endpoint").clone(),
            );

        if !Classes(container.class_registry()).class_exists(EXPRESSION_LANGUAGE) {
            container.remove_definition("validator.expression_language");
            container.remove_definition("validator.expression_language_provider");
        }
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for ValidationBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        let before = PassType::BeforeOptimization;
        for pass in [
            Pass::new(RemoveMissingDependenciesPass::new()),
            Pass::new(AddValidatorSecurityExpressionLanguageProviderPass::new()),
            Pass::new(AddConstraintValidatorsPass::new()),
            Pass::new(AddValidatorInitializersPass::new()),
            Pass::new(AttributeMetadataPass::new()),
            Pass::new(AddAutoMappingConfigurationPass::new()),
        ] {
            container.add_compiler_pass(pass, before, 0)?;
        }
        Ok(())
    }
}

/// `$values[$key]['services'] = []`.
fn set_services(values: &mut PhpArray, key: Key) -> std::result::Result<(), ConfigError> {
    let empty = Value::Array(PhpArray::new());
    match values.get_mut(&key) {
        Some(entry) => tree::writable(entry)?.insert("services", empty),
        None => values.insert(key, Value::Array(tree::assoc([("services", empty)]))),
    }
    Ok(())
}

/// `auto_mapping`: each namespace an array with its `services`.
fn normalize_auto_mapping(values: Value) -> std::result::Result<Value, ConfigError> {
    let Value::Array(original) = &values else {
        return Ok(values);
    };
    let mut values = original.clone();
    for (k, v) in original.iter() {
        if tree::isset(v, "service") || tree::isset(v, "services") {
            continue;
        }
        if tree::isset(v, "namespace") || (v.is_null() && matches!(k, Key::Str(_))) {
            set_services(&mut values, k.clone())?;
            continue;
        }
        if !matches!(v, Value::Array(_)) {
            set_services(&mut values, tree::offset(v)?)?;
            values.remove(k);
            continue;
        }
        let tmp = v.clone();
        values.remove(k);
        values.insert(k.clone(), Value::Array(tree::assoc([("services", tmp)])));
    }
    Ok(Value::Array(values))
}

/// The tags of the services that implement the validator's interfaces.
fn autoconfigure(container: &mut ContainerBuilder) {
    for (interface, tag) in AUTOCONFIGURED {
        container
            .register_for_autoconfiguration(interface)
            .add_tag(tag, PhpArray::new());
    }
    container
        .register_for_autoconfiguration(CONSTRAINT)
        .add_tag(
            "container.excluded",
            php_array!["source" => "because it's a validation constraint"],
        );
}

/// Classes that have a constraint as an attribute get the tag
/// `validator.attribute_metadata`.
fn tag_constraint_attributes(container: &mut ContainerBuilder) {
    // The $reflector argument hints at where the attribute could be used
    let reflectors = ["ReflectionClass", "ReflectionMethod", "ReflectionProperty"];
    container.register_attribute_for_autoconfiguration_with_reflector(
        CONSTRAINT,
        Arc::new(
            |definition: &Definition, _: &AttributeMetadata, _: &Reflector| {
                definition.add_tag(ATTRIBUTE_METADATA_TAG, PhpArray::new());
                Ok(())
            },
        ),
        AttributeConfiguratorReflector::Typed(reflectors.map(str::to_owned).to_vec()),
    );
}

/// `#[ExtendsValidationFor]` classes: excluded, and tagged with the class
/// whose metadata they extend.
fn tag_extended_classes(container: &mut ContainerBuilder) {
    container.register_attribute_for_autoconfiguration(
        EXTENDS_VALIDATION_FOR,
        Arc::new(
            |definition: &Definition, attribute: &AttributeMetadata, _: &Reflector| {
                let class = attribute_argument(&attribute.arguments, 0, "class")
                    .cloned()
                    .unwrap_or_default();
                definition
                    .add_tag(ATTRIBUTE_METADATA_TAG, php_array!["for" => class])
                    .add_tag(
                        "container.excluded",
                        php_array!["source" => "because it's a validator constraint extension"],
                    );
                Ok(())
            },
        ),
    );
}

/// `(new $class($path))->getMappedClasses()`; `None` for a file that
/// cannot be read now, or whose loader is not installed.
fn mapped_classes(is_yaml: bool, path: &str) -> Option<Vec<String>> {
    #[cfg(any(feature = "yaml", feature = "xml"))]
    use crate::mapping::loader::LoaderInterface as _;
    #[cfg(feature = "yaml")]
    if is_yaml {
        return crate::mapping::loader::YamlFileLoader::new(path)
            .mapped_classes()?
            .ok();
    }
    #[cfg(feature = "xml")]
    if !is_yaml {
        return crate::mapping::loader::XmlFileLoader::new(path)
            .mapped_classes()?
            .ok();
    }
    let _ = (is_yaml, path);
    None
}

/// The mapping files (`$files`) and the classes that they map.
#[derive(Default)]
struct Mapping {
    xml: PhpArray,
    yml: PhpArray,
    mapped_classes: PhpArray,
}

impl Mapping {
    /// `registerValidatorMapping($container, $config, $files, $mappedClasses)`.
    fn register(container: &mut ContainerBuilder, config: &PhpArray) -> Result<Self> {
        let mut mapping = Self::default();
        // mapping files are collected from the filesystem as literals and handed back to the container,
        // together with the classes they map, so that the chain can skip them for the other classes
        let mut file_recorder = |container: &ContainerBuilder, extension: &str, path: &str| {
            let is_yaml = matches!(extension, "yaml" | "yml");
            let escaped_path = container
                .get_parameter_bag()
                .escape_value(&Value::from(path));
            // a file that cannot be read now is read for every class, which reports the error when it is loaded
            if let Some(classes) = mapped_classes(is_yaml, path) {
                mapping.mapped_classes.insert(
                    config::string(&escaped_path).as_str(),
                    mapping_files::flipped(classes),
                );
            }
            let files = if is_yaml {
                &mut mapping.yml
            } else {
                &mut mapping.xml
            };
            let _ = files.push(escaped_path);
        };

        let parents = ["symfony/framework-bundle", "symfony/validator"];
        if !Classes(container.class_registry()).will_be_available("symfony/form", FORM, &parents) {
            container.remove_definition("validator.form.attribute_metadata");
        }

        for config_dir in mapping_files::bundle_config_dirs(container)? {
            for name in ["validation.yaml", "validation.yml"] {
                let file = format!("{config_dir}/{name}");
                if mapping_files::file_exists(container, &file)? {
                    file_recorder(container, "yml", &file);
                    break;
                }
            }
            let file = format!("{config_dir}/validation.xml");
            if mapping_files::file_exists(container, &file)? {
                file_recorder(container, "xml", &file);
            }
            let dir = format!("{config_dir}/validation");
            mapping_files::from_tracked_dir(container, &dir, &mut file_recorder)?;
        }

        let dir = format!(
            "{}/config/validator",
            mapping_files::project_dir(container)?
        );
        mapping_files::from_tracked_dir(container, &dir, &mut file_recorder)?;
        mapping_files::from_config(container, config, &mut file_recorder)?;
        Ok(mapping)
    }
}
