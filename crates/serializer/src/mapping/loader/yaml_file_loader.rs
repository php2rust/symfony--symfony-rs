//! Port of Symfony\Component\Serializer\Mapping\Loader\YamlFileLoader.php:
//! the mapping of classes in a YAML file.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Mapping/Loader/YamlFileLoader.php

use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_property_access::PropertyPath;
use symfony_yaml::{Flags, Parser};

use crate::exception::Error;
use crate::mapping::loader::LoaderInterface;
use crate::mapping::loader::file_loader::{check_file, stream_is_local};
use crate::mapping::{AttributeMetadata, ClassDiscriminatorMapping, ClassMetadata};
use crate::{Result, php};

/// `YamlFileLoader`.
#[derive(Debug)]
pub struct YamlFileLoader {
    file: String,
    /// `$classes`: class name => mapping, once read.
    classes: Mutex<Option<PhpArray>>,
}

/// `(string) $value` for a scalar.
fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// An array key as a string.
pub(crate) fn key_string(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    }
}

impl YamlFileLoader {
    /// `new YamlFileLoader($file)`.
    ///
    /// # Errors
    ///
    /// `MappingException` when the file does not exist or is not readable.
    pub fn new(file: impl Into<String>) -> Result<Self> {
        let file = file.into();
        check_file(&file)?;
        Ok(Self {
            file,
            classes: Mutex::new(None),
        })
    }

    /// `$this->classes ??= $this->getClassesFromYaml()`.
    fn classes(&self) -> Result<PhpArray> {
        let mut classes = self.classes.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(classes) = &*classes {
            return Ok(classes.clone());
        }
        let read = self.get_classes_from_yaml()?;
        *classes = Some(read.clone());
        Ok(read)
    }

    /// `getMappedClasses()`: the names of the classes mapped in the file.
    ///
    /// # Errors
    ///
    /// What reading the file throws.
    pub fn get_mapped_classes(&self) -> Result<Vec<String>> {
        Ok(self.classes()?.keys().map(key_string).collect())
    }

    /// `getClassesFromYaml()`.
    fn get_classes_from_yaml(&self) -> Result<PhpArray> {
        if !stream_is_local(&self.file) {
            return Err(Error::mapping(format!(
                "This is not a local file \"{}\".",
                self.file
            )));
        }
        let classes = Parser::new()
            .parse_file(&self.file, Flags::PARSE_CONSTANT)
            .map_err(|e| {
                Error::php(Thrown::new(
                    "Symfony\\Component\\Yaml\\Exception\\ParseException",
                    e.get_message().to_string_lossy().as_ref(),
                    0,
                ))
            })?;
        if !classes.is_truthy() {
            return Ok(PhpArray::new());
        }
        match classes {
            Value::Array(classes) => Ok(classes),
            _ => Err(Error::mapping(format!(
                "The file \"{}\" must contain a YAML array.",
                self.file
            ))),
        }
    }

