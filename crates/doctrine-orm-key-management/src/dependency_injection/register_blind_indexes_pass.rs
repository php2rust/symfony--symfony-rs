//! Port of DependencyInjection/RegisterBlindIndexesPass.php: gives the
//! listener the blind indexes of the application.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-orm-key-management DependencyInjection/RegisterBlindIndexesPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::{CompilerPassInterface, ServiceLocatorTagPass};
use symfony_dependency_injection::container_builder::EnvFormat;
use symfony_dependency_injection::exception::{Error, from_thrown};
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};
use symfony_key_management::blind_index::{BlindIndex, StoredKeyBlindIndex};

use super::{item, text};
use crate::BlindIndexed;

/// The position of the `$name` parameter in the constructors of
/// `BlindIndex` and `StoredKeyBlindIndex`.
const NAME_POSITION: i64 = 2;

/// `class RegisterBlindIndexesPass`: gives the listener the tagged blind
/// indexes, by the name in the tag.
///
/// The name comes from the tag, because the service does not show it. Two
/// indexes with one name are refused: with one key they would give the same
/// tags, and the attribute could not tell them apart. For that reason the
/// pass gives the name to the `$name` argument of a `BlindIndex` or a
/// `StoredKeyBlindIndex` that does not have it, and refuses another name
/// there. It does not change an index class of the application.
///
/// A service that is autoconfigured and tagged by hand has the tag twice.
/// Only the tags with a name count.
///
/// The pass removes the listener when there is no index.
#[derive(Debug, Clone)]
pub struct RegisterBlindIndexesPass {
    listener_id: String,
    tag: String,
}

impl Default for RegisterBlindIndexesPass {
    fn default() -> Self {
        Self::new(
            "key_management.blind_index_listener",
            "key_management.blind_index",
        )
    }
}

fn invalid_argument(message: &str) -> Error {
    from_thrown("InvalidArgumentException", message)
}

impl RegisterBlindIndexesPass {
    /// `RegisterBlindIndexesPass::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineOrm\\DependencyInjection\\RegisterBlindIndexesPass";

    /// `new RegisterBlindIndexesPass($listenerId, $tag)`.
    #[must_use]
    pub fn new(listener_id: impl Into<String>, tag: impl Into<String>) -> Self {
        Self {
            listener_id: listener_id.into(),
            tag: tag.into(),
        }
    }

    /// `bindName($container, $id, $name)`.
    fn bind_name(&self, container: &mut ContainerBuilder, id: &str, name: &Value) -> Result<()> {
        let definition = container.get_definition(id)?;
        let class = definition.class().map_or(Value::Null, Value::from);
        let class = text(&container.get_parameter_bag().resolve_value(&class, &[])?);

        // only the indexes of the component have a "$name" argument that
        // this pass can fill
        if class != BlindIndex::CLASS && class != StoredKeyBlindIndex::CLASS {
            return Ok(());
        }

        let arguments = definition.arguments();
        let stated = arguments
            .get(&Key::from("$name"))
            .or_else(|| arguments.get(&Key::Int(NAME_POSITION)));
        let Some(stated) = stated else {
            definition.set_argument("$name", name.clone());
            return Ok(());
        };

        let stated = container.get_parameter_bag().resolve_value(stated, &[])?;
        if stated.as_string().is_some()
            && !stated.identical(name)
            && stated.identical(&container.resolve_env_placeholders(
                stated.clone(),
                &EnvFormat::Placeholder,
                None,
            )?)
        {
            return Err(invalid_argument(&format!(
                "Service \"{id}\" is tagged \"{}\" for the index \"{}\" but derives its tags under \"{}\": two indexes deriving under one name tag a value alike over a shared key, whatever their tags say. Leave its \"$name\" argument out, the tag provides it.",
                self.tag,
                text(name),
                text(&stated)
            )));
        }
        Ok(())
    }
}

impl CompilerPassInterface for RegisterBlindIndexesPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition(&self.listener_id) {
            return Ok(());
        }

        let mut indexes = PhpArray::new();
        let tagged = container.find_tagged_service_ids(&self.tag, false)?;
        for (id, tags) in tagged.iter() {
            let mut declared = Vec::new();
            for attributes in tags.values().filter_map(Value::as_array) {
                if let Some(index) = item(attributes, "index") {
                    declared.push(container.get_parameter_bag().resolve_value(index, &[])?);
                }
            }

            let name = match declared.as_slice() {
                [] => {
                    return Err(invalid_argument(&format!(
                        "The \"{}\" tag of service \"{id}\" must carry an \"index\", the name an entity states in its \"{}\" attribute to reach that index.",
                        self.tag,
                        BlindIndexed::CLASS
                    )));
                }
                [name] => name,
                names => {
                    let names: Vec<String> = names.iter().map(text).collect();
                    return Err(invalid_argument(&format!(
                        "Service \"{id}\" is tagged \"{}\" under the names \"{}\", but an index derives its tags under one: a second name is a second index.",
                        self.tag,
                        names.join("\", \"")
                    )));
                }
            };

            let key = Key::from_bytes(text(name).as_bytes());
            if let Some(first) = indexes.get(&key).and_then(Reference::from_value) {
                return Err(invalid_argument(&format!(
                    "Services \"{}\" and \"{id}\" are both blind indexes named \"{}\", which the \"{}\" attribute cannot tell apart. Give one of them a name of its own.",
                    first.id(),
                    text(name),
                    BlindIndexed::CLASS
                )));
            }

            self.bind_name(container, id, name)?;
            indexes.insert(key, Value::from(Reference::new(id)));
        }

        if indexes.is_empty() {
            container.remove_definition(&self.listener_id);
            return Ok(());
        }

        let locator = ServiceLocatorTagPass::register(container, &indexes, None)?;
        container
            .get_definition(&self.listener_id)?
            .set_argument(0, Value::from(locator));
        Ok(())
    }
}
