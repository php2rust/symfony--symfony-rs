//! Port of the `Attribute` namespace: what a property of an entity says
//! about its column.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-orm-key-management Attribute/BlindIndexed.php Attribute/Encrypted.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use php2rust_doctrine_orm::mapping::attributes::{
    CustomAttribute, MappingAttribute, property_attributes,
};
use php2rust_doctrine_persistence::php_reflection::ReflectionProperty;

/// The arguments of the attribute `class` of `property`, when the property
/// has it.
fn arguments(property: &ReflectionProperty, class: &str) -> Option<PhpArray> {
    property_attributes(property.class(), property.get_name())
        .into_iter()
        .find_map(|attribute| match attribute {
            MappingAttribute::Custom(custom) if custom.class.eq_ignore_ascii_case(class) => {
                Some(custom.properties)
            }
            _ => None,
        })
}

fn string(arguments: &PhpArray, name: &str) -> Option<PhpString> {
    arguments
        .get(&Key::from(name))
        .filter(|value| !value.is_null())
        .and_then(Value::to_php_string)
}

/// `#[BlindIndexed]`: the property holds the blind index of another
/// property, and the listener fills it on flush.
///
/// An encrypted column cannot be searched. So an application keeps a keyed
/// tag of the value in a second column, and finds the row with that tag.
/// The attribute is on the property that holds the tag, and says where the
/// tag comes from. It names the index and not the projection: two columns
/// can share a projection, but each has an index of its own. The index
/// service gives its name in its `key_management.blind_index` tag.
///
/// The attribute covers only the writes of the ORM. A query calls
/// `BlindIndexInterface::of()` itself. A row that DBAL inserts, or a bulk
/// `UPDATE`, never reaches the listener and keeps its old tag. The value
/// must be a string that a property holds. An index whose projection covers
/// several forms of a value is refused, because the listener fills one
/// column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlindIndexed {
    /// The property that this one indexes, declared on the same entity.
    pub property: String,
    /// The name of the blind index that gives the tag: the name in the tag
    /// of its service.
    pub index: String,
}

impl BlindIndexed {
    /// `BlindIndexed::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineOrm\\Attribute\\BlindIndexed";

    /// `new BlindIndexed($property, $index)`.
    #[must_use]
    pub fn new(property: impl Into<String>, index: impl Into<String>) -> Self {
        Self {
            property: property.into(),
            index: index.into(),
        }
    }

    /// The attribute of `property`, when it has one.
    #[must_use]
    pub fn of(property: &ReflectionProperty) -> Option<Self> {
        let arguments = arguments(property, Self::CLASS)?;
        let text =
            |name| string(&arguments, name).map_or_default(|s| s.to_string_lossy().into_owned());
        Some(Self::new(text("property"), text("index")))
    }
}

impl From<BlindIndexed> for MappingAttribute {
    fn from(attribute: BlindIndexed) -> Self {
        CustomAttribute {
            class: BlindIndexed::CLASS.to_owned(),
            repeatable: false,
            properties: php_array![
                "property" => attribute.property,
                "index" => attribute.index,
            ],
        }
        .into()
    }
}

/// `#[Encrypted]`: the column of the property is encrypted at rest.
///
/// The column keeps the type that its mapping gives, declared on the column
/// or found from the type of the property. That type converts the value
/// first. Then the value is encrypted, and the column is a binary one.
///
/// The key and the name of the type are authenticated with the value: to
/// change one of them, write the existing values again. Columns with the
/// same key and type name can read the values of each other; give them
/// different keys to keep them apart.
///
/// Without a key, a data key store must be configured, and the scope comes
/// from the names of the schema, the table and the column. Then a new name
/// for a table or a column makes the existing values unreadable. An
/// explicit key keeps the scope.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Encrypted {
    /// The master key that encrypts the values, or the scope of their data
    /// key when the encrypter uses a data key store.
    pub key: Option<PhpString>,
}

impl Encrypted {
    /// `Encrypted::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineOrm\\Attribute\\Encrypted";

    /// `new Encrypted()`: the scope comes from the column.
    #[must_use]
    pub const fn new() -> Self {
        Self { key: None }
    }

    /// `new Encrypted($key)`.
    #[must_use]
    pub fn with_key(key: impl Into<PhpString>) -> Self {
        Self {
            key: Some(key.into()),
        }
    }

    /// The attribute of `property`, when it has one.
    #[must_use]
    pub fn of(property: &ReflectionProperty) -> Option<Self> {
        arguments(property, Self::CLASS).map(|arguments| Self {
            key: string(&arguments, "key"),
        })
    }
}

impl From<Encrypted> for MappingAttribute {
    fn from(attribute: Encrypted) -> Self {
        CustomAttribute {
            class: Encrypted::CLASS.to_owned(),
            repeatable: false,
            properties: php_array!["key" => attribute.key.map_or(Value::Null, Value::String)],
        }
        .into()
    }
}
