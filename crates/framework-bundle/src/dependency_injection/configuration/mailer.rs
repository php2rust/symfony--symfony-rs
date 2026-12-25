//! Port of `Configuration::addMailerSection()` (symfony/framework-bundle).
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Configuration.php

use php_value::{Key, PhpArray, Value};
use symfony_config::Error;
use symfony_config::definition::builder::ExprType;

use super::php::{assoc, get, invalid_argument, isset, strings, text};
use super::{Env, Root, toggle};

/// `array_values(array_filter($v))`.
#[expect(clippy::unnecessary_wraps, reason = "a normalization closure")]
fn truthy_values(v: Value) -> Result<Value, Error> {
    let Value::Array(items) = v else {
        return Ok(v);
    };
    Ok(Value::Array(PhpArray::list(
        items.values().filter(|i| i.is_truthy()).cloned(),
    )))
}

#[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
pub(super) fn add_mailer_section(root: &Root, env: &Env) -> Result<(), Error> {
    let node = root.children().array_node("mailer", None)?;
    node.info("Mailer configuration");
    toggle(
        &node,
        env.enable_if_standalone("symfony/mailer", "Symfony\\Component\\Mailer\\Mailer"),
    )?;
    let (to_int, valid) = (env.clone(), env.clone());
    node.validate()
        .if_true_with(|v| isset(v, "dsn") && get(v, "transports").is_some_and(Value::is_truthy))
        .then_invalid("\"dsn\" and \"transports\" cannot be used together.")
        .end()?
        .children()
        .scalar_node("message_bus")?
        .default_null()?
        .info("The message bus to use. Defaults to the default bus if the Messenger component is installed.")
        .end()
        .scalar_node("dsn")?
        .default_null()?
        .end()
        .array_node("transports", Some("transport"))?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .prototype("scalar")?
        .end()
        .end()
        .array_node("envelope", None)?
        .info("Mailer Envelope configuration")
        .children()
        .scalar_node("sender")?
        .end()
        .array_node("recipients", Some("recipient"))?
        .perform_no_deep_merging()
        .accept_and_wrap(&[ExprType::String], None)?
        .before_normalization()
        .if_array()
        .then(truthy_values)
        .end()?
        .prototype("scalar")?
        .end()
        .end()
        .array_node("allowed_recipients", Some("allowed_recipient"))?
        .info("A list of regular expressions that allow recipients when \"recipients\" option is defined.")
        .example(strings(&[".*@example\\.com"]))?
        .perform_no_deep_merging()
        .accept_and_wrap(&[ExprType::String], None)?
        .before_normalization()
        .if_array()
        .then(truthy_values)
        .end()?
        .prototype("scalar")?
        .end()
        .end()
        .end()
        .end()
        .array_node("headers", Some("header"))?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .array_prototype()?
        .normalize_keys(false)
        .treat_null_like(Value::Null)
        .treat_true_like(Value::Bool(true))
        .accept_and_wrap(&[ExprType::String], Some(b"value"))?
        .before_normalization()
        .if_array()
        .then(|v| {
            let only_value = v
                .as_array()
                .is_some_and(|a| a.keys().eq([&Key::from("value")]));
            Ok(if only_value {
                v
            } else {
                Value::Array(assoc([("value", v)]))
            })
        })
        .end()?
        .children()
        .variable_node("value")?
        .end()
        .end()
        .end()
        .end()
        .array_node("dkim_signer", None)?
        .add_defaults_if_not_set()
        .can_be_enabled(None)?
        .info("DKIM signer configuration")
        .children()
        .scalar_node("key")?
        .info("Key content, or path to key (in PEM format with the `file://` prefix)")
        .default_value(Value::from(""))?
        .cannot_be_empty()?
        .end()
        .scalar_node("domain")?
        .default_value(Value::from(""))?
        .end()
        .scalar_node("select")?
        .default_value(Value::from(""))?
        .end()
        .scalar_node("passphrase")?
        .info("The private key passphrase")
        .default_value(Value::from(""))?
        .end()
        .array_node("options", Some("option"))?
        .perform_no_deep_merging()
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .variable_prototype()?
        .end()
        .end()
        .end()
        .end()
        .array_node("smime_signer", None)?
        .add_defaults_if_not_set()
        .can_be_enabled(None)?
        .info("S/MIME signer configuration")
        .children()
        .scalar_node("key")?
        .info("Path to key (in PEM format)")
        .default_value(Value::from(""))?
        .cannot_be_empty()?
        .end()
        .scalar_node("certificate")?
        .info("Path to certificate (in PEM format without the `file://` prefix)")
        .default_value(Value::from(""))?
        .cannot_be_empty()?
        .end()
        .scalar_node("passphrase")?
        .info("The private key passphrase")
        .default_null()?
        .end()
        .scalar_node("extra_certificates")?
        .default_null()?
        .end()
        .integer_node("sign_options")?
        .default_null()?
        .end()
        .end()
        .end()
        .array_node("smime_encrypter", None)?
        .add_defaults_if_not_set()
        .can_be_enabled(None)?
        .info("S/MIME encrypter configuration")
        .children()
        .scalar_node("repository")?
        .info("S/MIME certificate repository service. This service shall implement the `Symfony\\Component\\Mailer\\EventListener\\SmimeCertificateRepositoryInterface`.")
        .default_value(Value::from(""))?
        .cannot_be_empty()?
        .end()
        .integer_node("cipher")?
        .info("A set of algorithms used to encrypt the message")
        .default_null()?
        .before_normalization()
        .if_string()
        .then(move |v| {
            let ciphers = to_int.openssl_ciphers();
            let name = text(&v);
            match ciphers.get(&Key::from_bytes(&name)) {
                Some(value) if !value.is_null() => Ok(value.clone()),
                _ => Err(invalid_argument(
                    [b"\"".as_slice(), &name, b"\" is not a valid OPENSSL cipher."].concat(),
                )),
            }
        })
        .end()?
        .validate()
        .if_true_with(move |v| {
            let ciphers = valid.openssl_ciphers();
            !v.is_null() && !ciphers.is_empty() && !ciphers.values().any(|c| c.identical(v))
        })
        .then_invalid("You must provide a valid cipher.")
        .end()?
        .end()
        .end()
        .end()
        .end()
        .end();
    Ok(())
}