    /// The mapping of one attribute.
    #[expect(clippy::too_many_lines, reason = "upstream's method")]
    fn load_attribute(
        &self,
        class: &str,
        attribute: &str,
        data: &Value,
        metadata: &mut AttributeMetadata,
    ) -> Result<()> {
        let empty = PhpArray::new();
        let data = data.as_array().unwrap_or(&empty);
        let error = |message: &str| {
            Error::mapping(format!(
                "{message} in \"{}\" for the attribute \"{attribute}\" of the class \"{class}\".",
                self.file
            ))
        };

        if let Some(groups) = php::non_null(data, "groups") {
            let Some(groups) = groups.as_array() else {
                return Err(error("The \"groups\" key must be an array of strings"));
            };
            for group in groups.values() {
                let Some(group) = group.as_string() else {
                    return Err(error("Group names must be strings"));
                };
                metadata.add_group(&group.to_string_lossy());
            }
        }

        if let Some(max_depth) = php::non_null(data, "max_depth") {
            let Value::Int(max_depth) = max_depth else {
                return Err(error("The \"max_depth\" value must be an integer"));
            };
            metadata.set_max_depth(Some(*max_depth));
        }

        if let Some(serialized_name) = php::non_null(data, "serialized_name") {
            match serialized_name.as_string() {
                Some(name) if !name.is_empty() => {
                    metadata.set_serialized_name(Some(name.to_string_lossy().into_owned()));
                }
                _ => {
                    return Err(error(
                        "The \"serialized_name\" value must be a non-empty string",
                    ));
                }
            }
        }

        if let Some(serialized_path) = php::non_null(data, "serialized_path") {
            let path = PropertyPath::new(&string(serialized_path)).map_err(|_| {
                error("The \"serialized_path\" value must be a valid property path")
            })?;
            metadata.set_serialized_path(Some(path));
        }

        if let Some(ignore) = php::non_null(data, "ignore") {
            let Value::Bool(ignore) = ignore else {
                return Err(error("The \"ignore\" value must be a boolean"));
            };
            metadata.set_ignore(*ignore);
        }

        if let Some(serialized) = php::non_null(data, "serialized") {
            let Some(serialized) = serialized.as_array() else {
                return Err(error("The \"serialized\" value must be a list"));
            };
            for line in serialized.values() {
                let line = line.as_array().unwrap_or(&empty);
                let groups = match php::non_null(line, "groups") {
                    None => vec!["*".to_owned()],
                    Some(Value::Array(groups)) => groups
                        .values()
                        .map(|group| match group.as_string() {
                            Some(group) if !group.is_empty() => {
                                Ok(group.to_string_lossy().into_owned())
                            }
                            _ => Err(error("Group names must be non-empty strings")),
                        })
                        .collect::<Result<Vec<_>>>()?,
                    Some(_) => return Err(error("The \"groups\" value must be a list")),
                };

                if let Some(name) = php::non_null(line, "name") {
                    match name.as_string() {
                        Some(name) if !name.is_empty() => metadata.set_serialized_name_for_groups(
                            Some(name.to_string_lossy().into_owned()),
                            &groups,
                        ),
                        _ => {
                            return Err(error("The \"name\" value must be a non-empty string"));
                        }
                    }
                }

                if let Some(path) = php::non_null(line, "path") {
                    let path = PropertyPath::new(&string(path))
                        .map_err(|_| error("The \"path\" value must be a valid property path"))?;
                    metadata.set_serialized_path_for_groups(Some(path), &groups);
                }
            }
        }

        if let Some(Value::Array(contexts)) = php::non_null(data, "contexts") {
            for line in contexts.values() {
                let line = line.as_array().unwrap_or(&empty);
                let groups: Vec<String> = php::non_null(line, "groups")
                    .and_then(Value::as_array)
                    .map_or_else(Vec::new, |groups| groups.values().map(string).collect());
                let context = |key: &str| {
                    php::non_null(line, key)
                        .filter(|value| value.is_truthy())
                        .and_then(Value::as_array)
                };
                if let Some(context) = context("context") {
                    metadata.set_normalization_context_for_groups(context, &groups);
                    metadata.set_denormalization_context_for_groups(context, &groups);
                }
                if let Some(context) = context("normalization_context") {
                    metadata.set_normalization_context_for_groups(context, &groups);
                }
                if let Some(context) = context("denormalization_context") {
                    metadata.set_denormalization_context_for_groups(context, &groups);
                }
            }
        }
        Ok(())
    }
}

impl LoaderInterface for YamlFileLoader {
    fn mapped_classes(&self) -> Option<Result<Vec<String>>> {
        Some(self.get_mapped_classes())
    }

    fn load_class_metadata(&self, class_metadata: &mut ClassMetadata) -> Result<bool> {
        let classes = self.classes()?;
        if classes.is_empty() {
            return Ok(false);
        }
        let class = class_metadata.get_name().to_owned();
        let Some(yaml) = classes.get(&Key::from(class.as_str())) else {
            return Ok(false);
        };
        let empty = PhpArray::new();
        let yaml = yaml.as_array().unwrap_or(&empty);

        if let Some(Value::Array(attributes)) = php::non_null(yaml, "attributes") {
            for (attribute, data) in attributes.iter() {
                let attribute = key_string(attribute);
                if class_metadata.attribute(&attribute).is_none() {
                    class_metadata.add_attribute_metadata(AttributeMetadata::new(&attribute));
                }
                if let Some(metadata) = class_metadata.attribute_mut(&attribute) {
                    self.load_attribute(&class, &attribute, data, metadata)?;
                }
            }
        }

        if let Some(map) = php::non_null(yaml, "discriminator_map") {
            let map = map.as_array().unwrap_or(&empty);
            let Some(type_property) = php::non_null(map, "type_property") else {
                return Err(Error::mapping(format!(
                    "The \"type_property\" key must be set for the discriminator map of the class \"{class}\" in \"{}\".",
                    self.file
                )));
            };
            let Some(mapping) = php::non_null(map, "mapping") else {
                return Err(Error::mapping(format!(
                    "The \"mapping\" key must be set for the discriminator map of the class \"{class}\" in \"{}\".",
                    self.file
                )));
            };
            let mapping = mapping.as_array().map_or_else(Vec::new, |mapping| {
                mapping
                    .iter()
                    .map(|(key, value)| (key_string(key), string(value)))
                    .collect()
            });
            class_metadata.set_class_discriminator_mapping(Some(ClassDiscriminatorMapping::new(
                &string(type_property),
                mapping,
                php::non_null(map, "default_type").map(string),
            )));
        }

        Ok(true)
    }
}
