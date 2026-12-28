//! Port of DependencyInjection/RegisterEncryptedColumnsPass.php: registers
//! the encrypted types that the entities need.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-orm-key-management DependencyInjection/RegisterEncryptedColumnsPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value, php_array};
use php2rust_doctrine_orm::mapping::attributes::{MappingAttribute, property_attributes};
use php2rust_doctrine_orm::mapping::typed_field_mapper::{
    DefaultTypedFieldMapper, TypedFieldMapper as _,
};
use php2rust_doctrine_persistence::php_reflection::{ReflectionClass, ReflectionProperty};
use symfony_dependency_injection::argument::LazyProxyArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::exception::from_thrown;
use symfony_dependency_injection::{
    ContainerBuilder, Definition, InvalidBehavior, Reference, Result,
};

use super::{ConfigureEncryptedColumns, item, logic, text};
use crate::Encrypted;

const TAG: &str = "key_management.encrypted_column";
const LISTENER: &str = "key_management.encrypted_column_listener";
const TYPES: &str = ".key_management.doctrine_dbal.types";
const CLASSES: &str = ".key_management.encrypted_column_classes";
const CACHE: &str = "cache.key_management.encrypted_columns";
const STORED_ENCRYPTER: &str = "key_management.stored_envelope_encrypter";

/// The attributes that make a class an entity, an embeddable or a mapped
/// superclass.
const MAPPED: [&str; 3] = [
    "Doctrine\\ORM\\Mapping\\Entity",
    "Doctrine\\ORM\\Mapping\\Embeddable",
    "Doctrine\\ORM\\Mapping\\MappedSuperclass",
];

/// `class RegisterEncryptedColumnsPass`: registers the encrypted types and
/// the configurators of the entity managers that the [`Encrypted`] columns
/// need.
///
/// Explicit keys use types that the container knows when it compiles.
/// [`Self::autoconfigure`] tags the entities, embeddables and mapped
/// superclasses that the container loads with their encrypted columns. The
/// `.key_management.doctrine_dbal.types` parameter holds the types that the
/// configuration declares, and this pass adds one type per key and type. A
/// declared type serves the columns of its key and type. The
/// `.key_management.encrypted_column_classes` parameter lists the classes
/// that use each type that the pass adds.
///
/// A column without a key gets its scope from the metadata of the ORM,
/// after the creation of the entity manager. The listener finds these types
/// once per entity manager, and the `cache.key_management.encrypted_columns`
/// pool keeps them. In debug mode there is no such pool.
#[derive(Debug, Clone, Copy, Default)]
pub struct RegisterEncryptedColumnsPass;

/// `$array[$key][$name] ??= $value`.
fn add_default(array: &mut PhpArray, key: &Value, name: &str, value: &str) {
    let key = Key::from_bytes(string(key).as_bytes());
    let mut inner = array
        .get(&key)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if item(&inner, name).is_none() {
        inner.insert(name, Value::from(value));
    }
    array.insert(key, Value::Array(inner));
}

/// `$names[$key][$type] ?? null`.
fn name_of(names: &PhpArray, key: &Value, ty: &str) -> Option<String> {
    names
        .get(&Key::from_bytes(string(key).as_bytes()))
        .and_then(Value::as_array)
        .and_then(|types| item(types, ty))
        .map(text)
}

fn string(value: &Value) -> PhpString {
    value.to_php_string().unwrap_or_default()
}

