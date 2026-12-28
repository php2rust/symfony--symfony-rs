//! The service definitions of `Resources/config/web.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/web.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, inline_service, param, service, service_closure,
    tagged_locator,
};

const ABSTRACT_CONTROLLER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Controller\\AbstractController";
const ARGUMENT_METADATA_FACTORY: &str =
    "Symfony\\Component\\HttpKernel\\ControllerMetadata\\ArgumentMetadataFactory";
const ARGUMENT_RESOLVER: &str = "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver";
const BACKED_ENUM_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\BackedEnumValueResolver";
const CACHE: &str = "Symfony\\Component\\HttpKernel\\Attribute\\Cache";
const CACHE_ATTRIBUTE_LISTENER: &str =
    "Symfony\\Component\\HttpKernel\\EventListener\\CacheAttributeListener";
const CACHE_ITEM_POOL_INTERFACE: &str = "Psr\\Cache\\CacheItemPoolInterface";
const CONSTANT_FUNCTION_PROVIDER: &str =
    "Symfony\\Component\\ExpressionLanguage\\ConstantFunctionProvider";
const CONTROLLER_ATTRIBUTES_LISTENER: &str =
    "Symfony\\Component\\HttpKernel\\EventListener\\ControllerAttributesListener";
const CONTROLLER_HELPER: &str = "Symfony\\Bundle\\FrameworkBundle\\Controller\\ControllerHelper";
const CONTROLLER_RESOLVER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Controller\\ControllerResolver";
const DATE_TIME_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\DateTimeValueResolver";
const DEFAULT_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\DefaultValueResolver";
const DISALLOW_ROBOTS_INDEXING_LISTENER: &str =
    "Symfony\\Component\\HttpKernel\\EventListener\\DisallowRobotsIndexingListener";
const ENTITY_VALUE_RESOLVER: &str =
    "Symfony\\Bridge\\Doctrine\\ArgumentResolver\\EntityValueResolver";
const ERROR_CONTROLLER: &str = "Symfony\\Component\\HttpKernel\\Controller\\ErrorController";
const ERROR_LISTENER: &str = "Symfony\\Component\\HttpKernel\\EventListener\\ErrorListener";
const EXPRESSION_LANGUAGE: &str = "Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage";
const IS_SIGNATURE_VALID_ATTRIBUTE_LISTENER: &str =
    "Symfony\\Component\\HttpKernel\\EventListener\\IsSignatureValidAttributeListener";
const LOCALE_LISTENER: &str = "Symfony\\Component\\HttpKernel\\EventListener\\LocaleListener";
const LOCK: &str = "Symfony\\Component\\HttpKernel\\Attribute\\Lock";
const LOCK_ATTRIBUTE_LISTENER: &str =
    "Symfony\\Component\\HttpKernel\\EventListener\\LockAttributeListener";
const LOCK_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\LockValueResolver";
const MAP_QUERY_STRING: &str = "Symfony\\Component\\HttpKernel\\Attribute\\MapQueryString";
const MAP_REQUEST_PAYLOAD: &str = "Symfony\\Component\\HttpKernel\\Attribute\\MapRequestPayload";
const PHP_ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\PhpArrayAdapter";
const QUERY_PARAMETER_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\QueryParameterValueResolver";
const RATE_LIMIT: &str = "Symfony\\Component\\HttpKernel\\Attribute\\RateLimit";
const RATE_LIMIT_ATTRIBUTE_LISTENER: &str =
    "Symfony\\Component\\HttpKernel\\EventListener\\RateLimitAttributeListener";
const RATE_LIMIT_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\RateLimitValueResolver";
const REQUEST_ATTRIBUTE_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\RequestAttributeValueResolver";
const REQUEST_HEADER_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\RequestHeaderValueResolver";
const REQUEST_PAYLOAD_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\RequestPayloadValueResolver";
const REQUEST_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\RequestValueResolver";
const RESPONSE_LISTENER: &str = "Symfony\\Component\\HttpKernel\\EventListener\\ResponseListener";
const SERIALIZE_CONTROLLER_RESULT_ATTRIBUTE_LISTENER: &str =
    "Symfony\\Component\\HttpKernel\\EventListener\\SerializeControllerResultAttributeListener";
