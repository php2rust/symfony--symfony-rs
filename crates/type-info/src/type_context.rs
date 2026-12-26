//! Port of Symfony\Component\TypeInfo\TypeContext\TypeContext.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info TypeContext/TypeContext.php

use crate::{Exception, Type, class_table};

/// Type resolving context: the declaring, called and parent classes,
/// templates and type aliases, and the namespace and uses that class
/// names are normalized with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeContext {
    pub called_class_name: String,
    pub declaring_class_name: String,
    pub namespace: Option<String>,
    /// Alias to class name, in file order.
    pub uses: Vec<(String, String)>,
    pub templates: Vec<(String, Type)>,
    pub type_aliases: Vec<(String, Type)>,
    /// The types that the called class gives to the templates of the
    /// declaring class through `@extends`, `@implements` and `@use` tags.
    pub inherited_template_types: Vec<(String, Type)>,
}

impl TypeContext {
    /// `new TypeContext($calledClassName, $declaringClassName)`.
    pub fn new(called_class_name: &str, declaring_class_name: &str) -> Self {
        Self {
            called_class_name: called_class_name.to_owned(),
            declaring_class_name: declaring_class_name.to_owned(),
            namespace: None,
            uses: Vec::new(),
            templates: Vec::new(),
            type_aliases: Vec::new(),
            inherited_template_types: Vec::new(),
        }
    }

    fn use_of(&self, alias: &str) -> Option<&str> {
        self.uses
            .iter()
            .find(|(a, _)| a == alias)
            .map(|(_, class)| class.as_str())
    }

    /// The template named `name`.
    pub fn template(&self, name: &str) -> Option<&Type> {
        self.templates
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, t)| t)
    }

    /// The type that the called class gives to the template named `name` of
    /// the declaring class.
    pub fn inherited_template_type(&self, name: &str) -> Option<&Type> {
        self.inherited_template_types
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, t)| t)
    }

    /// The type alias named `name`.
    pub fn type_alias(&self, name: &str) -> Option<&Type> {
        self.type_aliases
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, t)| t)
    }

    /// `normalize($name)`: the class name according to the namespace and
    /// uses.
    pub fn normalize(&self, name: &str) -> String {
        if let Some(name) = name.strip_prefix('\\') {
            return name.trim_start_matches('\\').to_owned();
        }
        let mut parts = name.split('\\');
        let first = parts.next().unwrap_or_default();
        if let Some(class) = self.use_of(first) {
            let rest: Vec<&str> = parts.collect();
            if rest.is_empty() {
                return class.to_owned();
            }
            return format!("{class}\\{}", rest.join("\\"));
        }
        match self.namespace.as_deref() {
            Some(namespace) if !namespace.is_empty() => format!("{namespace}\\{name}"),
            _ => name.to_owned(),
        }
    }

    /// `getDeclaringClass()`.
    pub fn get_declaring_class(&self) -> &str {
        &self.declaring_class_name
    }

    /// `getCalledClass()`.
    pub fn get_called_class(&self) -> &str {
        &self.called_class_name
    }

    /// `getParentClass()`: the declaring class's parent, as it is named
    /// when it exists, else normalized.
    pub fn get_parent_class(&self) -> Result<String, Exception> {
        let declaring_class_name = self.get_declaring_class();
        let Some(parent_class) = class_table::get_parent_class(declaring_class_name) else {
            return Err(Exception::Logic(format!(
                "\"{declaring_class_name}\" do not extend any class."
            )));
        };
        if class_table::exists(&parent_class) {
            return Ok(parent_class);
        }
        let prefix = format!("{}\\", self.namespace.as_deref().unwrap_or_default());
        Ok(self.normalize(&parent_class.replace(&prefix, "")))
    }
}
