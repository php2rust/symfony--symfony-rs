//! A [`MessageCatalogue`] as the PHP object that `getCatalogue()` and a
//! loader give to PHP-style code, which calls its methods by name. Every
//! object of one catalogue changes the same catalogue.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use crate::message_catalogue::MessageCatalogue;

/// `Symfony\Component\Translation\MessageCatalogue`.
pub const MESSAGE_CATALOGUE: &str = "Symfony\\Component\\Translation\\MessageCatalogue";

/// The class and interfaces of a [`MessageCatalogueObject`].
const TYPES: [&str; 4] = [
    MESSAGE_CATALOGUE,
    "Symfony\\Component\\Translation\\MessageCatalogueInterface",
    "Symfony\\Component\\Translation\\MetadataAwareInterface",
    "Symfony\\Component\\Translation\\CatalogueMetadataAwareInterface",
];

/// The domain of a call that gives none.
const DEFAULT_DOMAIN: &[u8] = b"messages";

/// A catalogue as a PHP object.
#[derive(Debug, Clone)]
pub struct MessageCatalogueObject(pub MessageCatalogue);

impl MessageCatalogueObject {
    /// `catalogue` as a PHP value.
    pub fn value(catalogue: MessageCatalogue) -> Value {
        Value::new_object(Self(catalogue))
    }

    /// The catalogue a value holds.
    pub fn of(value: &Value) -> Option<MessageCatalogue> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(object.0.clone())
    }
}

/// The text of argument `i`; `default` when the call does not give it.
fn text(arguments: &[Value], i: usize, default: &[u8]) -> Vec<u8> {
    arguments.get(i).map_or_else(
        || default.to_vec(),
        |value| {
            value
                .to_php_string()
                .unwrap_or_default()
                .as_bytes()
                .to_vec()
        },
    )
}

/// The catalogue of a `MessageCatalogueInterface $catalogue` argument.
fn catalogue_argument(method: &str, arguments: &[Value]) -> Result<MessageCatalogue, Thrown> {
    let given = arguments.first().unwrap_or(&Value::Null);
    MessageCatalogueObject::of(given).ok_or_else(|| {
        Thrown::new(
            "TypeError",
            format!(
                "{MESSAGE_CATALOGUE}::{method}(): Argument #1 ($catalogue) must be of type {}, {} given",
                TYPES[1],
                given.debug_type()
            ),
            0,
        )
    })
}

fn thrown(error: &crate::exception::Error) -> Thrown {
    Thrown::new(error.class().name(), error.get_message(), error.get_code())
}

/// The methods that change the catalogue's messages.
fn call_change(
    catalogue: &MessageCatalogue,
    name: &str,
    arguments: &[Value],
) -> Option<Result<(), Thrown>> {
    let messages = || {
        let given = arguments.first().and_then(Value::as_array);
        given.cloned().unwrap_or_default()
    };
    let domain = |i: usize| text(arguments, i, DEFAULT_DOMAIN);
    match name {
        "set" => catalogue.set(
            &text(arguments, 0, b""),
            &text(arguments, 1, b""),
            &domain(2),
        ),
        "replace" => catalogue.replace(&messages(), &domain(1)),
        "add" => catalogue.add(&messages(), &domain(1)),
        "addcatalogue" => {
            return Some(
                catalogue_argument("addCatalogue", arguments)
                    .and_then(|other| catalogue.add_catalogue(&other).map_err(|e| thrown(&e))),
            );
        }
        "addfallbackcatalogue" => {
            return Some(
                catalogue_argument("addFallbackCatalogue", arguments).and_then(|other| {
                    catalogue
                        .add_fallback_catalogue(&other)
                        .map_err(|e| thrown(&e))
                }),
            );
        }
        _ => return None,
    }
    Some(Ok(()))
}

/// The methods of the two metadata interfaces.
fn call_metadata(catalogue: &MessageCatalogue, name: &str, arguments: &[Value]) -> Option<Value> {
    let key = text(arguments, 0, b"");
    let domain = |i: usize| text(arguments, i, DEFAULT_DOMAIN);
    let value = || arguments.get(1).cloned().unwrap_or_default();
    match name {
        "getmetadata" => return Some(catalogue.get_metadata(&key, &domain(1))),
        "getcataloguemetadata" => {
            return Some(catalogue.get_catalogue_metadata(&key, &domain(1)));
        }
        "setmetadata" => catalogue.set_metadata(&key, value(), &domain(2)),
        "deletemetadata" => catalogue.delete_metadata(&key, &domain(1)),
        "setcataloguemetadata" => catalogue.set_catalogue_metadata(&key, value(), &domain(2)),
        "deletecataloguemetadata" => catalogue.delete_catalogue_metadata(&key, &domain(1)),
        _ => return None,
    }
    Some(Value::Null)
}

impl PhpObject for MessageCatalogueObject {
    fn class(&self) -> &str {
        MESSAGE_CATALOGUE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        TYPES.iter().any(|t| t.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        [
            "add",
            "addCatalogue",
            "addFallbackCatalogue",
            "all",
            "defines",
            "deleteCatalogueMetadata",
            "deleteMetadata",
            "get",
            "getCatalogueMetadata",
            "getDomains",
            "getFallbackCatalogue",
            "getLocale",
            "getMetadata",
            "has",
            "replace",
            "set",
            "setCatalogueMetadata",
            "setMetadata",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let catalogue = &self.0;
        let name = name.to_ascii_lowercase();
        let id = || text(arguments, 0, b"");
        let domain = || text(arguments, 1, DEFAULT_DOMAIN);
        Some(Ok(match name.as_str() {
            "getlocale" => Value::String(catalogue.get_locale()),
            "getdomains" => Value::Array(catalogue.get_domains()),
            "all" => {
                let domain = arguments
                    .first()
                    .filter(|v| !v.is_null())
                    .map(|_| text(arguments, 0, b""));
                Value::Array(catalogue.all(domain.as_deref()))
            }
            "get" => Value::String(catalogue.get(&id(), &domain())),
            "has" => Value::Bool(catalogue.has(&id(), &domain())),
            "defines" => Value::Bool(catalogue.defines(&id(), &domain())),
            "getfallbackcatalogue" => catalogue
                .get_fallback_catalogue()
                .map_or(Value::Null, Self::value),
            _ => match call_change(catalogue, &name, arguments) {
                Some(result) => return Some(result.map(|()| Value::Null)),
                None => call_metadata(catalogue, &name, arguments)?,
            },
        }))
    }
}
