//! Port of Symfony\Component\Validator\Mapping\Loader\YamlFileLoader.php:
//! loads the metadata of classes from a YAML mapping file.
//!
//! The file is read once, on first use; a read that throws leaves the
//! loader as it was, so the next call reads it again.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/Loader/YamlFileLoader.php

use std::sync::{PoisonError, RwLock};

use php2rs_compatibility_tools::value::numeric::is_numeric;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_yaml::{Flags, Parser};

use crate::constraints::group_sequence::GroupSequence;
use crate::exception::Error;
use crate::mapping::class_metadata::ClassMetadata;
use crate::mapping::loader::LoaderInterface;
use crate::mapping::loader::abstract_loader::{AbstractLoader, constraint_argument};
use crate::mapping::loader::file_loader::check_file;
use crate::validator::ConstraintObject;

/// What the loader keeps once it has read the file.
#[derive(Debug)]
struct Loaded {
    loader: AbstractLoader,
    classes: PhpArray,
}

/// `YamlFileLoader`.
#[derive(Debug)]
pub struct YamlFileLoader {
    file: String,
    /// `$classes` and the namespace aliases, once read.
    loaded: RwLock<Option<Loaded>>,
}

impl YamlFileLoader {
    /// `new YamlFileLoader($file)`.
    pub fn new(file: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            loaded: RwLock::new(None),
        }
    }

    /// `getMappedClasses()`.
    ///
    /// # Errors
    ///
    /// What reading the file throws.
    pub fn get_mapped_classes(&self) -> Result<Vec<String>, Error> {
        self.with_loaded(|loaded| {
            Ok(loaded
                .classes
                .keys()
                .map(|key| String::from_utf8_lossy(&key.bytes()).into_owned())
                .collect())
        })
    }

    /// `$this->classes` (the test reads it by reflection).
    ///
    /// # Errors
    ///
    /// What reading the file throws.
    pub fn classes(&self) -> Result<PhpArray, Error> {
        self.with_loaded(|loaded| Ok(loaded.classes.clone()))
    }

    /// Reads the file if needed (`loadClassesFromYaml()`), then runs `f`.
    fn with_loaded<T>(&self, f: impl FnOnce(&Loaded) -> Result<T, Error>) -> Result<T, Error> {
        {
            let loaded = self.loaded.read().unwrap_or_else(PoisonError::into_inner);
            if let Some(loaded) = loaded.as_ref() {
                return f(loaded);
            }
        }
        let mut slot = self.loaded.write().unwrap_or_else(PoisonError::into_inner);
        if slot.is_none() {
            *slot = Some(self.load_classes_from_yaml()?);
        }
        match slot.as_ref() {
            Some(loaded) => f(loaded),
            None => unreachable!("the classes were stored above"),
        }
    }

    /// `loadClassesFromYaml()`.
    fn load_classes_from_yaml(&self) -> Result<Loaded, Error> {
        check_file(&self.file)?;

        let mut classes = self.parse_file(&self.file)?;
        let mut loader = AbstractLoader::default();

        if let Some(namespaces) = classes.get(&Key::from("namespaces")) {
            if !matches!(namespaces, Value::Null) {
                let Value::Array(namespaces) = namespaces else {
                    return Err(Error::php(Thrown::new(
                        "Error",
                        "foreach() argument must be of type array|object",
                        0,
                    )));
                };
                for (alias, namespace) in namespaces.iter() {
                    let namespace =
                        string_argument(namespace, "addNamespaceAlias", 2, "namespace")?;
                    loader
                        .add_namespace_alias(&String::from_utf8_lossy(&alias.bytes()), &namespace);
                }
            }
            classes.remove(&Key::from("namespaces"));
        }

        Ok(Loaded { loader, classes })
    }

    /// `parseFile($path)`.
    fn parse_file(&self, path: &str) -> Result<PhpArray, Error> {
        let classes = Parser::new()
            .parse_file(path, Flags::PARSE_CONSTANT)
            .map_err(|e| {
                let mut thrown = Thrown::new(
                    "InvalidArgumentException",
                    format!(
                        "The file \"{path}\" does not contain valid YAML: {}",
                        e.get_message().to_string_lossy()
                    ),
                    0,
                );
                thrown.previous = Some(Box::new(Thrown::new(
                    "Symfony\\Component\\Yaml\\Exception\\ParseException",
                    e.get_message().to_string_lossy().into_owned(),
                    0,
                )));
                Error::php(thrown)
            })?;

        match classes {
            // empty file
            Value::Null => Ok(PhpArray::new()),
            Value::Array(classes) => Ok(classes),
            // not an array
            _ => Err(Error::php(Thrown::new(
                "InvalidArgumentException",
                format!("The file \"{}\" must contain a YAML array.", self.file),
                0,
            ))),
        }
    }
}

/// `parseNodes($nodes)`: an entry with a numeric key whose value is an
/// array of one entry is a constraint (its key the name, its value the
/// options); any other entry is a value, its arrays parsed the same way.
fn parse_nodes(loader: &AbstractLoader, nodes: &PhpArray) -> Result<PhpArray, Error> {
    let mut values = PhpArray::new();

    for (name, child_nodes) in nodes.iter() {
        let numeric = match name {
            Key::Int(_) => true,
            Key::Str(name) => is_numeric(name.as_bytes()),
        };
        match child_nodes {
            Value::Array(child) if numeric && child.len() == 1 => {
                let Some((key, options)) = child.iter().next() else {
                    unreachable!("the array has one entry");
                };
                let options = match options {
                    Value::Array(options) => Value::Array(parse_nodes(loader, options)?),
                    other => other.clone(),
                };
                let constraint =
                    loader.new_constraint(&String::from_utf8_lossy(&key.bytes()), options)?;
                push(&mut values, ConstraintObject::value(constraint))?;
            }
            Value::Array(child) => {
                values.insert(name.clone(), Value::Array(parse_nodes(loader, child)?));
            }
            other => values.insert(name.clone(), other.clone()),
        }
    }

    Ok(values)
}

