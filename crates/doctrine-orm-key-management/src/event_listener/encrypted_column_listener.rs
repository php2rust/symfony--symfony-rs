//! Port of EventListener/EncryptedColumnListener.php: gives the encrypted
//! columns their type.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-orm-key-management EventListener/EncryptedColumnListener.php

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::hash::{Output, hash};
use php2rs_compatibility_tools::value::{
    Key, PhpArray, PhpString, Thrown, Value, base64, php_array, serialize,
};
use php2rust_doctrine_dbal::Configuration;
use php2rust_doctrine_dbal::types::{Type, TypesException};
use php2rust_doctrine_event_manager::{EventArgs, EventListener, ListenerError};
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::event::LoadClassMetadataEventArgs;
use php2rust_doctrine_orm::mapping::{ClassMetadata, ClassMetadataFactory};
use php2rust_doctrine_persistence::mapping::AbstractClassMetadataFactory as _;
use php2rust_doctrine_persistence::php_reflection::ReflectionProperty;
use psr_cache::{CacheItemInterface as _, CacheItemPoolInterface as _};
use symfony_cache::abstract_adapter::to_thrown;
use symfony_cache::adapter::SharedAdapter;
use symfony_doctrine_dbal_key_management::EncryptedType;
use symfony_key_management::EnvelopeCrypter;
use symfony_key_management::exception::Result;

use super::properties;
use crate::Encrypted;

/// The start of the name of a type whose key is not given.
const AUTOMATIC_TYPE_PREFIX: &str = "key_management_auto_v1_";

/// The encrypted types to register, by name.
type AutomaticTypes = Vec<(String, AutomaticType)>;

/// `array{type: string, key: string}`.
struct AutomaticType {
    /// The name of the type that converts the value before the encryption.
    parent: String,
    /// The scope of the data key.
    key: String,
}

/// `class EncryptedColumnListener`: gives the columns that have an
/// [`Encrypted`] attribute their encrypted type.
///
/// The types of explicit keys are registered before the first query. A
/// column without a key uses the data key store, with a scope that comes
/// from the names of its schema, table and column. Call [`Self::register`]
/// after the creation of the entity manager, to register these types. With
/// a cache, the listener finds them once and does not load all the metadata
/// each time.
///
/// Add this listener after the listeners that change the names of tables or
/// columns, so that the scopes come from the final names.
pub struct EncryptedColumnListener {
    types: PhpArray,
    automatic_envelopes: Option<Arc<dyn EnvelopeCrypter>>,
    cache: Option<SharedAdapter>,
    /// The metadata factory of [`Self::register`] while it finds the types.
    factory: Mutex<Option<Arc<ClassMetadataFactory>>>,
}

impl fmt::Debug for EncryptedColumnListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EncryptedColumnListener")
            .field("types", &self.types)
            .field("automatic_envelopes", &self.automatic_envelopes)
            .field("cache", &self.cache)
            .finish_non_exhaustive()
    }
}

fn logic(message: impl Into<PhpString>) -> Thrown {
    Thrown::new("LogicException", message, 0)
}

fn type_error(error: &TypesException) -> Thrown {
    Thrown::new(error.class(), error.message(), 0)
}

fn lossy(value: &PhpString) -> String {
    value.to_string_lossy().into_owned()
}

/// `$types[$key][$type] ?? null`.
fn type_name(types: &PhpArray, key: &PhpString, ty: &str) -> Option<String> {
    types
        .get(&Key::from_bytes(key.as_bytes()))?
        .as_array()?
        .get(&Key::from(ty))?
        .to_php_string()
        .map(|name| lossy(&name))
}

fn hex(algorithm: &[u8], data: &[u8]) -> Result<String> {
    Ok(lossy(&hash(algorithm, data, Output::Hex)?))
}

