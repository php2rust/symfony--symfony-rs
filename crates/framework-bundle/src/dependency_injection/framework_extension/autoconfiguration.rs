//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php: the end of
//! `load()`: the mime type, object mapper
//! and `JsonPath` services, and what the container autoconfigures (the
//! interfaces it tags and the attributes it reads).
//!
//! The attribute configurators read the attribute's properties
//! (`get_object_vars()`, `$attribute->name`) from the instance its class's
//! constructor in the class registry makes.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use std::sync::Arc;

use php_value::object::EnumCase;
use php_value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::class_metadata::{AttributeMetadata, Reflector};
use symfony_dependency_injection::container_builder::{
    AttributeConfigurator, AttributeConfiguratorReflector,
};
use symfony_dependency_injection::{ContainerBuilder, Definition, Error, Result};
use symfony_http_kernel::attribute::as_targeted_value_resolver::AsTargetedValueResolver;

use super::Ctx;
use super::php::{Classes, get, isset};

const MIME_TYPES: &str = "Symfony\\Component\\Mime\\MimeTypes";
const OBJECT_MAPPER_INTERFACE: &str = "Symfony\\Component\\ObjectMapper\\ObjectMapperInterface";
const TRANSFORM_CALLABLE_INTERFACE: &str =
    "Symfony\\Component\\ObjectMapper\\TransformCallableInterface";
const CONDITION_CALLABLE_INTERFACE: &str =
    "Symfony\\Component\\ObjectMapper\\ConditionCallableInterface";
const MAP: &str = "Symfony\\Component\\ObjectMapper\\Attribute\\Map";
const REVERSE_CLASS_OBJECT_MAPPER_METADATA_FACTORY: &str =
    "Symfony\\Component\\ObjectMapper\\Metadata\\ReverseClassObjectMapperMetadataFactory";
const JSON_PATH_CRAWLER: &str = "Symfony\\Component\\JsonPath\\JsonPathCrawler";
const AS_JSON_PATH_FUNCTION: &str = "Symfony\\Component\\JsonPath\\Attribute\\AsJsonPathFunction";
const AS_PERIODIC_TASK: &str = "Symfony\\Component\\Scheduler\\Attribute\\AsPeriodicTask";
const AS_CRON_TASK: &str = "Symfony\\Component\\Scheduler\\Attribute\\AsCronTask";

/// `registerForAutoconfiguration($interface)->addTag($tag, $attributes)`.
const INTERFACE_TAGS: &[(&str, &str)] = &[
    (
        "Symfony\\Component\\Asset\\PackageInterface",
        "assets.package",
    ),
    (
        "Symfony\\Component\\AssetMapper\\Compiler\\AssetCompilerInterface",
        "asset_mapper.compiler",
    ),
    (
        "Symfony\\Contracts\\Cache\\CallbackInterface",
        "container.reversible",
    ),
    (
        "Symfony\\Component\\HttpKernel\\Controller\\ValueResolverInterface",
        "controller.argument_value_resolver",
    ),
    (
        "Symfony\\Bundle\\FrameworkBundle\\Controller\\AbstractController",
        "controller.service_arguments",
    ),
    (
        "Symfony\\Component\\HttpKernel\\DataCollector\\DataCollectorInterface",
        "data_collector",
    ),
];