/// `$values[] = $value`.
fn push(values: &mut PhpArray, value: Value) -> Result<(), Error> {
    values.push(value).map(|_| ()).map_err(|_| {
        Error::php(Thrown::new(
            "Error",
            "Cannot add element to the array as the next element is already occupied",
            0,
        ))
    })
}

/// A `string` parameter of a loader method, as PHP coerces it.
fn string_argument(
    value: &Value,
    method: &str,
    position: usize,
    name: &str,
) -> Result<String, Error> {
    match value {
        Value::String(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_) => Ok(value
            .to_php_string()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned())),
        other => Err(Error::php(Thrown::new(
            "TypeError",
            format!(
                "Symfony\\Component\\Validator\\Mapping\\Loader\\AbstractLoader::{method}(): Argument #{position} (${name}) must be of type string, {} given",
                other.debug_type()
            ),
            0,
        ))),
    }
}

/// `isset($array[$key])`: the entry when it is set and not `null`.
fn isset<'a>(array: &'a PhpArray, key: &str) -> Option<&'a Value> {
    array
        .get(&Key::from(key))
        .filter(|v| !matches!(v, Value::Null))
}

/// `loadClassMetadataFromYaml($metadata, $classDescription)`.
fn load_class_metadata_from_yaml(
    loader: &AbstractLoader,
    metadata: &mut ClassMetadata,
    class_description: &Value,
) -> Result<(), Error> {
    let Value::Array(class_description) = class_description else {
        return Err(Error::php(Thrown::new(
            "TypeError",
            format!(
                "Symfony\\Component\\Validator\\Mapping\\Loader\\YamlFileLoader::loadClassMetadataFromYaml(): Argument #2 ($classDescription) must be of type array, {} given",
                class_description.debug_type()
            ),
            0,
        )));
    };

    if let Some(provider) = isset(class_description, "group_sequence_provider") {
        if let Value::String(provider) = provider {
            metadata.set_group_provider(Some(provider.to_string_lossy().into_owned()));
        }
        metadata.set_group_sequence_provider(provider.is_truthy())?;
    }

    if let Some(group_sequence) = isset(class_description, "group_sequence") {
        // a mapping with a "groups" key carries options on top of the sequence itself
        let (groups, cascade_current_group) = match group_sequence {
            Value::Array(options) if !options.is_list() => (
                isset(options, "groups").cloned().unwrap_or_default(),
                isset(options, "cascade_current_group").is_some_and(Value::is_truthy),
            ),
            other => (other.clone(), false),
        };
        let sequence = GroupSequence::from_value(&groups).ok_or_else(|| {
            Error::php(Thrown::new(
                "TypeError",
                format!(
                    "Symfony\\Component\\Validator\\Mapping\\ClassMetadata::setGroupSequence(): Argument #1 ($groupSequence) must be of type Symfony\\Component\\Validator\\Constraints\\GroupSequence|array, {} given",
                    group_sequence.debug_type()
                ),
                0,
            ))
        })?;
        metadata.set_group_sequence(sequence.with_cascade_current_group(cascade_current_group))?;
    }

    if let Some(Value::Array(constraints)) = isset(class_description, "constraints") {
        for (_, constraint) in parse_nodes(loader, constraints)?.iter() {
            metadata.add_constraint(constraint_argument(constraint, "addConstraint")?)?;
        }
    }

    for (key, method) in [
        ("properties", "addPropertyConstraint"),
        ("getters", "addGetterConstraint"),
    ] {
        let Some(Value::Array(members)) = isset(class_description, key) else {
            continue;
        };
        for (member, constraints) in members.iter() {
            let constraints = match constraints {
                Value::Null => continue,
                Value::Array(constraints) => constraints,
                other => {
                    return Err(Error::php(Thrown::new(
                        "TypeError",
                        format!(
                            "Symfony\\Component\\Validator\\Mapping\\Loader\\YamlFileLoader::parseNodes(): Argument #1 ($nodes) must be of type array, {} given",
                            other.debug_type()
                        ),
                        0,
                    )));
                }
            };
            let member = String::from_utf8_lossy(&member.bytes()).into_owned();
            for (_, constraint) in parse_nodes(loader, constraints)?.iter() {
                let constraint = constraint_argument(constraint, method)?;
                if key == "properties" {
                    metadata.add_property_constraint(&member, constraint)?;
                } else {
                    metadata.add_getter_constraint(&member, constraint)?;
                }
            }
        }
    }

    Ok(())
}

impl LoaderInterface for YamlFileLoader {
    fn mapped_classes(&self) -> Option<Result<Vec<String>, Error>> {
        Some(self.get_mapped_classes())
    }

    fn load_class_metadata(&self, metadata: &mut ClassMetadata) -> Result<bool, Error> {
        self.with_loaded(|loaded| {
            let class_name = metadata.get_class_name().to_owned();
            match isset(&loaded.classes, &class_name) {
                Some(class_description) => {
                    let class_description = class_description.clone();
                    load_class_metadata_from_yaml(&loaded.loader, metadata, &class_description)?;
                    Ok(true)
                }
                None => Ok(false),
            }
        })
    }
}
