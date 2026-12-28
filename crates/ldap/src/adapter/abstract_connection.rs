//! Port of Symfony\Component\Ldap\Adapter\AbstractConnection.php: the
//! connection options every adapter resolves.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Adapter/AbstractConnection.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_options_resolver::exception::Error;
use symfony_options_resolver::{AllowedValue, DefaultValue, OptionsResolver};

/// `configureOptions($resolver)` of `AbstractConnection`.
///
/// # Errors
///
/// What the resolver throws (never, for these definitions).
pub fn configure_options(resolver: &OptionsResolver) -> Result<(), Error> {
    resolver.set_defaults([
        ("host", DefaultValue::from("localhost")),
        ("version", DefaultValue::from(3)),
        ("connection_string", DefaultValue::from(Value::Null)),
        ("encryption", DefaultValue::from("none")),
        ("options", DefaultValue::from(Value::Array(PhpArray::new()))),
    ])?;
    resolver.set_default(
        "port",
        DefaultValue::lazy(|options| {
            let ssl = is_ssl(&options.offset_get("encryption")?);
            Ok(Value::Int(if ssl { 636 } else { 389 }))
        }),
    )?;
    resolver.set_default(
        "connection_string",
        DefaultValue::lazy(|options| {
            let ssl = is_ssl(&options.offset_get("encryption")?);
            let host = options.offset_get("host")?;
            let port = options.offset_get("port")?;
            Ok(Value::from(format!(
                "ldap{}://{}:{}",
                if ssl { "s" } else { "" },
                text(&host),
                text(&port)
            )))
        }),
    )?;
    resolver.set_allowed_types("host", "string")?;
    resolver.set_allowed_types("port", "numeric")?;
    resolver.set_allowed_types("connection_string", "string")?;
    resolver.set_allowed_types("version", "numeric")?;
    resolver.set_allowed_values(
        "encryption",
        vec![
            AllowedValue::from("none"),
            AllowedValue::from("ssl"),
            AllowedValue::from("tls"),
        ],
    )?;
    resolver.set_allowed_types("options", "array")?;
    Ok(())
}

fn is_ssl(encryption: &Value) -> bool {
    matches!(encryption, Value::String(s) if s.as_bytes() == b"ssl")
}

/// `%s` of `sprintf()`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}