/// The type in a name that this listener made, or the name itself.
fn parent_of(name: &str) -> String {
    let decode = || {
        let (encoded, digest) = name.strip_prefix(AUTOMATIC_TYPE_PREFIX)?.split_once('.')?;
        let is_digest = digest.len() == 64
            && digest
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        let decoded = base64::decode_strict(encoded.as_bytes()).filter(|_| is_digest)?;
        (base64::encode(&decoded) == encoded)
            .then(|| String::from_utf8(decoded).ok())
            .flatten()
    };
    decode().unwrap_or_else(|| name.to_owned())
}

/// The types as the cache keeps them.
fn to_value(types: &AutomaticTypes) -> Value {
    Value::Array(PhpArray::from_iter(types.iter().map(|(name, ty)| {
        let ty = php_array!["type" => ty.parent.as_str(), "key" => ty.key.as_str()];
        (name.as_str(), Value::Array(ty))
    })))
}

/// The types that the cache kept.
fn from_value(value: &Value) -> AutomaticTypes {
    let text = |ty: &Value, name: &str| {
        ty.as_array()?
            .get(&Key::from(name))?
            .to_php_string()
            .map(|s| lossy(&s))
    };
    let types = value.as_array().into_iter().flat_map(PhpArray::iter);
    types
        .filter_map(|(name, ty)| {
            let ty = AutomaticType {
                parent: text(ty, "type")?,
                key: text(ty, "key")?,
            };
            Some((String::from_utf8_lossy(&name.bytes()).into_owned(), ty))
        })
        .collect()
}

/// `$types += $others`.
fn add(types: &mut AutomaticTypes, others: AutomaticTypes) {
    for (name, ty) in others {
        if !types.iter().any(|(known, _)| *known == name) {
            types.push((name, ty));
        }
    }
}

impl EncryptedColumnListener {
    /// `EncryptedColumnListener::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineOrm\\EventListener\\EncryptedColumnListener";

    /// `new EncryptedColumnListener($types, $automaticEnvelopes, $cache)`:
    /// the names of the encrypted types, by key and by the type that they
    /// wrap; the encrypter with a data key store, for the columns without a
    /// key; and a cache for the types of these columns, by entity manager.
    #[must_use]
    pub fn new(
        types: PhpArray,
        automatic_envelopes: Option<Arc<dyn EnvelopeCrypter>>,
        cache: Option<SharedAdapter>,
    ) -> Self {
        Self {
            types,
            automatic_envelopes,
            cache,
            factory: Mutex::new(None),
        }
    }

    fn factory(&self) -> MutexGuard<'_, Option<Arc<ClassMetadataFactory>>> {
        self.factory.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `loadClassMetadata($event)`.
    ///
    /// # Errors
    ///
    /// `LogicException` for an attribute on a property that is not a
    /// column, for a key and a type without an encrypted type, or for a
    /// column without a key when there is no data key store.
    pub fn load_class_metadata(&self, event: &LoadClassMetadataEventArgs) -> Result<()> {
        let metadata = event.get_class_metadata();
        let class = metadata.read().get_name().to_owned();
        let reflection = metadata.read().refl_class.clone();

        for property in properties(reflection.as_ref())? {
            let Some(attribute) = Encrypted::of(&property) else {
                continue;
            };
            let name = property.get_name();
            let mut metadata = metadata.write();
            let Some(mapping) = metadata.field_mappings.get_mut(name) else {
                return Err(logic(format!(
                    "The property \"{class}::${name}\" has the \"{}\" attribute but is not a mapped column. Only the value of a column can be encrypted.",
                    Encrypted::CLASS
                )));
            };
            if mapping.declared.is_some() {
                continue;
            }
            let Some(key) = attribute.key else {
                continue;
            };
            let Some(encrypted) = type_name(&self.types, &key, &mapping.r#type) else {
                let message = [
                    b"No encrypted type is registered for the key \"",
                    key.as_bytes(),
                    format!(
                        "\" and the \"{}\" type of \"{class}::${name}\". The KeyManagementBundle registers the types of the \"{}\" attributes it finds in the \"resource\" directories of your services: check that \"{class}\" is there and not excluded, or declare an encrypted type with that key and type in \"key_management.doctrine_dbal.types\".",
                        mapping.r#type,
                        Encrypted::CLASS
                    )
                    .as_bytes(),
                ]
                .concat();
                return Err(logic(message));
            };
            mapping.r#type = encrypted;
        }

        let manager = event.get_entity_manager();
        let types = self.automatic_types(metadata, manager, &mut false)?;
        self.register_automatic_types(&types, manager)
    }

