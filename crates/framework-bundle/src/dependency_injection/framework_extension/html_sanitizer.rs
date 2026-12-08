//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php:
//! `registerHtmlSanitizerConfiguration()`.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use php_value::object::EnumCase;
use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::{Error, ErrorKind, Reference, Result};

use super::Ctx;
use super::http::key_string;
use super::php::{array, get, string, truthy};

const HTML_SANITIZER_CONFIG: &str = "Symfony\\Component\\HtmlSanitizer\\HtmlSanitizerConfig";
const HTML_SANITIZER: &str = "Symfony\\Component\\HtmlSanitizer\\HtmlSanitizer";
const HTML_SANITIZER_INTERFACE: &str = "Symfony\\Component\\HtmlSanitizer\\HtmlSanitizerInterface";
const HTML_SANITIZER_ACTION: &str = "Symfony\\Component\\HtmlSanitizer\\HtmlSanitizerAction";

/// `HtmlSanitizerAction`'s cases and their backing values
/// (symfony/html-sanitizer `HtmlSanitizerAction.php`).
const ACTIONS: &[(&str, &str)] = &[("Drop", "drop"), ("Block", "block"), ("Allow", "allow")];

/// `HtmlSanitizerAction::from($value)`.
fn action_from(value: &Value) -> Result<Value> {
    let text = string(value);
    let Some((name, backing)) = ACTIONS.iter().find(|(_, v)| *v == text) else {
        return Err(Error::new(
            ErrorKind::Other("ValueError".to_owned()),
            format!("\"{text}\" is not a valid backing value for enum {HTML_SANITIZER_ACTION}"),
        ));
    };
    Ok(Value::Object(
        EnumCase::new(HTML_SANITIZER_ACTION, *name, Some(Value::from(*backing))).object(),
    ))
}

/// `registerHtmlSanitizerConfiguration($config, $container, $loader)`.
#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, kept in its order"
)]
pub(super) fn register_html_sanitizer_configuration(config: &PhpArray, ctx: &Ctx) -> Result<()> {
    ctx.load("html_sanitizer.php")?;

    let mut c = ctx.c();
    for (sanitizer_name, sanitizer_config) in array(config, "sanitizers").iter() {
        let sanitizer_name = key_string(sanitizer_name);
        let sanitizer_config = sanitizer_config.as_array().cloned().unwrap_or_default();
        let config_id = format!("html_sanitizer.config.{sanitizer_name}");
        let def = c.register(&config_id, Some(HTML_SANITIZER_CONFIG))?;
        let call = |method: &str, arguments: PhpArray| -> Result<()> {
            def.add_method_call(method, arguments, true)?;
            Ok(())
        };

        // Base
        if truthy(&sanitizer_config, "default_action") {
            call(
                "defaultAction",
                php_array![action_from(get(&sanitizer_config, "default_action"))?],
            )?;
        }

        if truthy(&sanitizer_config, "allow_safe_elements") {
            call("allowSafeElements", PhpArray::new())?;
        }

        if truthy(&sanitizer_config, "allow_static_elements") {
            call("allowStaticElements", PhpArray::new())?;
        }

        // Configures elements
        for (element, attributes) in array(&sanitizer_config, "allow_elements").iter() {
            call(
                "allowElement",
                php_array![key_value(element), attributes.clone()],
            )?;
        }

        for element in array(&sanitizer_config, "block_elements").values() {
            call("blockElement", php_array![element.clone()])?;
        }

        for element in array(&sanitizer_config, "drop_elements").values() {
            call("dropElement", php_array![element.clone()])?;
        }

        // Configures attributes
        for (attribute, elements) in array(&sanitizer_config, "allow_attributes").iter() {
            call(
                "allowAttribute",
                php_array![key_value(attribute), elements.clone()],
            )?;
        }

        for (attribute, elements) in array(&sanitizer_config, "drop_attributes").iter() {
            call(
                "dropAttribute",
                php_array![key_value(attribute), elements.clone()],
            )?;
        }

        // Force attributes
        for (element, attributes) in array(&sanitizer_config, "force_attributes").iter() {
            let attributes = attributes.as_array().cloned().unwrap_or_default();
            for (attr_name, attr_value) in attributes.iter() {
                call(
                    "forceAttribute",
                    php_array![key_value(element), key_value(attr_name), attr_value.clone()],
                )?;
            }
        }

        // Settings
        call(
            "forceHttpsUrls",
            php_array![get(&sanitizer_config, "force_https_urls").clone()],
        )?;
        if truthy(&sanitizer_config, "allowed_link_schemes") {
            call(
                "allowLinkSchemes",
                php_array![get(&sanitizer_config, "allowed_link_schemes").clone()],
            )?;
        }
        call(
            "allowLinkHosts",
            php_array![get(&sanitizer_config, "allowed_link_hosts").clone()],
        )?;
        call(
            "allowRelativeLinks",
            php_array![get(&sanitizer_config, "allow_relative_links").clone()],
        )?;
        if truthy(&sanitizer_config, "allowed_media_schemes") {
            call(
                "allowMediaSchemes",
                php_array![get(&sanitizer_config, "allowed_media_schemes").clone()],
            )?;
        }
        call(
            "allowMediaHosts",
            php_array![get(&sanitizer_config, "allowed_media_hosts").clone()],
        )?;
        call(
            "allowRelativeMedias",
            php_array![get(&sanitizer_config, "allow_relative_medias").clone()],
        )?;

        // Custom attribute sanitizers
        for service_name in array(&sanitizer_config, "with_attribute_sanitizers").values() {
            call(
                "withAttributeSanitizer",
                php_array![Reference::new(string(service_name))],
            )?;
        }

        for service_name in array(&sanitizer_config, "without_attribute_sanitizers").values() {
            call(
                "withoutAttributeSanitizer",
                php_array![Reference::new(string(service_name))],
            )?;
        }

        if truthy(&sanitizer_config, "max_input_length") {
            call(
                "withMaxInputLength",
                php_array![get(&sanitizer_config, "max_input_length").clone()],
            )?;
        }

        // Create the sanitizer and link its config
        let sanitizer_id = format!("html_sanitizer.sanitizer.{sanitizer_name}");
        c.register(&sanitizer_id, Some(HTML_SANITIZER))?
            .add_tag(
                "html_sanitizer",
                php_array!["sanitizer" => sanitizer_name.as_str()],
            )
            .add_argument(Reference::new(config_id.as_str()));

        if sanitizer_name != "default" {
            c.register_alias_for_argument(
                &sanitizer_id,
                HTML_SANITIZER_INTERFACE,
                Some(&sanitizer_name),
                None,
            )?;
        }
    }
    Ok(())
}

/// A key as the value `foreach` gives it (`int` or `string`).
fn key_value(key: &php_value::Key) -> Value {
    match key {
        php_value::Key::Int(i) => Value::from(*i),
        php_value::Key::Str(s) => Value::String(s.clone()),
    }
}