/// The interfaces after `FormTypeInterface` (whose tag has attributes).
const INTERFACE_TAGS_AFTER_FORM_TYPE: &[(&str, &str)] = &[
    (
        "Symfony\\Component\\Form\\FormTypeGuesserInterface",
        "form.type_guesser",
    ),
    (
        "Symfony\\Component\\Form\\FormTypeExtensionInterface",
        "form.type_extension",
    ),
    (
        "Symfony\\Component\\HttpKernel\\CacheClearer\\CacheClearerInterface",
        "kernel.cache_clearer",
    ),
    (
        "Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface",
        "kernel.cache_warmer",
    ),
    (
        "Symfony\\Contracts\\Translation\\LocaleAwareInterface",
        "kernel.locale_aware",
    ),
    (
        "Symfony\\Component\\PropertyInfo\\PropertyListExtractorInterface",
        "property_info.list_extractor",
    ),
    (
        "Symfony\\Component\\PropertyInfo\\PropertyTypeExtractorInterface",
        "property_info.type_extractor",
    ),
    (
        "Symfony\\Component\\PropertyInfo\\Extractor\\ConstructorArgumentTypeExtractorInterface",
        "property_info.constructor_extractor",
    ),
    (
        "Symfony\\Component\\PropertyInfo\\PropertyDescriptionExtractorInterface",
        "property_info.description_extractor",
    ),
    (
        "Symfony\\Component\\PropertyInfo\\PropertyAccessExtractorInterface",
        "property_info.access_extractor",
    ),
    (
        "Symfony\\Component\\PropertyInfo\\PropertyInitializableExtractorInterface",
        "property_info.initializable_extractor",
    ),
    (
        "Symfony\\Component\\Serializer\\Encoder\\EncoderInterface",
        "serializer.encoder",
    ),
    (
        "Symfony\\Component\\Serializer\\Encoder\\DecoderInterface",
        "serializer.encoder",
    ),
    (
        "Symfony\\Component\\Serializer\\Normalizer\\NormalizerInterface",
        "serializer.normalizer",
    ),
    (
        "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface",
        "serializer.normalizer",
    ),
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
    (
        "Symfony\\Component\\Messenger\\Handler\\BatchHandlerInterface",
        "messenger.message_handler",
    ),
    (
        "Symfony\\Component\\Messenger\\Transport\\TransportFactoryInterface",
        "messenger.transport_factory",
    ),
    (
        "Symfony\\Component\\Mime\\MimeTypeGuesserInterface",
        "mime.mime_type_guesser",
    ),
];

/// An attribute configurator.
pub(super) fn configurator(
    body: impl Fn(&Definition, &AttributeMetadata, &Reflector) -> Result<()> + Send + Sync + 'static,
) -> AttributeConfigurator {
    Arc::new(body)
}

/// The reflector types `\ReflectionClass|\ReflectionMethod`.
fn class_or_method() -> AttributeConfiguratorReflector {
    AttributeConfiguratorReflector::Typed(vec![
        "ReflectionClass".to_owned(),
        "ReflectionMethod".to_owned(),
    ])
}

/// `$attribute->$property` of the attribute's instance.
pub(super) fn property(
    classes: &Classes,
    attribute: &AttributeMetadata,
    name: &str,
) -> Result<Value> {
    Ok(get(&classes.attribute_vars(attribute)?, name).clone())
}

/// `$attribute->name ? ['name' => $attribute->name] : []`.
fn name_tag(classes: &Classes, attribute: &AttributeMetadata) -> Result<PhpArray> {
    let name = property(classes, attribute, "name")?;
    Ok(if name.is_truthy() {
        php_array!["name" => name]
    } else {
        PhpArray::new()
    })
}

/// The `container.excluded` tag with its source.
fn excluded(source: &str) -> PhpArray {
    php_array!["source" => source]
}

/// `$attribute->name` of a class the attribute names on a method or a
/// class: the reflector's class name.
fn reflector_class_name(reflector: &Reflector) -> String {
    match reflector {
        Reflector::Class(class)
        | Reflector::Method { class, .. }
        | Reflector::Property { class, .. } => class.name.clone(),
        Reflector::Parameter { .. } => String::new(),
    }
}

/// `$tagAttributes['method'] = $reflector->getName()` for a method, after
/// checking the attribute declares none (`$message` gives the error).
fn method_tag(
    tag_attributes: &mut PhpArray,
    reflector: &Reflector,
    message: impl Fn(&str, &str) -> String,
) -> Result<()> {
    if let Reflector::Method { class, method } = reflector {
        if isset(tag_attributes, "method") {
            return Err(Error::logic(message(&class.name, &method.name)));
        }
        tag_attributes.insert("method", Value::from(method.name.as_str()));
    }
    Ok(())
}