    /// `register($manager, $name)`: registers the types of the columns
    /// without a key, from metadata that is loaded or cached.
    ///
    /// It loads the metadata of each mapped class. With a cache, it saves
    /// the types under `name`, the name of the entity manager, and the next
    /// calls load no metadata.
    ///
    /// It uses a metadata factory of its own, so that the factory of the
    /// manager stays empty: the metadata cache warmer of `DoctrineBundle`
    /// needs that. When a listener after this one changed the name of a
    /// table or a column, the metadata cache does not have the final names.
    /// Then it does not cache the types, and it loads the metadata of the
    /// manager to correct the names.
    ///
    /// # Errors
    ///
    /// `LogicException` for a column without a key when there is no data
    /// key store, and what the ORM and the cache throw.
    pub fn register(&self, manager: &Arc<dyn EntityManagerInterface>, name: &str) -> Result<()> {
        let mut item = match &self.cache {
            None => None,
            Some(cache) => {
                let key = format!("automatic_types.{}", hex(b"xxh128", name.as_bytes())?);
                Some((
                    cache,
                    cache.get_item(key.as_bytes()).map_err(|e| to_thrown(&e))?,
                ))
            }
        };
        if let Some((_, item)) = &item
            && item.is_hit()
        {
            return self.register_automatic_types(&from_value(&item.get()), manager);
        }

        let factory_name = manager
            .get_configuration()
            .get_class_metadata_factory_name();
        let factory = Arc::new(ClassMetadataFactory::new_of_class(&factory_name)?);
        factory.set_entity_manager_instance(manager);
        *self.factory() = Some(Arc::clone(&factory));

        let mut renamed = false;
        let found = self.all_types(&factory, manager, &mut renamed);
        *self.factory() = None;
        let mut types = found?;

        if renamed {
            types = self.all_types(manager.get_metadata_factory(), manager, &mut false)?;
        } else if let Some((cache, item)) = &mut item {
            item.set(to_value(&types));
            cache.save(item);
        }

        self.register_automatic_types(&types, manager)
    }

    /// The types of all the metadata of `factory`.
    fn all_types(
        &self,
        factory: &ClassMetadataFactory,
        manager: &Arc<dyn EntityManagerInterface>,
        renamed: &mut bool,
    ) -> Result<AutomaticTypes> {
        let mut types = AutomaticTypes::new();
        for metadata in factory.get_all_metadata()? {
            add(
                &mut types,
                self.automatic_types(&metadata, manager, renamed)?,
            );
        }
        Ok(types)
    }

