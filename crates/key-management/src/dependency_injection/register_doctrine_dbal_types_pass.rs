//! Port of RegisterDoctrineDbalTypesPass.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

use std::collections::HashSet;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};

use super::{logic, reference};

const TYPES: &str = ".key_management.doctrine_dbal.types";
const CLASSES: &str = ".key_management.encrypted_column_classes";
const PROTOTYPE: &str = ".key_management.doctrine_dbal.encrypted_type";
const DBAL_TYPE: &str = "Doctrine\\DBAL\\Types\\Type";

/// `final class RegisterDoctrineDbalTypesPass`: declares the encrypted
/// Doctrine DBAL types as services with the tag `doctrine.dbal.type`,
/// which `DoctrineBundle` gives to its connections.
///
/// A type of `key_management.doctrine_dbal.types` goes to each connection.
/// The type of an encrypted column goes to the connections of the entity
/// managers that map its class. Each connection has its own service, so
/// the parent type is the instance that this connection resolves.
#[derive(Debug, Clone, Copy, Default)]
pub struct RegisterDoctrineDbalTypesPass;

/// The parameter `name` when it is an array, else an empty one.
fn array_parameter(container: &ContainerBuilder, name: &str) -> Result<PhpArray> {
    if !container.has_parameter(name) {
        return Ok(PhpArray::new());
    }
    Ok(match container.get_parameter(name)? {
        Value::Array(array) => array,
        _ => PhpArray::new(),
    })
}

fn string_of(value: Option<&Value>) -> PhpString {
    value.and_then(Value::to_php_string).unwrap_or_default()
}

fn field(array: &Value, name: impl Into<Key>) -> Option<&Value> {
    array.as_array()?.get(&name.into())
}

fn key_text(key: &Key) -> String {
    string_of(Some(&key.to_value()))
        .to_string_lossy()
        .into_owned()
}

/// `assertNoCircularParents($types)`.
fn assert_no_circular_parents(types: &PhpArray) -> Result<()> {
    for name in types.keys() {
        let mut seen = HashSet::new();
        let mut current = name.clone();
        while let Some(ty) = types.get(&current).filter(|ty| !ty.is_null()) {
            if !seen.insert(current.clone()) {
                return Err(logic(format!(
                    "The encrypted type \"{}\" has a circular parent type definition.",
                    key_text(&current)
                )));
            }
            current = Key::from_bytes(string_of(field(ty, "type")).as_bytes());
        }
    }
    Ok(())
}

/// `getConnectionsByNamespace($container)`: the connections of the entity
/// managers, by the namespace of the classes that they map.
fn connections_by_namespace(
    container: &ContainerBuilder,
) -> Result<Vec<(PhpString, Vec<PhpString>)>> {
    let entity_manager_connections =
        array_parameter(container, "doctrine.entity_manager_connections")?;
    let mut namespaces: Vec<(PhpString, Vec<PhpString>)> = Vec::new();
    for (name, id) in array_parameter(container, "doctrine.entity_managers")?.iter() {
        let driver = format!("doctrine.orm.{}_metadata_driver", key_text(name));
        let Some(connection) = entity_manager_connections
            .get(name)
            .filter(|connection| !connection.is_null())
        else {
            continue;
        };
        let id = string_of(Some(id)).to_string_lossy().into_owned();
        if !container.has_definition(&id) || !container.has_definition(&driver) {
            continue;
        }
        for call in container.get_definition(&driver)?.method_calls().values() {
            let namespace = match string_of(field(call, 0)).as_bytes() {
                b"addDriver" => string_of(field(call, 1).and_then(|args| field(args, 1))),
                b"setDefaultDriver" => PhpString::default(),
                _ => continue,
            };
            let connection = string_of(Some(connection));
            match namespaces.iter_mut().find(|(known, _)| *known == namespace) {
                Some((_, connections)) => connections.push(connection),
                None => namespaces.push((namespace, vec![connection])),
            }
        }
    }
    Ok(namespaces)
}

impl RegisterDoctrineDbalTypesPass {
    /// `RegisterDoctrineDbalTypesPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\DependencyInjection\\RegisterDoctrineDbalTypesPass";
}

impl CompilerPassInterface for RegisterDoctrineDbalTypesPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let types = array_parameter(container, TYPES)?;
        if types.is_empty() {
            return Ok(());
        }
        if !container.has_parameter("doctrine.connections") {
            let names: Vec<String> = types.keys().map(key_text).collect();
            return Err(logic(format!(
                "The encrypted Doctrine DBAL types \"{}\" can only be declared on the connections of DoctrineBundle. Try running \"composer require doctrine/doctrine-bundle\".",
                names.join("\", \"")
            )));
        }
        assert_no_circular_parents(&types)?;

        let prototype = container.get_definition(PROTOTYPE)?;
        let connections = array_parameter(container, "doctrine.connections")?;
        let classes = array_parameter(container, CLASSES)?;
        let namespaces = connections_by_namespace(container)?;

        for (name, ty) in types.iter() {
            let parent = field(ty, "type").cloned().unwrap_or(Value::Null);
            let key = field(ty, "key").cloned().unwrap_or(Value::Null);

            let mut mapped = PhpArray::new();
            let of_type = classes.get(name).and_then(Value::as_array);
            for class in of_type.into_iter().flat_map(PhpArray::values) {
                let class = string_of(Some(class));
                for (_, names) in namespaces
                    .iter()
                    .filter(|(namespace, _)| class.as_bytes().starts_with(namespace.as_bytes()))
                {
                    for connection in names {
                        mapped.insert(Key::from_bytes(connection.as_bytes()), Value::Bool(true));
                    }
                }
            }
            // A type that no entity manager maps goes to every connection.
            let targets = if mapped.is_empty() {
                &connections
            } else {
                &mapped
            };

            for connection in targets.keys() {
                let connection_name = key_text(connection);
                let parent_type = Definition::new(Some(DBAL_TYPE), php_array![parent.clone()]);
                parent_type.set_factory(php_array![
                    reference(&format!(
                        "doctrine.dbal.{connection_name}_connection.type_provider"
                    )),
                    "get"
                ]);

                let definition = prototype.clone_object();
                definition.set_abstract(false);
                container
                    .set_definition(
                        &format!("{PROTOTYPE}.{}~{connection_name}", key_text(name)),
                        definition,
                    )?
                    .replace_argument(0, parent_type)?
                    .replace_argument(2, key.clone())?
                    .replace_argument(3, parent.clone())?
                    .add_tag(
                        "doctrine.dbal.type",
                        php_array![
                            "type_name" => name.to_value(),
                            "connection" => connection.to_value(),
                        ],
                    );
            }
        }
        Ok(())
    }
}
