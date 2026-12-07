//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php: its smaller
//! component sections:
//! `registerPropertyAccessConfiguration()`,
//! `registerPropertyInfoConfiguration()`, `registerTypeInfoConfiguration()`,
//! `registerUidConfiguration()`, and what `registerWorkflowConfiguration()`
//! and `registerValidationConfiguration()` do when the section is
//! disabled.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::argument::ServiceLocatorArgument;
use symfony_dependency_injection::{Error, Reference, Result};

use super::php::{get, isset};
use super::{Ctx, FrameworkExtension, VALIDATION, not_ported};

const PROPERTY_INFO_EXTRACTOR_INTERFACE: &str =
    "Symfony\\Component\\PropertyInfo\\PropertyInfoExtractorInterface";
const PHP_DOC_PARSER: &str = "PHPStan\\PhpDocParser\\Parser\\PhpDocParser";
const CONTEXT_FACTORY: &str = "phpDocumentor\\Reflection\\Types\\ContextFactory";
const DOC_BLOCK_FACTORY_INTERFACE: &str = "phpDocumentor\\Reflection\\DocBlockFactoryInterface";
const PHP_STAN_EXTRACTOR: &str = "Symfony\\Component\\PropertyInfo\\Extractor\\PhpStanExtractor";
const PHP_DOC_EXTRACTOR: &str = "Symfony\\Component\\PropertyInfo\\Extractor\\PhpDocExtractor";
const TYPE: &str = "Symfony\\Component\\TypeInfo\\Type";
const STRING_TYPE_RESOLVER: &str = "Symfony\\Component\\TypeInfo\\TypeResolver\\StringTypeResolver";
const PHP_DOC_AWARE_REFLECTION_TYPE_RESOLVER: &str =
    "Symfony\\Component\\TypeInfo\\TypeResolver\\PhpDocAwareReflectionTypeResolver";
const UUID_V4: &str = "Symfony\\Component\\Uid\\UuidV4";
const UUID47_TRANSFORMER: &str = "Symfony\\Component\\Uid\\Uuid47Transformer";
const WORKFLOW: &str = "Symfony\\Component\\Workflow\\Workflow";

/// `PropertyAccessor::MAGIC_GET`, `MAGIC_SET` and `MAGIC_CALL`.
const MAGIC_GET: i64 = 1;
const MAGIC_SET: i64 = 1 << 1;
const MAGIC_CALL: i64 = 1 << 2;
/// `PropertyAccessor::THROW_ON_INVALID_INDEX` and
/// `THROW_ON_INVALID_PROPERTY_PATH`.
const THROW_ON_INVALID_INDEX: i64 = 1;
const THROW_ON_INVALID_PROPERTY_PATH: i64 = 2;

impl FrameworkExtension {
    /// `registerPropertyAccessConfiguration($config, $container, $loader)`.
    pub(super) fn register_property_access_configuration(
        &self,
        config: &Value,
        ctx: &Ctx,
    ) -> Result<()> {
        if !self.read_config_enabled("property_access", ctx, config)? {
            return Ok(());
        }
        let config = config.as_array().cloned().unwrap_or_default();

        ctx.load("property_access.php")?;

        let flag = |key: &str, bit: i64| {
            if get(&config, key).is_truthy() {
                bit
            } else {
                0
            }
        };
        let magic_methods = flag("magic_call", MAGIC_CALL)
            | flag("magic_get", MAGIC_GET)
            | flag("magic_set", MAGIC_SET);

        let throw = flag("throw_exception_on_invalid_index", THROW_ON_INVALID_INDEX)
            | flag(
                "throw_exception_on_invalid_property_path",
                THROW_ON_INVALID_PROPERTY_PATH,
            );

        ctx.c()
            .get_definition("property_accessor")?
            .replace_argument(0, magic_methods)?
            .replace_argument(1, throw)?;
        Ok(())
    }

    /// `registerPropertyInfoConfiguration($config, $container, $loader)`.
    pub(super) fn register_property_info_configuration(config: &PhpArray, ctx: &Ctx) -> Result<()> {
        let classes = &ctx.classes;
        if !classes.interface_exists(PROPERTY_INFO_EXTRACTOR_INTERFACE) {
            return Err(Error::logic(
                "PropertyInfo support cannot be enabled as the PropertyInfo component is not installed. Try running \"composer require symfony/property-info\".",
            ));
        }

        ctx.load("property_info.php")?;

        let mut c = ctx.c();
        if !get(config, "with_constructor_extractor").is_truthy() {
            c.remove_definition("property_info.constructor_extractor");
        }

        if classes.will_be_available(PHP_DOC_PARSER) && classes.will_be_available(CONTEXT_FACTORY) {
            let definition =
                c.register("property_info.phpstan_extractor", Some(PHP_STAN_EXTRACTOR))?;
            definition.add_tag(
                "property_info.type_extractor",
                php_array!["priority" => -1000],
            );
            definition.add_tag(
                "property_info.constructor_extractor",
                php_array!["priority" => -1000],
            );
        }

        if classes.will_be_available(DOC_BLOCK_FACTORY_INTERFACE) {
            let definition =
                c.register("property_info.php_doc_extractor", Some(PHP_DOC_EXTRACTOR))?;
            definition.add_tag(
                "property_info.description_extractor",
                php_array!["priority" => -1000],
            );
            definition.add_tag(
                "property_info.type_extractor",
                php_array!["priority" => -1001],
            );
            definition.add_tag(
                "property_info.constructor_extractor",
                php_array!["priority" => -1001],
            );
        }

        if c.get_parameter("kernel.debug")?.is_truthy() {
            c.remove_definition("property_info.cache");
        }
        Ok(())
    }

