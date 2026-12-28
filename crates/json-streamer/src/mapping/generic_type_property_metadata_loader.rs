//! Port of symfony/json-streamer Mapping/GenericTypePropertyMetadataLoader.php.
//!
//! The variable types of a generic class are given to its templates; the
//! templates of a parent class get the types that the class gives them in
//! its `@extends` tags.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Mapping/GenericTypePropertyMetadataLoader.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_type_info::type_context_factory::TypeContextFactory;
use symfony_type_info::{Type, class_table};

use crate::mapping::{Context, Metadata, PropertyMetadataLoaderInterface};
use crate::{Error, Result};

/// Template names to their variable types, in order.
type VariableTypes = Vec<(String, Type)>;

/// Replaces the template types of the decorated loader's properties with
/// the variable types the generic type gives.
pub struct GenericTypePropertyMetadataLoader {
    decorated: Arc<dyn PropertyMetadataLoaderInterface>,
    type_context_factory: Arc<TypeContextFactory>,
}

impl GenericTypePropertyMetadataLoader {
    /// `new GenericTypePropertyMetadataLoader($decorated,
    /// $typeContextFactory)`.
    pub fn new(
        decorated: Arc<dyn PropertyMetadataLoaderInterface>,
        type_context_factory: Arc<TypeContextFactory>,
    ) -> Self {
        Self {
            decorated,
            type_context_factory,
        }
    }

    /// `getClassVariableTypes($className, $type)`.
    fn class_variable_types(&self, class_name: &str, ty: &Type) -> Result<VariableTypes> {
        let Some(class_type) = find_type_with_class_name(class_name, ty) else {
            return Ok(Vec::new());
        };
        let variable_types: &[Type] = match &class_type {
            Type::Generic(generic) => generic.get_variable_types(),
            _ => &[],
        };
        let context = self
            .type_context_factory
            .create_from_class_name(class_name, None)?;
        let templates = &context.templates;
        if templates.len() != variable_types.len() {
            return Err(Error::invalid_argument(format!(
                "Given {} variable types in \"{class_name}\", but {} templates are defined in \"{class_name}\".",
                variable_types.len(),
                templates.len()
            )));
        }
        Ok(templates
            .iter()
            .zip(variable_types)
            .map(|((template, _), ty)| (template.clone(), ty.clone()))
            .collect())
    }

    /// The decorated loader's metadata with the variable types.
    fn resolve_generic_types(
        &self,
        class_name: &str,
        result: Metadata,
        context: &Context,
    ) -> Result<Metadata> {
        let variable_types = self.class_variable_types(class_name, &context.original_type)?;
        let mut out = Metadata::default();
        for (key, metadata) in result {
            let declaring_class_name = metadata.name().and_then(|name| {
                class_table::get(class_name)
                    .and_then(|e| e.info.get_property(name).map(|p| p.class.clone()))
            });
            let ty = match declaring_class_name {
                Some(declaring) if declaring != class_name => {
                    let context = self
                        .type_context_factory
                        .create_from_class_name(class_name, Some(&declaring))?;
                    let ty = replace_variable_types(
                        metadata.get_type(),
                        &context.inherited_template_types,
                    )?;
                    replace_variable_types(&ty, &variable_types)?
                }
                _ => replace_variable_types(metadata.get_type(), &variable_types)?,
            };
            out.set(key, metadata.with_type(ty));
        }
        Ok(out)
    }
}

impl PropertyMetadataLoaderInterface for GenericTypePropertyMetadataLoader {
    fn load(&self, class_name: &str, options: &PhpArray, context: &Context) -> Result<Metadata> {
        let result = self.decorated.load(class_name, options, context)?;
        self.resolve_generic_types(class_name, result, context)
            .map_err(|error| {
                error.cannot_resolve(&format!("the generic types of \"{class_name}\""))
            })
    }
}

/// `$findTypeWithClassName($className, $type)`: the type (a generic or a
/// wrapping type) whose wrapped type is the class's object type.
fn find_type_with_class_name(class_name: &str, ty: &Type) -> Option<Type> {
    if let Some(types) = ty.get_types() {
        return types
            .iter()
            .find_map(|t| find_type_with_class_name(class_name, t));
    }
    let mut ty = ty;
    while let Some(wrapped) = ty.get_wrapped_type() {
        let base = ty;
        ty = wrapped;
        if ty.is_object_type() && ty.get_class_name() == Some(class_name) {
            return Some(base.clone());
        }
        if let Type::Generic(generic) = base
            && let Some(found) = generic
                .get_variable_types()
                .iter()
                .find_map(|t| find_type_with_class_name(class_name, t))
        {
            return Some(found);
        }
    }
    None
}

/// `replaceVariableTypes($type, $variableTypes)`.
fn replace_variable_types(ty: &Type, variable_types: &VariableTypes) -> Result<Type> {
    Ok(ty.map(&mut |ty| match &ty {
        Type::Template(template) => variable_types
            .iter()
            .find(|(name, _)| name == template.get_name())
            .map_or_else(|| ty.clone(), |(_, variable_type)| variable_type.clone()),
        _ => ty,
    })?)
}