/// What `load()` does after the sections: the mime type, object mapper
/// and `JsonPath` services, and the autoconfiguration.
#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, kept in its order"
)]
pub(super) fn register(ctx: &Ctx) -> Result<()> {
    let classes = ctx.classes.clone();
    if classes.will_be_available("symfony/mime", MIME_TYPES, &["symfony/framework-bundle"]) {
        ctx.load("mime_type.php")?;
    }

    if classes.will_be_available(
        "symfony/object-mapper",
        OBJECT_MAPPER_INTERFACE,
        &["symfony/framework-bundle"],
    ) {
        ctx.load("object_mapper.php")?;
        let mut c = ctx.c();
        c.register_for_autoconfiguration(TRANSFORM_CALLABLE_INTERFACE)
            .add_tag("object_mapper.transform_callable", PhpArray::new());
        c.register_for_autoconfiguration(CONDITION_CALLABLE_INTERFACE)
            .add_tag("object_mapper.condition_callable", PhpArray::new());
        let registry = classes.clone();
        c.register_attribute_for_autoconfiguration_with_reflector(
            MAP,
            configurator(move |definition, attribute, reflector| {
                let name = Value::from(reflector_class_name(reflector));
                let or_name = |v: Value| if v.is_null() { name.clone() } else { v };
                definition.add_resource_tag(
                    "object_mapper.map",
                    php_array![
                        "source" => or_name(property(&registry, attribute, "source")?),
                        "target" => or_name(property(&registry, attribute, "target")?),
                    ],
                );
                Ok(())
            }),
            AttributeConfiguratorReflector::Typed(vec!["ReflectionClass".to_owned()]),
        );

        if !classes.class_exists(REVERSE_CLASS_OBJECT_MAPPER_METADATA_FACTORY) {
            c.remove_definition("object_mapper.metadata_factory.reverse_class");
        }
    }

    if classes.will_be_available(
        "symfony/json-path",
        JSON_PATH_CRAWLER,
        &["symfony/framework-bundle"],
    ) {
        ctx.load("json_path.php")?;
        let registry = classes.clone();
        ctx.c().register_attribute_for_autoconfiguration_with_reflector(
            AS_JSON_PATH_FUNCTION,
            configurator(move |definition, attribute, reflector| {
                let Reflector::Class(class) = reflector else {
                    return Ok(());
                };
                let Some((_, invoke)) = registry.0.find_method(class, "__invoke") else {
                    return Err(Error::logic(format!(
                        "The \"{AS_JSON_PATH_FUNCTION}\" attribute can only be applied to invokable classes, \"{}\" is not invokable.",
                        class.name
                    )));
                };
                let vars = registry.attribute_vars(attribute)?;
                let return_type = get(&vars, "returnType");
                let return_type = return_type
                    .as_object()
                    .and_then(|o| o.downcast_ref::<EnumCase>())
                    .and_then(|c| c.value().cloned())
                    .unwrap_or_default();
                let arity = invoke.parameters.iter().filter(|p| !p.is_optional).count();

                definition.add_tag(
                    "json_path.function",
                    php_array![
                        "name" => get(&vars, "name").clone(),
                        "return_type" => return_type,
                        "arity" => i64::try_from(arity).unwrap_or(i64::MAX),
                    ],
                );
                Ok(())
            }),
            AttributeConfiguratorReflector::Typed(vec!["ReflectionClass".to_owned()]),
        );
    }

    let mut c = ctx.c();
    tag_interfaces(&mut c, INTERFACE_TAGS);
    c.register_for_autoconfiguration("Symfony\\Component\\Form\\FormTypeInterface")
        .add_tag(
            "form.type",
            php_array!["csrf_token_id" => "%.form.type_extension.csrf.token_id%"],
        );
    tag_interfaces(&mut c, INTERFACE_TAGS_AFTER_FORM_TYPE);

    c.register_attribute_for_autoconfiguration(
        "Symfony\\Component\\HttpKernel\\Attribute\\AsController",
        configurator(|definition, _, _| {
            definition.add_tag("controller.service_arguments", PhpArray::new());
            Ok(())
        }),
    );
    c.register_attribute_for_autoconfiguration_with_reflector(
        "Symfony\\Component\\Routing\\Attribute\\Route",
        configurator(|definition, _, _| {
            definition
                .add_tag("controller.service_arguments", PhpArray::new())
                .add_tag("routing.controller", PhpArray::new());
            Ok(())
        }),
        class_or_method(),
    );
    let registry = classes.clone();
    c.register_attribute_for_autoconfiguration(
        "Symfony\\Component\\RemoteEvent\\Attribute\\AsRemoteEventConsumer",
        configurator(move |definition, attribute, _| {
            definition.add_tag(
                "remote_event.consumer",
                php_array!["consumer" => property(&registry, attribute, "name")?],
            );
            Ok(())
        }),
    );
    let registry = classes.clone();
    c.register_attribute_for_autoconfiguration_with_reflector(
        "Symfony\\Component\\Messenger\\Attribute\\AsMessageHandler",
        configurator(move |definition, attribute, reflector| {
            let mut tag_attributes = registry.attribute_vars(attribute)?;
            let from_transport = get(&tag_attributes, "fromTransport").clone();
            tag_attributes.insert("from_transport", from_transport);
            tag_attributes.remove(&Key::from("fromTransport"));
            method_tag(&mut tag_attributes, reflector, |class, method| {
                format!(
                    "AsMessageHandler attribute cannot declare a method on \"{class}::{method}()\"."
                )
            })?;
            definition.add_tag("messenger.message_handler", tag_attributes);
            Ok(())
        }),
        class_or_method(),
    );
    let registry = classes.clone();
    c.register_attribute_for_autoconfiguration(
        AsTargetedValueResolver::CLASS,
        configurator(move |definition, attribute, _| {
            definition.add_tag(
                "controller.targeted_value_resolver",
                name_tag(&registry, attribute)?,
            );
            Ok(())
        }),
    );
    let registry = classes.clone();
    c.register_attribute_for_autoconfiguration(
        "Symfony\\Component\\Console\\Attribute\\AsTargetedValueResolver",
        configurator(move |definition, attribute, _| {
            definition.add_tag(
                "console.targeted_value_resolver",
                name_tag(&registry, attribute)?,
            );
            Ok(())
        }),
    );
    let registry = classes.clone();
    c.register_attribute_for_autoconfiguration(
        "Symfony\\Component\\Scheduler\\Attribute\\AsSchedule",
        configurator(move |definition, attribute, _| {
            definition.add_tag(
                "scheduler.schedule_provider",
                php_array!["name" => property(&registry, attribute, "name")?],
            );
            Ok(())
        }),
    );
    for task_attribute_class in [AS_PERIODIC_TASK, AS_CRON_TASK] {
        let registry = classes.clone();
        c.register_attribute_for_autoconfiguration_with_reflector(
            task_attribute_class,
            configurator(move |definition, attribute, reflector| {
                let mut tag_attributes = registry.attribute_vars(attribute)?;
                let class = attribute.class.trim_start_matches('\\');
                // get_object_vars($attribute) + ['trigger' => ...]
                if !tag_attributes.contains_key(&Key::from("trigger")) {
                    let trigger = if class.eq_ignore_ascii_case(AS_PERIODIC_TASK) {
                        "every"
                    } else {
                        "cron"
                    };
                    tag_attributes.insert("trigger", Value::from(trigger));
                }
                method_tag(&mut tag_attributes, reflector, |declaring, method| {
                    format!(
                        "\"{class}\" attribute cannot declare a method on \"{declaring}::{method}()\"."
                    )
                })?;
                definition.add_tag("scheduler.task", tag_attributes);
                Ok(())
            }),
            class_or_method(),
        );
    }

    c.register_for_autoconfiguration("Symfony\\Component\\Validator\\Constraint")
        .add_tag(
            "container.excluded",
            excluded("because it's a validation constraint"),
        );
    let registry = classes.clone();
    c.register_attribute_for_autoconfiguration(
        "Symfony\\Component\\Messenger\\Attribute\\AsMessage",
        configurator(move |definition, attribute, _| {
            definition.add_tag(
                "container.excluded",
                excluded("because it's a messenger message"),
            );
            definition.add_tag(
                "messenger.message",
                php_array![
                    "serializedTypeName" => property(&registry, attribute, "serializedTypeName")?,
                ],
            );
            Ok(())
        }),
    );
    for (class, source) in [
        (
            "Doctrine\\ORM\\Mapping\\Entity",
            "because it's a Doctrine entity",
        ),
        (
            "Doctrine\\ORM\\Mapping\\Embeddable",
            "because it's a Doctrine embeddable",
        ),
        (
            "Doctrine\\ORM\\Mapping\\MappedSuperclass",
            "because it's a Doctrine mapped superclass",
        ),
    ] {
        c.register_attribute_for_autoconfiguration(
            class,
            configurator(move |definition, _, _| {
                definition.add_tag("container.excluded", excluded(source));
                Ok(())
            }),
        );
    }

    let registry = classes;
    c.register_attribute_for_autoconfiguration(
        "Symfony\\Component\\JsonStreamer\\Attribute\\JsonStreamable",
        configurator(move |definition, attribute, _| {
            let vars = registry.attribute_vars(attribute)?;
            definition
                .add_tag(
                    "json_streamer.streamable",
                    php_array![
                        "object" => get(&vars, "asObject").clone(),
                        "list" => get(&vars, "asList").clone(),
                    ],
                )
                .add_tag(
                    "container.excluded",
                    excluded("because it's a streamable JSON"),
                );
            Ok(())
        }),
    );
    Ok(())
}

/// `registerForAutoconfiguration($interface)->addTag($tag)` for each.
fn tag_interfaces(container: &mut ContainerBuilder, tags: &[(&str, &str)]) {
    for (interface, tag) in tags {
        container
            .register_for_autoconfiguration(interface)
            .add_tag(tag, PhpArray::new());
    }
}
