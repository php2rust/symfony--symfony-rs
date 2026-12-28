//! Port of Symfony\Bundle\TwigBundle\DependencyInjection\Configuration.php:
//! the `twig` configuration tree.
//!
//! PHP's warnings (`Undefined array key` in the `paths` normalization)
//! are not reported; the values PHP goes on with (`null`) are used.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle DependencyInjection/Configuration.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_config::definition::builder::{ArrayNodeDefinition, ExprType, TreeBuilder};
use symfony_config::{Class, ConfigurationInterface, Error};

/// `Configuration::class`.
pub const CLASS: &str = "Symfony\\Bundle\\TwigBundle\\DependencyInjection\\Configuration";

/// `HtmlToTextConverterInterface::class`.
const HTML_TO_TEXT_CONVERTER_INTERFACE: &str =
    "Symfony\\Component\\Mime\\HtmlToTextConverter\\HtmlToTextConverterInterface";

/// The default form theme, always first in `form_themes`.
const FORM_DIV_LAYOUT: &str = "form_div_layout.html.twig";

/// The root node, `twig`.
type Root = ArrayNodeDefinition<TreeBuilder>;

/// `class Configuration implements ConfigurationInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Configuration;

impl Configuration {
    /// `new Configuration()`.
    pub const fn new() -> Self {
        Self
    }
}

impl ConfigurationInterface for Configuration {
    /// `getConfigTreeBuilder()`.
    fn get_config_tree_builder(&self) -> Result<TreeBuilder, Error> {
        let tree_builder = TreeBuilder::new("twig")?;
        let root = tree_builder.get_root_node();

        root.doc_url(
            "https://symfony.com/doc/{version:major}.{version:minor}/reference/configuration/twig.html",
            Some("symfony/twig-bundle"),
        )?;

        add_form_themes_section(&root)?;
        add_globals_section(&root)?;
        add_twig_options(&root)?;
        add_twig_format_options(&root)?;
        add_mailer_section(&root)?;

        Ok(tree_builder)
    }
}

fn add_form_themes_section(root: &Root) -> Result<(), Error> {
    root.children()
        .array_node("form_themes", Some("form_theme"))?
        .add_default_children_if_none_set(Value::Null)?
        .prototype("scalar")?
        .default_value(Value::from(FORM_DIV_LAYOUT))?
        .end()
        .example(Value::Array(PhpArray::list([Value::from(
            "@My/form.html.twig",
        )])))?
        .validate()
        .if_true_with(|v| !in_array_strict(v, FORM_DIV_LAYOUT))
        .then(|v| Ok(prepend_form_div_layout(&v)))
        .end()?
        .end()
        .end();
    Ok(())
}

/// `\in_array($needle, $v, true)` of the prototyped list.
fn in_array_strict(v: &Value, needle: &str) -> bool {
    v.as_array().is_some_and(|a| {
        a.values()
            .any(|x| matches!(x, Value::String(s) if s.as_bytes() == needle.as_bytes()))
    })
}

/// `array_merge(['form_div_layout.html.twig'], $v)`: integer keys are
/// renumbered after the default theme, string keys kept.
fn prepend_form_div_layout(v: &Value) -> Value {
    let mut merged = PhpArray::list([Value::from(FORM_DIV_LAYOUT)]);
    if let Some(array) = v.as_array() {
        for (key, value) in array.iter() {
            match key {
                Key::Int(_) => {
                    // A list starting at 1 always has a next index.
                    let _ = merged.push(value.clone());
                }
                Key::Str(_) => merged.insert(key.clone(), value.clone()),
            }
        }
    }
    Value::Array(merged)
}

