//! Port of
//! Symfony\Component\JsonSchema\DefinitionPolicy\ShortNameDefinitionPolicy.php:
//! names definitions after the class short name (or the configured prefix
//! for the root definition), suffixed by generic arguments, groups,
//! attributes, ignored attributes, extra attributes, validation groups,
//! format and direction.
//!
//! In a document, a name is owned by the first class claiming it: another
//! class asking for the same name gets one built from more namespace
//! segments instead.
//!
//! Generic names retain their choices when generation fails, just as
//! class-prefix ownership does. Otherwise, a name only depends on the type
//! and the configuration. The rare shapes that still read alike
//! (attributes `["first_name"]` and `["first", "name"]`) make the generator
//! throw, as they need a custom policy.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema DefinitionPolicy/ShortNameDefinitionPolicy.php

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, ops, serialize};
use sha2::{Digest, Sha256};
use symfony_type_info::Type;

use crate::array::{key_text, strings};
use crate::definition_policy::DefinitionPolicyInterface;
use crate::schema_document::{Identity, class_name};
use crate::{Configuration, DefinitionParent, Result, SchemaDocument};

const GLUE: &str = ".";

/// The names given in a document.
#[derive(Debug, Default)]
struct Names {
    /// Definition name prefix => class that claimed it first, so two
    /// classes sharing a short name (App\Input\Book, App\Output\Book)
    /// never end up under the same definition.
    owners: HashMap<String, String>,
    /// Generic name => identity of the type that has it.
    generic_owners: HashMap<String, String>,
    /// Type identity, prefix and suffix => generic name.
    generic: HashMap<(String, String, String), String>,
}

/// `ShortNameDefinitionPolicy`.
#[derive(Debug, Default)]
pub struct ShortNameDefinitionPolicy {
    /// The names by document (`\WeakMap`).
    documents: Mutex<Vec<(Weak<Identity>, Names)>>,
}

/// `hash('sha256', $data)`.
fn sha256(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .fold(String::with_capacity(64), |mut hash, byte| {
            // Writing to a string does not fail.
            let _ = write!(hash, "{byte:02x}");
            hash
        })
}

/// `preg_replace('/[^a-zA-Z0-9.\-_]/', '.', $name)`, byte by byte.
fn sanitize(name: &str) -> String {
    name.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'-' | b'_' => char::from(byte),
            _ => '.',
        })
        .collect()
}

/// `attributesToString($attributes)`.
fn attributes_to_string(attributes: &PhpArray) -> Result<String> {
    let mut parts = Vec::new();

    for (key, value) in attributes {
        if let Value::Array(value) = value {
            for child in attributes_to_string(value)?.split('_') {
                parts.push(format!("{}{GLUE}{child}", key_text(key)));
            }
        } else if matches!(key, Key::Str(_)) {
            parts.push(key_text(key));
        } else {
            parts.push(ops::to_string(value)?.to_string_lossy().into_owned());
        }
    }

    Ok(parts.join("_"))
}

/// The part of a name that tells the configuration, with its dash.
fn suffix(config: &Configuration) -> Result<String> {
    if let Some(definition_name) = &config.definition_name {
        return Ok(if definition_name.is_empty() {
            String::new()
        } else {
            format!("-{definition_name}")
        });
    }

    let mut parts = Vec::new();

    if !config.groups.is_empty() {
        parts.push(config.groups.join("_"));
    }

    if let Some(attributes) = config.attributes.as_ref().filter(|a| !a.is_empty()) {
        parts.push(attributes_to_string(attributes)?);
    }

    if !config.ignored_attributes.is_empty() {
        parts.push(format!(
            "ignored{GLUE}{}",
            config.ignored_attributes.join("_")
        ));
    }

    if !config.allow_extra_attributes {
        parts.push("closed".to_owned());
    }

    if let Some(validation_groups) = config.get_validation_group_names() {
        let groups = if validation_groups.is_empty() {
            "none".to_owned()
        } else {
            validation_groups.join("_")
        };
        parts.push(format!("validation{GLUE}{groups}"));
    }

    if let Some(format) = &config.format {
        parts.push(format!("format{GLUE}{format}"));
    }

    if let Some(direction) = config.direction {
        parts.push(direction.name().to_ascii_lowercase());
    }

    Ok(if parts.is_empty() {
        String::new()
    } else {
        format!("-{}", parts.join("_"))
    })
}

impl Names {
    /// `claim($name, $class, $document)`: whether the class has the name.
    fn claim(&mut self, name: &str, class: &str) -> bool {
        self.owners
            .entry(name.to_owned())
            .or_insert_with(|| class.to_owned())
            == class
    }

    /// `claimShortName($class, $document)`.
    fn claim_short_name(&mut self, class: &str) -> String {
        short_names(class)
            .find(|name| self.claim(name, class))
            .unwrap_or_else(|| class.replace('\\', GLUE))
    }

