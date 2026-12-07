//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\form.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/form.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service, tagged_locator,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(
        Some("form.resolved_type_factory"),
        Some("Symfony\\Component\\Form\\ResolvedFormTypeFactory"),
    )?;
    services.alias(
        "Symfony\\Component\\Form\\ResolvedFormTypeFactoryInterface",
        "form.resolved_type_factory",
    )?;
    services
        .set(
            Some("form.violation_mapper"),
            Some(
                "Symfony\\Component\\Form\\Extension\\Validator\\ViolationMapper\\ViolationMapper",
            ),
        )?
        .args(php_array![
            service("twig.form.renderer").ignore_on_invalid(),
            service("translator").ignore_on_invalid(),
        ])?;
    services.alias(
        "Symfony\\Component\\Form\\Extension\\Validator\\ViolationMapper\\ViolationMapperInterface",
        "form.violation_mapper",
    )?;
    services
        .set(
            Some("form.registry"),
            Some("Symfony\\Component\\Form\\FormRegistry"),
        )?
        .args(php_array![
            php_array![service("form.extension")],
            service("form.resolved_type_factory"),
        ])?;
    services.alias(
        "Symfony\\Component\\Form\\FormRegistryInterface",
        "form.registry",
    )?;
    services
        .set(
            Some("form.factory"),
            Some("Symfony\\Component\\Form\\FormFactory"),
        )?
        .args(php_array![service("form.registry")])?;
    services.alias(
        "Symfony\\Component\\Form\\FormFactoryInterface",
        "form.factory",
    )?;
    services
        .set(Some("form.extension"), Some("Symfony\\Component\\Form\\Extension\\DependencyInjection\\DependencyInjectionExtension"))?
        .args(php_array![
            abstract_arg("All services with tag \"form.type\" are stored in a service locator by FormPass"),
            abstract_arg("All services with tag \"form.type_extension\" are stored here by FormPass"),
            abstract_arg("All services with tag \"form.type_guesser\" are stored here by FormPass"),
        ])?;
    services
        .set(
            Some("form.type_guesser.validator"),
            Some("Symfony\\Component\\Form\\Extension\\Validator\\ValidatorTypeGuesser"),
        )?
        .args(php_array![service(
            "validator.mapping.class_metadata_factory"
        ),])?
        .tag("form.type_guesser", PhpArray::new())?;
    services
        .set(
            Some("form.type_guesser.enum_type"),
            Some("Symfony\\Component\\Form\\EnumFormTypeGuesser"),
        )?
        .tag("form.type_guesser", PhpArray::new())?;
    services.alias("form.property_accessor", "property_accessor")?;
    services.set(
        Some("form.choice_list_factory.default"),
        Some("Symfony\\Component\\Form\\ChoiceList\\Factory\\DefaultChoiceListFactory"),
    )?;
    services
        .set(
            Some("form.choice_list_factory.property_access"),
            Some("Symfony\\Component\\Form\\ChoiceList\\Factory\\PropertyAccessDecorator"),
        )?
        .args(php_array![
            service("form.choice_list_factory.default"),
            service("form.property_accessor"),
        ])?;
    services
        .set(
            Some("form.choice_list_factory.cached"),
            Some("Symfony\\Component\\Form\\ChoiceList\\Factory\\CachingFactoryDecorator"),
        )?
        .args(php_array![service(
            "form.choice_list_factory.property_access"
        ),])?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services.alias(
        "form.choice_list_factory",
        "form.choice_list_factory.cached",
    )?;
    services
        .set(
            Some("form.type.form"),
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType"),
        )?
        .args(php_array![service("form.property_accessor")])?
        .tag("form.type", PhpArray::new())?;
    services
        .set(
            Some("form.type.choice"),
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType"),
        )?
        .args(php_array![
            service("form.choice_list_factory"),
            service("translator").ignore_on_invalid(),
        ])?
        .tag("form.type", PhpArray::new())?;
    services
        .set(
            Some("form.type.file"),
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\FileType"),
        )?
        .args(php_array![service("translator").ignore_on_invalid()])?
        .tag("form.type", PhpArray::new())?;
    services
        .set(
            Some("form.type.color"),
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\ColorType"),
        )?
        .args(php_array![service("translator").ignore_on_invalid()])?
        .tag("form.type", PhpArray::new())?;
    services
        .set(
            Some("form.type_extension.form.transformation_failure_handling"),
            Some("Symfony\\Component\\Form\\Extension\\Core\\Type\\TransformationFailureExtension"),
        )?
        .args(php_array![service("translator").ignore_on_invalid()])?
        .tag(
            "form.type_extension",
            php_array![
                "extended-type" => "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            ],
        )?;
    services
        .set(Some("form.type_extension.form.html_sanitizer"), Some("Symfony\\Component\\Form\\Extension\\HtmlSanitizer\\Type\\TextTypeHtmlSanitizerExtension"))?
        .args(php_array![
            tagged_locator("html_sanitizer", Some("sanitizer"), PhpArray::new(), true),
        ])?
        .tag("form.type_extension", php_array![
            "extended-type" => "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
        ])?;
    services
        .set(Some("form.type_extension.form.http_foundation"), Some("Symfony\\Component\\Form\\Extension\\HttpFoundation\\Type\\FormTypeHttpFoundationExtension"))?
        .args(php_array![
            service("form.type_extension.form.request_handler"),
        ])?
        .tag("form.type_extension", PhpArray::new())?;
    services
        .set(Some("form.type_extension.form.flow.session_data_storage"), Some("Symfony\\Component\\Form\\Extension\\HttpFoundation\\Type\\FormFlowTypeSessionDataStorageExtension"))?
        .args(php_array![service("request_stack").ignore_on_invalid()])?
        .tag("form.type_extension", PhpArray::new())?;
    services
        .set(
            Some("form.type_extension.form.request_handler"),
            Some(
                "Symfony\\Component\\Form\\Extension\\HttpFoundation\\HttpFoundationRequestHandler",
            ),
        )?
        .args(php_array![service("form.server_params")])?;
    services
        .set(
            Some("form.server_params"),
            Some("Symfony\\Component\\Form\\Util\\ServerParams"),
        )?
        .args(php_array![service("request_stack")])?;
    services
        .set(
            Some("form.type_extension.form.validator"),
            Some(
                "Symfony\\Component\\Form\\Extension\\Validator\\Type\\FormTypeValidatorExtension",
            ),
        )?
        .args(php_array![
            service("validator"),
            service("form.violation_mapper"),
            service("twig.form.renderer").ignore_on_invalid(),
            service("translator").ignore_on_invalid(),
        ])?
        .tag(
            "form.type_extension",
            php_array![
                "extended-type" => "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            ],
        )?;
    services
        .set(Some("form.type_extension.repeated.validator"), Some("Symfony\\Component\\Form\\Extension\\Validator\\Type\\RepeatedTypeValidatorExtension"))?
        .tag("form.type_extension", PhpArray::new())?;
    services
        .set(Some("form.type_extension.submit.validator"), Some("Symfony\\Component\\Form\\Extension\\Validator\\Type\\SubmitTypeValidatorExtension"))?
        .tag("form.type_extension", php_array![
            "extended-type" => "Symfony\\Component\\Form\\Extension\\Core\\Type\\SubmitType",
        ])?;
    services
        .set(
            Some("form.type_extension.upload.validator"),
            Some("Symfony\\Component\\Form\\Extension\\Validator\\Type\\UploadValidatorExtension"),
        )?
        .args(php_array![
            service("translator"),
            param("validator.translation_domain"),
        ])?
        .tag("form.type_extension", PhpArray::new())?;

    Ok(())
}
