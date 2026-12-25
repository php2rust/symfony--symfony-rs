//! Port of `Configuration::addValidationSection()`
//! (symfony/framework-bundle).
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Configuration.php

use php_value::{Key, PhpArray, Value};
use symfony_config::Error;
use symfony_config::definition::builder::ExprType;

use super::php::{assoc, get, isset, offset, strings, writable};
use super::{Env, FULL_STACK, Root, toggle};

/// `$values[$key]['services'] = []`.
fn set_services(values: &mut PhpArray, key: Key) -> Result<(), Error> {
    let empty = Value::Array(PhpArray::new());
    match values.get_mut(&key) {
        Some(entry) => writable(entry)?.insert("services", empty),
        None => values.insert(key, Value::Array(assoc([("services", empty)]))),
    }
    Ok(())
}

/// `auto_mapping`: each namespace an array with its `services`.
fn normalize_auto_mapping(values: Value) -> Result<Value, Error> {
    let Value::Array(original) = &values else {
        return Ok(values);
    };
    let mut values = original.clone();
    for (k, v) in original.iter() {
        if isset(v, "service") || get(v, "services").is_some_and(|s| matches!(s, Value::Array(_))) {
            continue;
        }
        if isset(v, "namespace") || (v.is_null() && matches!(k, Key::Str(_))) {
            set_services(&mut values, k.clone())?;
            continue;
        }
        if !matches!(v, Value::Array(_)) {
            set_services(&mut values, offset(v)?)?;
            values.remove(k);
            continue;
        }
        let tmp = v.clone();
        values.remove(k);
        values.insert(k.clone(), Value::Array(assoc([("services", tmp)])));
    }
    Ok(Value::Array(values))
}

pub(super) fn add_validation_section(root: &Root, env: &Env) -> Result<(), Error> {
    let node = root.children().array_node("validation", None)?;
    node.info("Validation configuration");
    toggle(
        &node,
        env.enable_if_standalone(
            "symfony/validator",
            "Symfony\\Component\\Validator\\Validation",
        ),
    )?;
    let enable_attributes = node.children().boolean_node("enable_attributes")?;
    if env.class_exists(FULL_STACK) {
        enable_attributes.default_false()?;
    } else {
        enable_attributes.default_true()?;
    }
    enable_attributes
        .end()
        .array_node("static_method", None)?
        .accept_and_wrap(&[ExprType::String], None)?
        .default_value(strings(&["loadValidatorMetadata"]))?
        .prototype("scalar")?
        .end()
        .treat_false_like(Value::Array(PhpArray::new()))
        .end()
        .scalar_node("translation_domain")?
        .default_value(Value::from("validators"))?
        .end()
        .enum_node("email_validation_mode")?
        .values(vec![
            Value::from("html5"),
            Value::from("html5-allow-no-tld"),
            Value::from("strict"),
        ])?
        .default_value(Value::from("html5"))?
        .end()
        .array_node("mapping", None)?
        .add_defaults_if_not_set()
        .children()
        .array_node("paths", Some("path"))?
        .prototype("scalar")?
        .end()
        .end()
        .end()
        .end()
        .array_node("not_compromised_password", None)?
        .can_be_disabled(Some(
            "When disabled, compromised passwords will be accepted as valid.",
        ))?
        .children()
        .scalar_node("endpoint")?
        .default_null()?
        .info("API endpoint for the NotCompromisedPassword Validator.")
        .end()
        .end()
        .end()
        .boolean_node("disable_translation")?
        .default_false()?
        .end()
        .boolean_node("property_metadata_existence_check")?
        .info("When enabled, validateProperty() and validatePropertyValue() throw an exception if no metadata is found for the given property.")
        .default_false()?
        .end()
        .array_node("auto_mapping", None)?
        .info("A collection of namespaces for which auto-mapping will be enabled by default, or null to opt-in with the EnableAutoMapping constraint.")
        .example(Value::Array(assoc([
            ("App\\Entity\\", Value::Array(PhpArray::new())),
            (
                "App\\WithSpecificLoaders\\",
                strings(&["validator.property_info_loader"]),
            ),
        ])))?
        .use_attribute_as_key("namespace", true)
        .normalize_keys(false)
        .before_normalization()
        .if_array()
        .then(normalize_auto_mapping)
        .end()?
        .array_prototype()?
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
