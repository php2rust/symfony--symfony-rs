//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php:
//! `registerFormConfiguration()`.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::Result;

use super::autoconfiguration::configurator;
use super::php::{at, php_logic};
use super::{Ctx, FrameworkExtension, TRANSLATOR};

const VALIDATOR_EXTENSION: &str =
    "Symfony\\Component\\Form\\Extension\\Validator\\ValidatorExtension";
const VIOLATION_MAPPER_INTERFACE: &str =
    "Symfony\\Component\\Form\\Extension\\Validator\\ViolationMapper\\ViolationMapperInterface";

impl FrameworkExtension {
    /// `registerFormConfiguration($config, $container, $loader)`; `config`
    /// is the whole processed configuration, a copy as PHP passes it.
    pub(super) fn register_form_configuration(&self, config: &Value, ctx: &Ctx) -> Result<()> {
        ctx.load("form.php")?;
        let mut config = config.clone();

        if ctx.debug()? {
            let mut c = ctx.c();
            c.remove_definition("form.type_guesser.type_info.cache_warmer");
            c.remove_definition("form.type_guesser.type_info.cache");
            c.remove_definition("cache.form");
        }

        if !ctx
            .classes
            .property_exists(VALIDATOR_EXTENSION, "violationMapper")
        {
            let mut c = ctx.c();
            c.remove_definition("form.violation_mapper");
            c.remove_alias(VIOLATION_MAPPER_INTERFACE);
            c.get_definition("form.type_extension.form.validator")?
                .replace_argument(1, false)?;
        }
        if at(at(at(&config, "form"), "csrf_protection"), "enabled").is_null() {
            let enabled = at(at(&config, "csrf_protection"), "enabled").is_truthy();
            if let Some(csrf_protection) = form_csrf_protection(&mut config) {
                self.write_config_enabled("form.csrf_protection", enabled, csrf_protection)?;
            }
        }
        let form_csrf = at(at(&config, "form"), "csrf_protection").clone();

        if self.read_config_enabled("form.csrf_protection", ctx, &form_csrf)? {
            if !ctx.c().has_definition("security.csrf.token_generator") {
                return Err(php_logic(
                    "To use form CSRF protection, \"framework.csrf_protection\" must be enabled.",
                ));
            }

            ctx.load("form_csrf.php")?;

            let mut c = ctx.c();
            c.set_parameter("form.type_extension.csrf.enabled", true)?;
            c.set_parameter(
                "form.type_extension.csrf.field_name",
                at(&form_csrf, "field_name").clone(),
            )?;
            c.set_parameter(
                "form.type_extension.csrf.field_attr",
                at(&form_csrf, "field_attr").clone(),
            )?;
            c.set_parameter(
                ".form.type_extension.csrf.token_id",
                at(&form_csrf, "token_id").clone(),
            )?;
        } else {
            ctx.c()
                .set_parameter("form.type_extension.csrf.enabled", false)?;
        }

        ctx.c().register_attribute_for_autoconfiguration(
            "Symfony\\Component\\Form\\Attribute\\AsFormType",
            configurator(|definition, _, _| {
                definition.add_resource_tag("form.data_class", PhpArray::new());
                Ok(())
            }),
        );

        if !ctx.classes.will_be_available(
            "symfony/translation",
            TRANSLATOR,
            &["symfony/framework-bundle", "symfony/form"],
        ) {
            ctx.c()
                .remove_definition("form.type_extension.upload.validator");
        }
        Ok(())
    }
}

/// `&$config['form']['csrf_protection']`.
fn form_csrf_protection(config: &mut Value) -> Option<&mut Value> {
    let Value::Array(config) = config else {
        return None;
    };
    let Some(Value::Array(form)) =
        config.get_mut(&php2rs_compatibility_tools::value::Key::from("form"))
    else {
        return None;
    };
    form.get_mut(&php2rs_compatibility_tools::value::Key::from(
        "csrf_protection",
    ))
}
