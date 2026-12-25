//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\web.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/web.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("controller_resolver"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Controller\\ControllerResolver"),
        )?
        .args(php_array![
            service("service_container"),
            service("logger").ignore_on_invalid(),
        ])?
        .call(
            "allowControllers",
            php_array![php_array![
                "Symfony\\Bundle\\FrameworkBundle\\Controller\\AbstractController",
                "Symfony\\Bundle\\FrameworkBundle\\Controller\\TemplateController",
            ],],
            false,
        )?
        .tag("monolog.logger", php_array!["channel" => "request"])?;
    services.set(
        Some("argument_metadata_factory"),
        Some("Symfony\\Component\\HttpKernel\\ControllerMetadata\\ArgumentMetadataFactory"),
    )?;
    services
        .set(
            Some("argument_resolver"),
            Some("Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver"),
        )?
        .args(php_array![
            service("argument_metadata_factory"),
            abstract_arg("argument value resolvers"),
            abstract_arg("targeted value resolvers"),
        ])?;
    services
        .set(Some("argument_resolver.backed_enum_resolver"), Some("Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\BackedEnumValueResolver"))?
        .tag("controller.argument_value_resolver", php_array![
            "priority" => 100,
            "name" => "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\BackedEnumValueResolver",
        ])?;
    services
        .set(Some("argument_resolver.uid"), Some("Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\UidValueResolver"))?
        .tag("controller.argument_value_resolver", php_array![
            "priority" => 100,
            "name" => "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\UidValueResolver",
        ])?;
    services
        .set(Some("argument_resolver.datetime"), Some("Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\DateTimeValueResolver"))?
        .args(php_array![service("clock").null_on_invalid()])?
        .tag("controller.argument_value_resolver", php_array![
            "priority" => 100,
            "name" => "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\DateTimeValueResolver",
        ])?;
    services
        .set(Some("argument_resolver.request_payload"), Some("Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\RequestPayloadValueResolver"))?
        .args(php_array![
            service("serializer"),
            service("validator").null_on_invalid(),
            service("translator").null_on_invalid(),
            param("validator.translation_domain"),
            service("controller.expression_language").null_on_invalid(),
        ])?
        .tag("controller.targeted_value_resolver", php_array![
            "name" => "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\RequestPayloadValueResolver",
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .lazy(true)?;
    services
        .set(Some("serializer.denormalizer.uploaded_file"), Some("Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\UploadedFileDenormalizer"))?
        .tag("serializer.normalizer", php_array!["built_in" => true, "priority" => 1000])?;
    services
        .set(Some("argument_resolver.request_attribute"), Some("Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\RequestAttributeValueResolver"))?
        .tag("controller.argument_value_resolver", php_array![
            "priority" => 100,
            "name" => "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\RequestAttributeValueResolver",
        ])?;
    services
        .set(Some("argument_resolver.request"), Some("Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\RequestValueResolver"))?
        // Run before EntityValueResolver (DoctrineBundle, priority 110) so type-hinted
        // Request arguments do not trigger entity-manager bootstrap. Keep this above
        // DoctrineBundle's EntityValueResolver priority if it ever changes.
        .tag("controller.argument_value_resolver", php_array![
            "priority" => 120,
            "name" => "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\RequestValueResolver",
        ])?;
    services
        .set(Some("argument_resolver.session"), Some("Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\SessionValueResolver"))?
        .tag("controller.argument_value_resolver", php_array![
            "priority" => 120,
            "name" => "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\SessionValueResolver",
        ])?;
    services
        .set(Some("argument_resolver.service"), Some("Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\ServiceValueResolver"))?
        .args(php_array![
            abstract_arg("service locator, set in RegisterControllerArgumentLocatorsPass"),
        ])?
        .tag("controller.argument_value_resolver", php_array![
            "priority" => -50,
            "name" => "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\ServiceValueResolver",
        ])?;
    services
        .set(Some("argument_resolver.default"), Some("Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\DefaultValueResolver"))?
        .tag("controller.argument_value_resolver", php_array![
            "priority" => -100,
            "name" => "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\DefaultValueResolver",
        ])?;
    services
        .set(Some("argument_resolver.variadic"), Some("Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\VariadicValueResolver"))?
        .tag("controller.argument_value_resolver", php_array![
            "priority" => -150,
            "name" => "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\VariadicValueResolver",
        ])?;
    services
        .set(Some("argument_resolver.query_parameter_value_resolver"), Some("Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\QueryParameterValueResolver"))?
        .tag("controller.targeted_value_resolver", php_array![
            "name" => "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\QueryParameterValueResolver",
        ])?;
    services
        .set(Some("argument_resolver.header_value_resolver"), Some("Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\RequestHeaderValueResolver"))?
        .tag("controller.targeted_value_resolver", php_array![
            "name" => "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\RequestHeaderValueResolver",
        ])?;
    services
        .set(
            Some("response_listener"),
            Some("Symfony\\Component\\HttpKernel\\EventListener\\ResponseListener"),
        )?
        .args(php_array![
            param("kernel.charset"),
            abstract_arg("The \"set_content_language_from_locale\" config value"),
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("locale_listener"),
            Some("Symfony\\Component\\HttpKernel\\EventListener\\LocaleListener"),
        )?
        .args(php_array![
            service("request_stack"),
            param("kernel.default_locale"),
            service("router").ignore_on_invalid(),
            abstract_arg("The \"set_locale_from_accept_language\" config value"),
            param("kernel.enabled_locales"),
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("validate_request_listener"),
            Some("Symfony\\Component\\HttpKernel\\EventListener\\ValidateRequestListener"),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("disallow_search_engine_index_response_listener"),
            Some("Symfony\\Component\\HttpKernel\\EventListener\\DisallowRobotsIndexingListener"),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("error_controller"),
            Some("Symfony\\Component\\HttpKernel\\Controller\\ErrorController"),
        )?
        .public()?
        .args(php_array![
            service("http_kernel"),
            param("kernel.error_controller"),
            service("error_renderer"),
        ])?;
    services
        .set(
            Some("exception_listener"),
            Some("Symfony\\Component\\HttpKernel\\EventListener\\ErrorListener"),
        )?
        .args(php_array![
            param("kernel.error_controller"),
            service("logger").null_on_invalid(),
            param("kernel.debug"),
            abstract_arg("an exceptions to log & status code mapping"),
            abstract_arg("list of loggers by log_channel"),
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "request"])?;
    services
        .set(
            Some("kernel.controller_attributes_listener"),
            Some("Symfony\\Component\\HttpKernel\\EventListener\\ControllerAttributesListener"),
        )?
        .args(php_array![
            abstract_arg("attributes with listeners by event"),
            service("controller.expression_language").null_on_invalid(),
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("controller.cache_attribute_listener"),
            Some("Symfony\\Component\\HttpKernel\\EventListener\\CacheAttributeListener"),
        )?
        .args(php_array![
            service("controller.expression_language").null_on_invalid(),
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("kernel.reset", php_array!["method" => "?reset"])?;
    services
        .set(
            Some("controller.is_signature_valid_attribute_listener"),
            Some(
                "Symfony\\Component\\HttpKernel\\EventListener\\IsSignatureValidAttributeListener",
            ),
        )?
        .args(php_array![service("uri_signer")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("controller.helper"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Controller\\ControllerHelper"),
        )?
        .tag("container.service_subscriber", PhpArray::new())?;
    services.alias(
        "Symfony\\Bundle\\FrameworkBundle\\Controller\\ControllerHelper",
        "controller.helper",
    )?;
    services
        .set(
            Some("controller.expression_language"),
            Some("Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage"),
        )?
        .lazy(true)?
        .args(php_array![
            service("cache.controller_expression_language").null_on_invalid(),
        ])?;
    services
        .set(Some("cache.controller_expression_language"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?;
    services
        .set(Some("serialize_controller_result_listener"), Some("Symfony\\Component\\HttpKernel\\EventListener\\SerializeControllerResultAttributeListener"))?
        .args(php_array![service("serializer").null_on_invalid()])?
        .tag("kernel.event_subscriber", PhpArray::new())?;

    Ok(())
}