const SERIALIZE_CONTROLLER_RESULT_CACHE_WARMER: &str =
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\SerializeControllerResultCacheWarmer";
const SERVICE_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\ServiceValueResolver";
const SESSION_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\SessionValueResolver";
const UPLOADED_FILE_DENORMALIZER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\UploadedFileDenormalizer";
const VALIDATE_REQUEST_LISTENER: &str =
    "Symfony\\Component\\HttpKernel\\EventListener\\ValidateRequestListener";
const VARIADIC_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\VariadicValueResolver";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let constant_function_provider =
        if super::class_exists(container.container(), CONSTANT_FUNCTION_PROVIDER) {
            php_array![
                inline_service(Some(CONSTANT_FUNCTION_PROVIDER))
                    .args(php_array![php_array!["*", "*::*"]])?
            ]
        } else {
            PhpArray::new()
        };
    let services = container.services()?;
    services
        .set(Some("controller_resolver"), Some(CONTROLLER_RESOLVER))?
        .args(php_array![
            service("service_container"),
            service("logger").ignore_on_invalid()
        ])?
        .call(
            "allowControllers",
            php_array![php_array![ABSTRACT_CONTROLLER]],
            false,
        )?
        .tag("monolog.logger", php_array!["channel" => "request"])?;
    services.set(
        Some("argument_metadata_factory"),
        Some(ARGUMENT_METADATA_FACTORY),
    )?;
    services
        .set(Some("argument_resolver"), Some(ARGUMENT_RESOLVER))?
        .args(php_array![
            service("argument_metadata_factory"),
            abstract_arg("argument value resolvers"),
            abstract_arg("targeted value resolvers")
        ])?;
    services
        .set(
            Some("argument_resolver.backed_enum_resolver"),
            Some(BACKED_ENUM_VALUE_RESOLVER),
        )?
        .tag(
            "controller.argument_value_resolver",
            php_array!["priority" => 100, "name" => BACKED_ENUM_VALUE_RESOLVER],
        )?;
    services
        .set(
            Some("argument_resolver.datetime"),
            Some(DATE_TIME_VALUE_RESOLVER),
        )?
        .args(php_array![service("clock").null_on_invalid()])?
        .tag(
            "controller.argument_value_resolver",
            php_array!["priority" => 100, "name" => DATE_TIME_VALUE_RESOLVER],
        )?;
    services
        .set(
            Some("argument_resolver.request_payload"),
            Some(REQUEST_PAYLOAD_VALUE_RESOLVER),
        )?
        .args(php_array![
            service("serializer"),
            service("validator").null_on_invalid(),
            service("translator").null_on_invalid(),
            param("validator.translation_domain"),
            service("controller.expression_language").null_on_invalid()
        ])?
        .tag(
            "controller.targeted_value_resolver",
            php_array!["name" => REQUEST_PAYLOAD_VALUE_RESOLVER],
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .lazy(true)?;
    services
        .set(
            Some("serializer.denormalizer.uploaded_file"),
            Some(UPLOADED_FILE_DENORMALIZER),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => 1000],
        )?;
    services
        .set(
            Some("argument_resolver.request_attribute"),
            Some(REQUEST_ATTRIBUTE_VALUE_RESOLVER),
        )?
        .tag(
            "controller.argument_value_resolver",
            php_array!["priority" => 100, "name" => REQUEST_ATTRIBUTE_VALUE_RESOLVER],
        )?;
    services.set(Some("argument_resolver.request"), Some(REQUEST_VALUE_RESOLVER))?.tag("controller.argument_value_resolver", php_array!["priority" => 120, "before" => ENTITY_VALUE_RESOLVER, "name" => REQUEST_VALUE_RESOLVER])?;
    services.set(Some("argument_resolver.session"), Some(SESSION_VALUE_RESOLVER))?.tag("controller.argument_value_resolver", php_array!["priority" => 120, "before" => ENTITY_VALUE_RESOLVER, "name" => SESSION_VALUE_RESOLVER])?;
    services
        .set(
            Some("argument_resolver.service"),
            Some(SERVICE_VALUE_RESOLVER),
        )?
        .args(php_array![abstract_arg(
            "service locator, set in RegisterControllerArgumentLocatorsPass"
        )])?
        .tag(
            "controller.argument_value_resolver",
            php_array!["priority" => -50, "name" => SERVICE_VALUE_RESOLVER],
        )?;
    services
        .set(
            Some("argument_resolver.default"),
            Some(DEFAULT_VALUE_RESOLVER),
        )?
        .tag(
            "controller.argument_value_resolver",
            php_array!["priority" => -100, "name" => DEFAULT_VALUE_RESOLVER],
        )?;
    services
        .set(
            Some("argument_resolver.variadic"),
            Some(VARIADIC_VALUE_RESOLVER),
        )?
        .tag(
            "controller.argument_value_resolver",
            php_array!["priority" => -150, "name" => VARIADIC_VALUE_RESOLVER],
        )?;
    services
        .set(
            Some("argument_resolver.query_parameter_value_resolver"),
            Some(QUERY_PARAMETER_VALUE_RESOLVER),
        )?
        .tag(
            "controller.targeted_value_resolver",
            php_array!["name" => QUERY_PARAMETER_VALUE_RESOLVER],
        )?;
    services
        .set(
            Some("argument_resolver.header_value_resolver"),
            Some(REQUEST_HEADER_VALUE_RESOLVER),
        )?
        .tag(
            "controller.targeted_value_resolver",
            php_array!["name" => REQUEST_HEADER_VALUE_RESOLVER],
        )?;
    services
        .set(Some("response_listener"), Some(RESPONSE_LISTENER))?
        .args(php_array![
            param("kernel.charset"),
            abstract_arg("The \"set_content_language_from_locale\" config value")
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(Some("locale_listener"), Some(LOCALE_LISTENER))?
        .args(php_array![
            service("request_stack"),
            param("kernel.default_locale"),
            service("router").ignore_on_invalid(),
            abstract_arg("The \"set_locale_from_accept_language\" config value"),
            param("kernel.enabled_locales")
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("validate_request_listener"),
            Some(VALIDATE_REQUEST_LISTENER),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("disallow_search_engine_index_response_listener"),
            Some(DISALLOW_ROBOTS_INDEXING_LISTENER),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(Some("error_controller"), Some(ERROR_CONTROLLER))?
        .public()?
        .args(php_array![
            service("http_kernel"),
            param("kernel.error_controller"),
            service("error_renderer")
        ])?;
    services
        .set(Some("exception_listener"), Some(ERROR_LISTENER))?
        .args(php_array![
            param("kernel.error_controller"),
            service("logger").null_on_invalid(),
            param("kernel.debug"),
            abstract_arg("an exceptions to log & status code mapping"),
            abstract_arg("list of loggers by log_channel")
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "request"])?;
    services
        .set(
            Some("kernel.controller_attributes_listener"),
            Some(CONTROLLER_ATTRIBUTES_LISTENER),
        )?
        .args(php_array![
            abstract_arg("attributes with listeners by event"),
            service("controller.expression_language").null_on_invalid()
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("controller.cache_attribute_listener"),
            Some(CACHE_ATTRIBUTE_LISTENER),
        )?
        .args(php_array![
            service("controller.expression_language").null_on_invalid()
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("kernel.reset", php_array!["method" => "?reset"])?;
    services
        .set(
            Some("controller.is_signature_valid_attribute_listener"),
            Some(IS_SIGNATURE_VALID_ATTRIBUTE_LISTENER),
        )?
        .args(php_array![service("uri_signer")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("lock.attribute_listener"),
            Some(LOCK_ATTRIBUTE_LISTENER),
        )?
        .args(php_array![
            tagged_locator("lock.factory", Some("name"), PhpArray::new(), true),
            service("request_stack"),
            service("controller.expression_language").null_on_invalid()
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("kernel.reset", php_array!["method" => "reset"])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "lock.factory.abstract"],
        )?;
    services
        .set(Some("argument_resolver.lock"), Some(LOCK_VALUE_RESOLVER))?
        .args(php_array![service("lock.attribute_listener")])?
        .tag(
            "controller.argument_value_resolver",
            php_array!["priority" => 100, "name" => LOCK_VALUE_RESOLVER],
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "lock.attribute_listener"],
        )?;
    services
        .set(Some("controller.helper"), Some(CONTROLLER_HELPER))?
        .tag("container.service_subscriber", PhpArray::new())?;
    services.alias(CONTROLLER_HELPER, "controller.helper")?;
    services.set(Some("controller.expression_language"), Some(EXPRESSION_LANGUAGE))?.lazy(true)?.args(php_array![service("cache.controller_expression_language").null_on_invalid(), constant_function_provider])?.call("registerProvider", php_array![service("security.expression_language_provider").ignore_on_invalid()], false)?.tag("expression_language.compiled", php_array!["attributes" => php_array![MAP_QUERY_STRING => php_array!["validationGroups"], MAP_REQUEST_PAYLOAD => php_array!["validationGroups"], RATE_LIMIT => php_array!["key", "if"], LOCK => php_array!["key"]], "variables" => php_array!["request", "args", "this"]])?.tag("expression_language.compiled", php_array!["string_expressions" => php_array![CACHE => php_array!["if", "lastModified", "etag"]]])?;
    services
        .set(Some("cache.controller_expression_language"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?;
    services
        .set(
            Some("serialize_controller_result_listener"),
            Some(SERIALIZE_CONTROLLER_RESULT_ATTRIBUTE_LISTENER),
        )?
        .args(php_array![
            service_closure("serializer").null_on_invalid(),
            service_closure("object_mapper").null_on_invalid(),
            service_closure("json_streamer.stream_writer").null_on_invalid(),
            service_closure("type_info.resolver").null_on_invalid(),
            service_closure("serialize_controller_result_listener.type_cache").null_on_invalid()
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("serialize_controller_result_listener.cache_warmer"),
            Some(SERIALIZE_CONTROLLER_RESULT_CACHE_WARMER),
        )?
        .args(php_array![
            abstract_arg("controller classes, set in RegisterControllerArgumentLocatorsPass"),
            "%kernel.build_dir%/serialize_controller_result.php",
            service("type_info.resolver").null_on_invalid()
        ])?
        .tag("kernel.cache_warmer", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "json_streamer.stream_writer"],
        )?;
    services
        .set(Some("cache.serialize_controller_result"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "json_streamer.stream_writer"],
        )?;
    services
        .set(
            Some("serialize_controller_result_listener.type_cache"),
            Some(CACHE_ITEM_POOL_INTERFACE),
        )?
        .factory(php_array![PHP_ARRAY_ADAPTER, "create"])?
        .args(php_array![
            "%kernel.build_dir%/serialize_controller_result.php",
            service("cache.serialize_controller_result")
        ])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "json_streamer.stream_writer"],
        )?;
    services
        .set(
            Some("rate_limiter.attribute_listener"),
            Some(RATE_LIMIT_ATTRIBUTE_LISTENER),
        )?
        .args(php_array![
            tagged_locator("rate_limiter", Some("name"), PhpArray::new(), true),
            service("controller.expression_language").null_on_invalid()
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "limiter"],
        )?;
    services
        .set(
            Some("argument_resolver.rate_limit"),
            Some(RATE_LIMIT_VALUE_RESOLVER),
        )?
        .tag(
            "controller.argument_value_resolver",
            php_array!["priority" => 100, "name" => RATE_LIMIT_VALUE_RESOLVER],
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "rate_limiter.attribute_listener"],
        )?;

    Ok(())
}