    /// `registerTypeInfoConfiguration($config, $container, $loader)`.
    pub(super) fn register_type_info_configuration(config: &PhpArray, ctx: &Ctx) -> Result<()> {
        if !ctx.classes.class_exists(TYPE) {
            return Err(Error::logic(
                "TypeInfo support cannot be enabled as the TypeInfo component is not installed. Try running \"composer require symfony/type-info\".",
            ));
        }

        ctx.load("type_info.php")?;

        if ctx.classes.will_be_available(PHP_DOC_PARSER) {
            let mut c = ctx.c();
            c.register("type_info.resolver.string", Some(STRING_TYPE_RESOLVER))?
                .set_arguments(PhpArray::list([
                    Value::Null,
                    Value::Null,
                    get(config, "aliases").clone(),
                ]));

            for (id, inner) in [
                (
                    "type_info.resolver.reflection_parameter.phpdoc_aware",
                    "type_info.resolver.reflection_parameter",
                ),
                (
                    "type_info.resolver.reflection_property.phpdoc_aware",
                    "type_info.resolver.reflection_property",
                ),
                (
                    "type_info.resolver.reflection_return.phpdoc_aware",
                    "type_info.resolver.reflection_return",
                ),
            ] {
                c.register(id, Some(PHP_DOC_AWARE_REFLECTION_TYPE_RESOLVER))?
                    .set_arguments(PhpArray::list([
                        Value::from(Reference::new(inner)),
                        Value::from(Reference::new("type_info.resolver.string")),
                        Value::from(Reference::new("type_info.type_context_factory")),
                    ]));
            }

            let argument = c.get_definition("type_info.resolver")?.argument(0)?;
            if let Some(resolvers_locator) = ServiceLocatorArgument::from_value(&argument) {
                // [...] + $resolversLocator->getValues()
                let mut values = php_array![
                    "string" => Reference::new("type_info.resolver.string"),
                    "ReflectionParameter" => Reference::new("type_info.resolver.reflection_parameter.phpdoc_aware"),
                    "ReflectionProperty" => Reference::new("type_info.resolver.reflection_property.phpdoc_aware"),
                    "ReflectionFunctionAbstract" => Reference::new("type_info.resolver.reflection_return.phpdoc_aware"),
                ];
                for (key, value) in resolvers_locator.values().iter() {
                    if !values.contains_key(key) {
                        values.insert(key.clone(), value.clone());
                    }
                }
                resolvers_locator.set_values(values);
            }

            c.get_definition("type_info.type_context_factory")?
                .replace_argument(1, get(config, "aliases").clone())?;
        }
        Ok(())
    }

    /// `registerUidConfiguration($config, $container, $loader)`.
    pub(super) fn register_uid_configuration(config: &PhpArray, ctx: &Ctx) -> Result<()> {
        ctx.load("uid.php")?;

        let mut c = ctx.c();
        c.get_definition("uuid.factory")?
            .set_arguments(PhpArray::list([
                get(config, "default_uuid_version").clone(),
                get(config, "time_based_uuid_version").clone(),
                get(config, "name_based_uuid_version").clone(),
                Value::from(UUID_V4),
                get(config, "time_based_uuid_node").clone(),
                get(config, "name_based_uuid_namespace").clone(),
            ]));

        if isset(config, "name_based_uuid_namespace") {
            c.get_definition("name_based_uuid.factory")?
                .set_arguments(PhpArray::list([
                    get(config, "name_based_uuid_namespace").clone()
                ]));
        }

        if !ctx.classes.class_exists(UUID47_TRANSFORMER) {
            c.remove_definition("uuid47_transformer");
            c.remove_alias(UUID47_TRANSFORMER);
        } else if isset(config, "uuid47_secret") {
            c.get_definition("uuid47_transformer")?
                .set_arguments(PhpArray::list([get(config, "uuid47_secret").clone()]));
        }
        Ok(())
    }

    /// `registerWorkflowConfiguration($config, $container, $loader)`.
    pub(super) fn register_workflow_configuration(config: &Value, ctx: &Ctx) -> Result<()> {
        if !super::php::at(config, "enabled").is_truthy() {
            ctx.c().remove_definition("console.command.workflow_dump");

            return Ok(());
        }

        if !ctx.classes.class_exists(WORKFLOW) {
            return Err(Error::logic(
                "Workflow support cannot be enabled as the Workflow component is not installed. Try running \"composer require symfony/workflow\".",
            ));
        }

        Err(not_ported("workflows"))
    }

    /// `registerValidationConfiguration($config, $container, $loader, $propertyInfoEnabled)`.
    pub(super) fn register_validation_configuration(
        &self,
        config: &Value,
        ctx: &Ctx,
        _property_info_enabled: bool,
    ) -> Result<()> {
        if !self.read_config_enabled("validation", ctx, config)? {
            let mut c = ctx.c();
            c.remove_definition("console.command.validator_debug");
            c.remove_definition(".console.validate_question_input_listener");

            return Ok(());
        }

        if !ctx.classes.class_exists(VALIDATION) {
            return Err(Error::logic(
                "Validation support cannot be enabled as the Validator component is not installed. Try running \"composer require symfony/validator\".",
            ));
        }

        Err(not_ported("validation"))
    }
}
