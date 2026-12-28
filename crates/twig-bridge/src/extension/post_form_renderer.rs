//! Port of Symfony\Bridge\Twig\Extension\PostFormRenderer.php: renders a
//! form that posts hidden fields to an action with a submit button.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/PostFormRenderer.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use symfony_security_http::util::UrlForm;
use twig::Environment;
use twig::error::Error;
use twig::runtime::escaper::EscaperRuntime;
use twig::runtime::to_php_string;

use crate::php;

/// `final class PostFormRenderer`.
#[derive(Debug, Clone, Copy)]
pub struct PostFormRenderer;

impl PostFormRenderer {
    /// `PostFormRenderer::render($env, $form, $label, $attr, $formAttr,
    /// $csrfFieldAttr)`: an empty string when the form has no action.
    ///
    /// # Errors
    ///
    /// What the escaper throws, and PHP's `\Error` for an attribute that is
    /// no string.
    pub fn render(
        env: &Environment,
        form: &UrlForm,
        label: &Value,
        attr: &PhpArray,
        form_attr: &PhpArray,
        csrf_field_attr: &PhpArray,
    ) -> Result<PhpString, Error> {
        if form.action.is_empty() {
            return Ok(PhpString::from(""));
        }

        let escaper = env.escaper();
        let mut html = b"<form".to_vec();
        let mut attributes = php_array! {
            "method" => "post",
            "action" => Value::String(form.action.clone()),
        };
        attributes.union(form_attr);
        html.extend(Self::render_attributes(&escaper, &attributes)?);
        html.push(b'>');

        for (name, value) in form.fields.iter() {
            let name = name.bytes();
            let mut attributes = php_array! {
                "type" => "hidden",
                "name" => Value::string(name.to_vec()),
                "value" => value.clone(),
            };
            if form
                .csrf_field
                .as_ref()
                .is_some_and(|field| field.as_bytes() == &*name)
            {
                attributes.union(csrf_field_attr);
            }
            html.extend_from_slice(b"<input");
            html.extend(Self::render_attributes(&escaper, &attributes)?);
            html.push(b'>');
        }

        let mut attributes = php_array! { "type" => "submit" };
        attributes.union(attr);
        html.extend_from_slice(b"<button");
        html.extend(Self::render_attributes(&escaper, &attributes)?);
        html.push(b'>');
        html.extend_from_slice(
            to_php_string(&escaper.escape(label, b"html", None, true)?)?.as_bytes(),
        );
        html.extend_from_slice(b"</button></form>");

        Ok(PhpString::new(html))
    }

    /// `renderAttributes($escaper, $attributes)`: `false` leaves an
    /// attribute out, `true` gives it its name as its value.
    fn render_attributes(
        escaper: &EscaperRuntime,
        attributes: &PhpArray,
    ) -> Result<Vec<u8>, Error> {
        let escape = |value: &Value| -> Result<PhpString, Error> {
            to_php_string(&escaper.escape(value, b"html", None, false)?)
        };
        let mut html = Vec::new();

        for (name, value) in attributes.iter() {
            if matches!(value, Value::Bool(false)) {
                continue;
            }
            let name = Value::string(name.bytes().into_owned());
            html.push(b' ');
            html.extend_from_slice(escape(&name)?.as_bytes());
            html.extend_from_slice(b"=\"");
            let value = if matches!(value, Value::Bool(true)) {
                &name
            } else {
                value
            };
            html.extend_from_slice(escape(value)?.as_bytes());
            html.push(b'"');
        }

        Ok(html)
    }
}

/// The parameter `string|\Stringable $label`: a `Markup` stays an object,
/// so that it is not escaped.
///
/// # Errors
///
/// PHP's `TypeError` for another type.
pub(crate) fn label(
    value: Option<&Value>,
    default: &str,
    method: &str,
    position: usize,
) -> Result<Value, Error> {
    match value {
        None => Ok(Value::from(default)),
        Some(value @ Value::Object(object)) if object.is_stringable() => Ok(value.clone()),
        Some(value) => php::string(value, method, position, "label")
            .map(Value::String)
            .map_err(|_| php::type_error(method, position, "label", "Stringable|string", value)),
    }
}

/// An `array` parameter that is `[]` by default.
///
/// # Errors
///
/// PHP's `TypeError` for another type.
pub(crate) fn attributes(
    value: Option<&Value>,
    method: &str,
    position: usize,
    name: &str,
) -> Result<PhpArray, Error> {
    value.map_or_else(
        || Ok(PhpArray::new()),
        |value| php::array(value, method, position, name),
    )
}
