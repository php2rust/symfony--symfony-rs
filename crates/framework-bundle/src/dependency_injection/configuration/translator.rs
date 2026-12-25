//! Port of `Configuration::addTranslatorSection()`
//! (symfony/framework-bundle).
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Configuration.php

use php_value::{PhpArray, Value};
use symfony_config::Error;
use symfony_config::definition::builder::ExprType;

use super::php::{assoc, isset};
use super::{Env, Root, toggle};

#[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
#[expect(clippy::approx_constant, reason = "upstream's example is 3.14, not pi")]
pub(super) fn add_translator_section(root: &Root, env: &Env) -> Result<(), Error> {
    let node = root.children().array_node("translator", None)?;
    node.info("Translator configuration");
    toggle(
        &node,
        env.enable_if_standalone(
            "symfony/translation",
            "Symfony\\Component\\Translation\\Translator",
        ),
    )?;
    let empty = || Value::Array(PhpArray::new());
    node.children()
        .array_node("fallbacks", Some("fallback"))?
        .info("Defaults to the value of \"default_locale\".")
        .accept_and_wrap(&[ExprType::String], None)?
        .prototype("scalar")?
        .end()
        .default_value(empty())?
        .end()
        .boolean_node("logging")?
        .default_false()?
        .end()
        .scalar_node("formatter")?
        .default_value(Value::from("translator.formatter.default"))?
        .end()
        .scalar_node("cache_dir")?
        .default_value(Value::from("%kernel.cache_dir%/translations"))?
        .end()
        .scalar_node("default_path")?
        .info("The default path used to load translations.")
        .default_value(Value::from("%kernel.project_dir%/translations"))?
        .end()
        .array_node("paths", Some("path"))?
        .prototype("scalar")?
        .end()
        .end()
        .array_node("pseudo_localization", None)?
        .can_be_enabled(None)?
        .children()
        .boolean_node("accents")?
        .default_true()?
        .end()
        .float_node("expansion_factor")?
        .min(1.0)?
        .default_value(Value::Float(1.0))?
        .end()
        .boolean_node("brackets")?
        .default_true()?
        .end()
        .boolean_node("parse_html")?
        .default_false()?
        .end()
        .array_node("localizable_html_attributes", Some("localizable_html_attribute"))?
        .prototype("scalar")?
        .end()
        .end()
        .end()
        .end()
        .array_node("providers", Some("provider"))?
        .info("Translation providers you can read/write your translations from.")
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .array_prototype()?
        .children()
        .scalar_node("dsn")?
        .end()
        .array_node("domains", Some("domain"))?
        .prototype("scalar")?
        .end()
        .default_value(empty())?
        .end()
        .array_node("locales", Some("locale"))?
        .prototype("scalar")?
        .end()
        .default_value(empty())?
        .info("If not set, all locales listed under framework.enabled_locales are used.")
        .end()
        .end()
        .end()
        .default_value(empty())?
        .end()
        .array_node("globals", Some("global"))?
        .info("Global parameters.")
        .example(Value::Array(assoc([("app_version", Value::Float(3.14))])))?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .array_prototype()?
        .accept_and_wrap(&[ExprType::String, ExprType::Int], Some(b"value"))?
        .before_normalization()
        .if_true_with(|v| matches!(v, Value::Float(_)))
        .then(|v| Ok(Value::Array(assoc([("value", v)]))))
        .end()?
        .children()
        .variable_node("value")?
        .end()
        .string_node("message")?
        .end()
        .array_node("parameters", Some("parameter"))?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .scalar_prototype()?
        .end()
        .end()
        .string_node("domain")?
        .end()
        .end()
        .validate()
        .if_true_with(|v| isset(v, "value") == isset(v, "message"))
        .then_invalid("The \"globals\" parameter should be either a string or an array with a \"value\" or a \"message\" key")
        .end()?
        .end()
        .end()
        .end()
        .end();
    Ok(())
}