    /// `automaticTypes($metadata, $manager, $renamed)`: gives each column
    /// without a key the name of its type, and returns these types. It sets
    /// `renamed` when a column had another type name, from before the change
    /// of the name of a table or a column.
    fn automatic_types(
        &self,
        metadata: &Arc<ClassMetadata>,
        manager: &Arc<dyn EntityManagerInterface>,
        renamed: &mut bool,
    ) -> Result<AutomaticTypes> {
        let (class, joined, mappings) = {
            let metadata = metadata.read();
            if metadata.is_mapped_superclass || metadata.is_embedded_class {
                return Ok(AutomaticTypes::new());
            }
            let mappings: Vec<_> = metadata.field_mappings.values().cloned().collect();
            (
                metadata.get_name().to_owned(),
                metadata.is_inheritance_type_joined(),
                mappings,
            )
        };

        let mut types = AutomaticTypes::new();
        for mapping in mappings {
            let property = ReflectionProperty::new(
                mapping
                    .original_class
                    .as_deref()
                    .or(mapping.declared.as_deref())
                    .unwrap_or(&class),
                mapping
                    .original_field
                    .as_deref()
                    .unwrap_or(&mapping.field_name),
            )?;
            if Encrypted::of(&property).is_none_or(|attribute| attribute.key.is_some()) {
                continue;
            }
            if self.automatic_envelopes.is_none() {
                return Err(logic(format!(
                    "The encrypted column \"{class}::${}\" omits its key and needs a data key store: configure \"key_management.store\", or set an explicit key.",
                    mapping.field_name
                )));
            }

            let owner = match &mapping.inherited {
                Some(inherited) if joined => {
                    let factory = self.factory().clone();
                    factory
                        .as_ref()
                        .unwrap_or_else(|| manager.get_metadata_factory())
                        .get_metadata_for(inherited)?
                }
                _ => Arc::clone(metadata),
            };
            let place = {
                let owner = owner.read();
                Value::Array(php_array![
                    owner.get_schema_name().map_or(Value::Null, Value::string),
                    owner.get_table_name()?,
                    mapping.column_name.as_str(),
                ])
            };
            let digest = hex(b"sha256", serialize::serialize(&place).as_bytes())?;

            let parent = parent_of(&mapping.r#type);
            let name = format!(
                "{AUTOMATIC_TYPE_PREFIX}{}.{digest}",
                base64::encode(parent.as_bytes())
            );
            *renamed = *renamed || name != mapping.r#type;
            if let Some(mapping) = metadata.write().field_mappings.get_mut(&mapping.field_name) {
                mapping.r#type.clone_from(&name);
            }
            let ty = AutomaticType {
                parent,
                key: format!("orm:{digest}"),
            };
            add(&mut types, vec![(name, ty)]);
        }
        Ok(types)
    }

    /// `registerAutomaticTypes($types, $manager)`.
    fn register_automatic_types(
        &self,
        types: &AutomaticTypes,
        manager: &Arc<dyn EntityManagerInterface>,
    ) -> Result<()> {
        if types.is_empty() {
            return Ok(());
        }
        let Some(envelopes) = &self.automatic_envelopes else {
            return Err(logic(
                "The encrypted columns that omit their key need a data key store: configure \"key_management.store\", or set an explicit key.",
            ));
        };

        let parents = manager
            .get_connection()
            .get_configuration()
            .get_type_provider();
        let provider = if parents.as_type_registry().is_some() {
            Arc::clone(&parents)
        } else {
            Configuration::new().get_type_provider()
        };
        let Some(registry) = provider.as_type_registry() else {
            return Err(logic(
                "The encrypted columns that omit their key require a writable Doctrine type registry.",
            ));
        };

        for (name, ty) in types {
            let encrypted: Arc<dyn Type> = Arc::new(EncryptedType::new(
                parents.get(&ty.parent).map_err(|e| type_error(&e))?,
                Arc::clone(envelopes),
                ty.key.as_str(),
                Some(ty.parent.as_bytes()),
            )?);
            if registry.has(name) {
                registry.override_type(name, encrypted)
            } else {
                registry.register(name, encrypted)
            }
            .map_err(|e| type_error(&e))?;
        }
        Ok(())
    }
}

impl EventListener for EncryptedColumnListener {
    fn call(&self, _event_name: &str, event_args: &dyn EventArgs) -> Result<(), ListenerError> {
        let event_args: &dyn Any = event_args;
        match event_args.downcast_ref::<LoadClassMetadataEventArgs>() {
            Some(event) => Ok(self.load_class_metadata(event)?),
            None => Err(super::unexpected_event(Self::CLASS, "loadClassMetadata")),
        }
    }

    fn class(&self) -> &str {
        Self::CLASS
    }
}