fn add_globals_section(root: &Root) -> Result<(), Error> {
    let mut example = PhpArray::new();
    example.insert("foo", Value::from("@bar"));
    #[expect(clippy::approx_constant, reason = "upstream's example value")]
    let pi = 3.14;
    example.insert("pi", Value::Float(pi));

    root.children()
        .array_node("globals", Some("global"))?
        .normalize_keys(false)
        .use_attribute_as_key("key", true)
        .example(Value::Array(example))?
        .array_prototype()?
        .normalize_keys(false)
        .before_normalization()
        .if_true_with(|v| matches!(v, Value::String(s) if s.as_bytes().starts_with(b"@")))
        .then(|v| {
            let Value::String(s) = &v else {
                return Ok(v);
            };
            let bytes = s.as_bytes();
            if bytes.starts_with(b"@@") {
                return Ok(Value::String(PhpString::from(&bytes[1..])));
            }
            let mut service = PhpArray::new();
            service.insert("id", Value::String(PhpString::from(&bytes[1..])));
            service.insert("type", Value::from("service"));
            Ok(Value::Array(service))
        })
        .end()?
        .before_normalization()
        .if_true_with(|v| v.as_array().is_none_or(|a| !is_service_or_value(a)))
        .then(|v| {
            let mut wrapped = PhpArray::new();
            wrapped.insert("value", v);
            Ok(Value::Array(wrapped))
        })
        .end()?
        .children()
        .scalar_node("id")?
        .resolves_at_compile_time(true)
        .end()
        .scalar_node("type")?
        .resolves_at_compile_time(true)
        .validate()
        .if_not_in_array(vec![Value::from("service")])
        .then_invalid("The %s type is not supported")
        .end()?
        .end()
        .variable_node("value")?
        .end()
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

/// `sort(array_keys($v))` is `['id', 'type']` or `['value']`.
fn is_service_or_value(array: &PhpArray) -> bool {
    let has = |name: &str| array.contains_key(&Key::from(name));
    match array.len() {
        1 => has("value"),
        2 => has("id") && has("type"),
        _ => false,
    }
}

fn add_twig_options(root: &Root) -> Result<(), Error> {
    root.children()
        .scalar_node("autoescape_service")?
        .resolves_at_compile_time(true)
        .default_null()?
        .end()
        .scalar_node("autoescape_service_method")?
        .default_null()?
        .end()
        .scalar_node("cache")?
        .resolves_at_compile_time(true)
        .default_true()?
        .end()
        .scalar_node("charset")?
        .default_value(Value::from("%kernel.charset%"))?
        .end()
        .boolean_node("debug")?
        .resolves_at_compile_time(true)
        .default_value(Value::from("%kernel.debug%"))?
        .end()
        .boolean_node("strict_variables")?
        .default_value(Value::from("%kernel.debug%"))?
        .end()
        .scalar_node("auto_reload")?
        .resolves_at_compile_time(true)
        .end()
        .integer_node("optimizations")?
        .min(-1)?
        .end()
        .scalar_node("default_path")?
        .resolves_at_compile_time(true)
        .info("The default path used to load templates.")
        .default_value(Value::from("%kernel.project_dir%/templates"))?
        .end()
        .array_node("file_name_pattern", None)?
        .example(Value::from("*.twig"))?
        .info("Pattern of file name used for cache warmer and linter.")
        .accept_and_wrap(&[ExprType::String], None)?
        .prototype("scalar")?
        .end()
        .end()
        .array_node("paths", Some("path"))?
        .resolves_at_compile_time(true)
        .normalize_keys(false)
        .use_attribute_as_key("paths", true)
        .before_normalization()
        .if_array()
        .then(normalize_paths)
        .end()?
        .prototype("variable")?
        .end()
        .end()
        .end();
    Ok(())
}

/// The `paths` normalization: `[path => namespace]`, a path within the
/// default namespace as `[path => null]`, an XML element's `value` and
/// `namespace` attributes read.
fn normalize_paths(paths: Value) -> Result<Value, Error> {
    let Value::Array(paths) = paths else {
        return Ok(paths);
    };
    let mut normalized = PhpArray::new();
    for (key, namespace) in paths.iter() {
        let mut path = key.to_value();
        let mut namespace = namespace.clone();
        if let Value::Array(xml) = &namespace {
            // xml
            path = xml.get(&Key::from("value")).cloned().unwrap_or_default();
            namespace = xml
                .get(&Key::from("namespace"))
                .cloned()
                .unwrap_or_default();
        }

        // path within the default namespace
        if ctype_digit(&cast_string(&path)) {
            path = namespace;
            namespace = Value::Null;
        }

        let key = Key::from_value(&path).ok_or_else(|| {
            Error::new(
                Class::TypeError,
                format!(
                    "Cannot access offset of type {} on array",
                    symfony_config::php::error_type_name(&path)
                ),
            )
        })?;
        normalized.insert(key, namespace);
    }
    Ok(Value::Array(normalized))
}

/// `(string) $value`; an array is `"Array"` (PHP warns).
fn cast_string(value: &Value) -> Vec<u8> {
    match value {
        Value::Array(_) => b"Array".to_vec(),
        other => other
            .to_php_string_or_stringable()
            .map_or_else(Vec::new, |s| s.as_bytes().to_vec()),
    }
}

/// `ctype_digit($text)` of a string: not empty, ASCII digits only.
fn ctype_digit(text: &[u8]) -> bool {
    !text.is_empty() && text.iter().all(u8::is_ascii_digit)
}

fn add_twig_format_options(root: &Root) -> Result<(), Error> {
    root.children()
        .array_node("date", None)?
        .info("The default format options used by the date filter.")
        .add_defaults_if_not_set()
        .children()
        .scalar_node("format")?
        .default_value(Value::from("F j, Y H:i"))?
        .end()
        .scalar_node("interval_format")?
        .default_value(Value::from("%d days"))?
        .end()
        .scalar_node("timezone")?
        .info("The timezone used when formatting dates, when set to null, the timezone returned by date_default_timezone_get() is used.")
        .default_null()?
        .end()
        .end()
        .end()
        .array_node("number_format", None)?
        .info("The default format options for the number_format filter.")
        .add_defaults_if_not_set()
        .children()
        .integer_node("decimals")?
        .default_value(Value::Int(0))?
        .end()
        .scalar_node("decimal_point")?
        .default_value(Value::from("."))?
        .end()
        .scalar_node("thousands_separator")?
        .default_value(Value::from(","))?
        .end()
        .end()
        .end()
        .end();
    Ok(())
}

fn add_mailer_section(root: &Root) -> Result<(), Error> {
    root.children()
        .array_node("mailer", None)?
        .children()
        .scalar_node("html_to_text_converter")?
        .resolves_at_compile_time(true)
        .info(format!(
            "A service implementing the \"{HTML_TO_TEXT_CONVERTER_INTERFACE}\"."
        ))
        .default_null()?
        .end()
        .end()
        .end()
        .end();
    Ok(())
}