    /// `previewShortName($class, $document)`.
    fn preview_short_name(&self, class: &str) -> String {
        short_names(class)
            .find(|name| self.owners.get(name).is_none_or(|owner| owner == class))
            .unwrap_or_else(|| class.replace('\\', GLUE))
    }

    /// `genericName($type, $prefix, $suffix, $document)`.
    fn generic_name(
        &mut self,
        ty: &Type,
        arguments: &[Type],
        prefix: &str,
        suffix: &str,
    ) -> String {
        let identity = sha256(ty.to_string().as_bytes());
        let context = (identity.clone(), prefix.to_owned(), suffix.to_owned());
        if let Some(name) = self.generic.get(&context) {
            return name.clone();
        }

        let labels: Option<Vec<String>> =
            arguments.iter().map(|a| self.argument_label(a)).collect();
        let label = labels
            .map(|labels| labels.join(GLUE))
            .filter(|label| label.len() <= 128)
            .unwrap_or_else(|| {
                let keys = strings(arguments.iter().map(ToString::to_string));
                let digest = sha256(serialize::serialize(&keys.into()).as_bytes());
                format!("generic.{}", &digest[..16])
            });

        let candidate = sanitize(&format!("{prefix}-of.{label}{suffix}"));
        let taken = |name: &String| {
            self.generic_owners
                .get(name)
                .is_some_and(|owner| *owner != identity)
        };
        let mut name = candidate.clone();
        if taken(&name) {
            name = format!("{candidate}.{}", &identity[..16]);
            if taken(&name) {
                name = format!("{candidate}.{identity}");
            }
        }
        self.generic_owners.insert(name.clone(), identity);
        self.generic.insert(context, name.clone());

        name
    }

    /// `argumentLabel($type, $document)`.
    fn argument_label(&self, ty: &Type) -> Option<String> {
        let (mut label, arguments) = match ty {
            Type::Builtin(builtin) => return Some(builtin.get_type_identifier().to_string()),
            Type::Object(_) | Type::Enum(_) | Type::BackedEnum(_) => {
                return Some(self.preview_short_name(class_name(ty)));
            }
            Type::Collection(collection) if collection.is_list() => (
                "list".to_owned(),
                vec![collection.get_collection_value_type()],
            ),
            Type::Generic(generic) => (
                self.argument_label(generic.get_wrapped_type())?,
                generic.get_variable_types().to_vec(),
            ),
            _ => return None,
        };

        for argument in &arguments {
            label.push('_');
            label.push_str(&self.argument_label(argument)?);
            if label.len() > 128 {
                return None;
            }
        }

        Some(label)
    }
}

/// The names for a class, from its short name to all of its segments.
fn short_names(class: &str) -> impl Iterator<Item = String> {
    let segments: Vec<&str> = class.split('\\').collect();
    (0..segments.len())
        .rev()
        .map(move |start| segments[start..].join(GLUE))
}

impl ShortNameDefinitionPolicy {
    /// `new ShortNameDefinitionPolicy()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Runs `work` on the names of the document.
    fn names<T>(&self, document: &SchemaDocument, work: impl FnOnce(&mut Names) -> T) -> T {
        let identity = document.identity();
        let mut documents = self
            .documents
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let position = documents
            .iter()
            .position(|(weak, _)| std::ptr::eq(weak.as_ptr(), Arc::as_ptr(identity)));
        let position = position.unwrap_or_else(|| {
            documents.retain(|(weak, _)| weak.strong_count() > 0);
            documents.push((Arc::downgrade(identity), Names::default()));
            documents.len() - 1
        });
        work(&mut documents[position].1)
    }
}

impl DefinitionPolicyInterface for ShortNameDefinitionPolicy {
    fn name_for(
        &self,
        ty: &Type,
        config: &Configuration,
        document: &SchemaDocument,
        parent: Option<&Arc<DefinitionParent>>,
    ) -> Result<String> {
        let class = class_name(ty);
        let suffix = suffix(config)?;

        Ok(self.names(document, |names| {
            let prefix = config
                .definition_prefix
                .as_ref()
                .filter(|prefix| parent.is_none() && names.claim(prefix, class))
                .cloned()
                .unwrap_or_else(|| names.claim_short_name(class));

            match ty {
                Type::Generic(generic) if !generic.get_variable_types().is_empty() => {
                    names.generic_name(ty, generic.get_variable_types(), &prefix, &suffix)
                }
                _ => sanitize(&format!("{prefix}{suffix}")),
            }
        }))
    }

    fn class(&self) -> &'static str {
        "Symfony\\Component\\JsonSchema\\DefinitionPolicy\\ShortNameDefinitionPolicy"
    }
}