/// `typeOf($property)`: the type that the ORM gives to the column.
fn type_of(property: &ReflectionProperty) -> Result<String, Thrown> {
    let mut mapping = php_array!["fieldName" => property.get_name()];
    let declared = property_attributes(property.class(), property.get_name())
        .into_iter()
        .find_map(|attribute| match attribute {
            MappingAttribute::Column(column) => Some(column.r#type),
            _ => None,
        });
    if let Some(Some(ty)) = declared {
        mapping.insert("type", Value::from(ty.as_str()));
    }
    if property.has_type() {
        mapping = DefaultTypedFieldMapper::default().validate_and_complete(mapping, property)?;
    }
    Ok(item(&mapping, "type").map_or_else(|| "string".to_owned(), text))
}

impl RegisterEncryptedColumnsPass {
    /// `RegisterEncryptedColumnsPass::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineOrm\\DependencyInjection\\RegisterEncryptedColumnsPass";

    /// `autoconfigure($definition, $mapping, $class)`: tags a class that the
    /// ORM maps with the key and the type of each encrypted column.
    ///
    /// It reads the parent classes too, because a parent can be outside of
    /// the directories that the container loads.
    ///
    /// # Errors
    ///
    /// What the ORM throws for the type of a property.
    pub fn autoconfigure(definition: &Definition, class: &ReflectionClass) -> Result<()> {
        let mut current = Some(class.clone());
        while let Some(reflection) = current {
            for property in reflection.info().properties() {
                let property = ReflectionProperty::new(reflection.get_name(), property.name())
                    .map_err(|e| thrown(&e))?;
                let Some(attribute) = Encrypted::of(&property) else {
                    continue;
                };
                let key = attribute.key.map_or(Value::Null, Value::String);
                let ty = type_of(&property).map_err(|e| thrown(&e))?;
                definition.add_resource_tag(TAG, php_array!["key" => key, "type" => ty]);
            }
            current = reflection.get_parent_class();
        }
        Ok(())
    }

    /// `trackMappedClasses($container)`.
    fn track_mapped_classes(container: &mut ContainerBuilder) -> Result<()> {
        let definitions: Vec<Definition> = container.get_definitions().values().cloned().collect();
        for definition in definitions {
            if !definition.is_autoconfigured()
                || (definition.is_abstract() && !definition.has_tag("container.excluded"))
                || definition.has_tag("container.ignore_attributes")
            {
                continue;
            }
            let Some(class) =
                container.get_reflection_class(definition.class().as_deref(), false)?
            else {
                continue;
            };
            if class
                .attributes
                .iter()
                .any(|a| MAPPED.iter().any(|m| a.class.eq_ignore_ascii_case(m)))
            {
                // the resource registered by getReflectionClass() ignores
                // the private properties that autoconfigure() reads
                container.add_object_resource(&class.name)?;
            }
        }
        Ok(())
    }

    /// Gives the listener the encrypter and the cache, and each entity
    /// manager a configurator that registers the types.
    fn configure_entity_managers(container: &mut ContainerBuilder) -> Result<()> {
        let envelopes = LazyProxyArgument::new(
            Reference::new(STORED_ENCRYPTER),
            &Value::Array(PhpArray::new()),
        )?;
        container
            .get_definition(LISTENER)?
            .set_argument(1, Value::from(envelopes))
            .set_argument(
                2,
                Value::from(Reference::with_behavior(CACHE, InvalidBehavior::Null)),
            );

        let managers = if container.has_parameter("doctrine.entity_managers") {
            container.get_parameter("doctrine.entity_managers")?
        } else {
            Value::Null
        };
        for (name, id) in managers.as_array().into_iter().flat_map(PhpArray::iter) {
            let id = text(id);
            let manager = container.find_definition(&id)?;
            let previous = match manager.configurator() {
                Value::Null => Value::Null,
                previous => {
                    let closure = Definition::new(Some("Closure"), php_array![previous]);
                    closure.set_factory(Value::Array(php_array!["Closure", "fromCallable"]));
                    Value::from(closure)
                }
            };
            let configurator_id = format!(".key_management.configure_encrypted_columns.{id}");
            container
                .register(&configurator_id, Some(ConfigureEncryptedColumns::CLASS))?
                .set_arguments(php_array![
                    Value::from(Reference::new(LISTENER)),
                    name.to_value(),
                    previous,
                ]);
            manager.set_configurator(Value::Array(php_array![
                Value::from(Reference::new(configurator_id)),
                "__invoke",
            ]));
        }
        Ok(())
    }
}

fn thrown(thrown: &Thrown) -> symfony_dependency_injection::exception::Error {
    from_thrown(&thrown.class, &thrown.message.to_string_lossy())
}

impl CompilerPassInterface for RegisterEncryptedColumnsPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition(LISTENER) {
            return Ok(());
        }

        Self::track_mapped_classes(container)?;

        let mut types = if container.has_parameter(TYPES) {
            container.get_parameter(TYPES)?.as_array().cloned()
        } else {
            None
        };
        let mut names = PhpArray::new();
        for (name, ty) in types.iter().flat_map(PhpArray::iter) {
            let ty = ty.as_array().cloned().unwrap_or_default();
            let key = item(&ty, "key").cloned().unwrap_or_default();
            let wrapped = item(&ty, "type").map_or_default(text);
            add_default(&mut names, &key, &wrapped, &text(&name.to_value()));
        }

        let mut automatic = false;
        let mut classes = PhpArray::new();
        let tagged = container.find_tagged_resource_ids(TAG, false)?;
        for (id, tags) in tagged.iter() {
            let class = container.get_definition(id)?.class().unwrap_or_default();
            for attributes in tags.values().filter_map(Value::as_array) {
                let ty = item(attributes, "type").map_or_default(text);
                let Some(key) = item(attributes, "key") else {
                    if !container.has_definition(STORED_ENCRYPTER) {
                        return Err(logic(&format!(
                            "An encrypted column of \"{class}\" omits its key and needs a data key store: configure \"key_management.store\", or set an explicit key."
                        )));
                    }
                    automatic = true;
                    continue;
                };

                let name = if let Some(name) = name_of(&names, key, &ty) {
                    name
                } else {
                    let Some(types) = &mut types else {
                        return Err(logic(&format!(
                            "The encrypted columns of \"{class}\" need an envelope encrypter: configure \"key_management.store\", or set \"key_management.default_client\"."
                        )));
                    };
                    let name = format!("encrypted_{ty}@{}", text(key));
                    if let Some(known) = item(types, &name).and_then(Value::as_array) {
                        return Err(logic(&format!(
                            "The encrypted type \"{name}\" is configured to wrap the \"{}\" type under the key \"{}\", but that name is the one given to the encrypted columns of type \"{ty}\" under that key. Rename it.",
                            item(known, "type").map_or_default(text),
                            item(known, "key").map_or_default(text)
                        )));
                    }
                    let added = php_array!["type" => ty.as_str(), "key" => key.clone()];
                    types.insert(name.as_str(), Value::Array(added));
                    add_default(&mut names, key, &ty, &name);
                    classes.insert(name.as_str(), Value::Array(PhpArray::new()));
                    name
                };

                if let Some(Value::Array(users)) = classes.get_mut(&Key::from(name.as_str()))
                    && !users.values().any(|user| text(user) == class)
                {
                    let _ = users.push(Value::from(class.as_str()));
                }
            }
        }

        container
            .get_definition(LISTENER)?
            .set_argument(0, Value::Array(names));
        container.set_parameter(CLASSES, Value::Array(classes))?;

        if automatic {
            Self::configure_entity_managers(container)?;
        }

        if let Some(types) = types {
            container.set_parameter(TYPES, Value::Array(types))?;
        }
        Ok(())
    }
}
