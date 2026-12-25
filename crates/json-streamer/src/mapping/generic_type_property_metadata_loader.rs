//! Port of symfony/json-streamer Mapping/GenericTypePropertyMetadataLoader.php.
//!
//! The variable types of a generic class are given to its templates, and
//! to the templates of its parents through their `@extends` and
//! `@implements` tags.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Mapping/GenericTypePropertyMetadataLoader.php

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

use php_value::PhpArray;
use phpdoc_parser::ParserConfig;
use phpdoc_parser::ast::php_doc::PhpDocTagValueNode;
use phpdoc_parser::lexer::Lexer;
use phpdoc_parser::parser::{ConstExprParser, PhpDocParser, TokenIterator, TypeParser};
use symfony_type_info::ty::{ArrayShapeType, CollectionType, ShapeItem};
use symfony_type_info::type_context_factory::TypeContextFactory;
use symfony_type_info::type_resolver::StringTypeResolver;
use symfony_type_info::{Type, TypeIdentifier, class_table};

use crate::mapping::{Context, Metadata, PropertyMetadataLoaderInterface, reflection_error};
use crate::{Error, Result};

/// Template names to their variable types, in order.
type VariableTypes = Vec<(String, Type)>;

/// Class names to the variable types of their templates, in order.
type ClassVariableTypes = Vec<(String, VariableTypes)>;

/// Replaces the template types of the decorated loader's properties with
/// the variable types the generic type gives.
pub struct GenericTypePropertyMetadataLoader {
    decorated: Arc<dyn PropertyMetadataLoaderInterface>,
    type_context_factory: Arc<TypeContextFactory>,
    string_type_resolver: StringTypeResolver,
    /// `$inheritedClassVariableTypes`.
    inherited_class_variable_types: Mutex<HashMap<String, ClassVariableTypes>>,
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
            string_type_resolver: StringTypeResolver::default(),
            inherited_class_variable_types: Mutex::new(HashMap::new()),
        }
    }

    /// `getClassVariableTypes($className, $type)`.
    fn class_variable_types(&self, class_name: &str, ty: &Type) -> Result<ClassVariableTypes> {
        let Some(class_type) = find_type_with_class_name(class_name, ty) else {
            let cached = self
                .inherited_class_variable_types
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get(class_name)
                .cloned();
            if let Some(cached) = cached {
                return Ok(cached);
            }
            let mut resolved =
                self.resolve_parent_class_variable_types(&class_name_of(class_name)?, Vec::new())?;
            resolved.retain(|(_, types)| !types.is_empty());
            self.inherited_class_variable_types
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(class_name.to_owned(), resolved.clone());
            return Ok(resolved);
        };
        let variable_types: &[Type] = match &class_type {
            Type::Generic(generic) => generic.get_variable_types(),
            _ => &[],
        };
        let templates = self
            .type_context_factory
            .create_from_class_name(class_name, None)?
            .templates
            .clone();
        if templates.len() != variable_types.len() {
            return Err(Error::invalid_argument(format!(
                "Given {} variable types in \"{class_name}\", but {} templates are defined in \"{class_name}\".",
                variable_types.len(),
                templates.len()
            )));
        }
        let class_variable_types: VariableTypes = templates
            .iter()
            .zip(variable_types)
            .map(|((template, _), ty)| (template.clone(), ty.clone()))
            .collect();
        if class_variable_types.is_empty() {
            return Ok(Vec::new());
        }
        self.resolve_parent_class_variable_types(&class_name_of(class_name)?, class_variable_types)
    }

    /// `resolveParentClassVariableTypes($className, $variableTypes)`.
    fn resolve_parent_class_variable_types(
        &self,
        class_name: &str,
        variable_types: VariableTypes,
    ) -> Result<ClassVariableTypes> {
        let mut class_variable_types: ClassVariableTypes =
            vec![(class_name.to_owned(), variable_types)];
        let mut class_names = VecDeque::from([class_name.to_owned()]);
        while let Some(class_name) = class_names.pop_front() {
            let own = lookup(&class_variable_types, &class_name)
                .cloned()
                .unwrap_or_default();
            for (parent_class_name, parent_variable_types) in
                self.parent_variable_types(&class_name)?
            {
                if lookup(&class_variable_types, &parent_class_name).is_some() {
                    continue;
                }
                class_names.push_back(parent_class_name.clone());
                let templates = self
                    .type_context_factory
                    .create_from_class_name(&parent_class_name, None)?
                    .templates
                    .clone();
                let mut types = Vec::new();
                for (i, (template, _)) in templates.iter().enumerate() {
                    if let Some(ty) = parent_variable_types.get(i) {
                        set(&mut types, template, replace_variable_types(ty, &own)?);
                    }
                }
                class_variable_types.push((parent_class_name, types));
            }
            if let Some(parent_class_name) = class_table::get_parent_class(&class_name)
                && lookup(&class_variable_types, &parent_class_name).is_none()
            {
                let own = lookup(&class_variable_types, &class_name)
                    .cloned()
                    .unwrap_or_default();
                class_variable_types.push((parent_class_name.clone(), own));
                class_names.push_back(parent_class_name);
            }
        }
        Ok(class_variable_types)
    }

    /// `getParentVariableTypes($className)`: the variable types a class
    /// gives its parents in its `@extends` and `@implements` tags.
    fn parent_variable_types(&self, class_name: &str) -> Result<Vec<(String, Vec<Type>)>> {
        let Some(doc_comment) = class_table::get(class_name)
            .and_then(|e| e.source.doc_comment.clone())
            .filter(|d| !d.is_empty())
        else {
            return Ok(Vec::new());
        };
        if !doc_comment.contains("extends") && !doc_comment.contains("implements") {
            return Ok(Vec::new());
        }
        let config = ParserConfig::default();
        let const_expr_parser = ConstExprParser::new(config);
        let parser = PhpDocParser::new(
            config,
            TypeParser::new(config, const_expr_parser.clone()),
            const_expr_parser,
        );
        let mut tokens = TokenIterator::new(Lexer::new(config).tokenize(&doc_comment), 0);
        let Ok(node) = parser.parse(&mut tokens) else {
            return Ok(Vec::new());
        };
        let type_context = self
            .type_context_factory
            .create_from_class_name(class_name, None)?;
        let mut parent_variable_types: Vec<(String, Vec<Type>)> = Vec::new();
        for tag in node.get_tags() {
            let type_string = match &tag.value {
                PhpDocTagValueNode::Extends(value) => value.r#type.to_string(),
                PhpDocTagValueNode::Implements(value) => value.r#type.to_string(),
                _ => continue,
            };
            let Ok(mut ty) = self
                .string_type_resolver
                .resolve_string(&type_string, Some(&type_context))
            else {
                continue;
            };
            if let Type::Collection(collection) = &ty {
                ty = collection.get_wrapped_type().clone();
            }
            if let Type::Generic(generic) = &ty
                && let Some(parent_class) = generic.get_wrapped_type().get_class_name()
                && generic.get_wrapped_type().is_object_type()
                && class_table::is_subclass_of(class_name, parent_class)
            {
                let parent_name = class_name_of(parent_class)?;
                if !parent_variable_types.iter().any(|(n, _)| *n == parent_name) {
                    parent_variable_types
                        .push((parent_name, generic.get_variable_types().to_vec()));
                }
            }
        }
        Ok(parent_variable_types)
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

impl GenericTypePropertyMetadataLoader {
    /// The decorated loader's metadata with the variable types.
    fn resolve_generic_types(
        &self,
        class_name: &str,
        result: Metadata,
        context: &Context,
    ) -> Result<Metadata> {
        let class_variable_types = self.class_variable_types(class_name, &context.original_type)?;
        let mut out = Metadata::default();
        for (key, metadata) in result {
            let mut variable_types = &Vec::new();
            if !class_variable_types.is_empty() {
                let declaring_class_name = metadata
                    .name()
                    .and_then(|name| {
                        class_table::get(class_name)
                            .and_then(|e| e.info.get_property(name).map(|p| p.class.clone()))
                    })
                    .map_or_else(|| class_name_of(class_name), Ok)?;
                if let Some(types) = lookup(&class_variable_types, &declaring_class_name) {
                    variable_types = types;
                }
            }
            let ty = replace_variable_types(metadata.get_type(), variable_types)?;
            out.set(key, metadata.with_type(ty));
        }
        Ok(out)
    }
}

/// `(new \ReflectionClass($className))->name`.
fn class_name_of(class_name: &str) -> Result<String> {
    class_table::get(class_name)
        .map(|e| e.info.name.clone())
        .ok_or_else(|| reflection_error(format!("Class \"{class_name}\" does not exist")))
}

fn lookup<'a, T>(map: &'a [(String, T)], key: &str) -> Option<&'a T> {
    map.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn set<T>(map: &mut Vec<(String, T)>, key: &str, value: T) {
    match map.iter_mut().find(|(k, _)| k == key) {
        Some(entry) => entry.1 = value,
        None => map.push((key.to_owned(), value)),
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
    if let Some(replaced) = lookup(variable_types, &ty.to_string()) {
        return Ok(replaced.clone());
    }
    let map = |types: &[Type]| -> Result<Vec<Type>> {
        types
            .iter()
            .map(|t| replace_variable_types(t, variable_types))
            .collect()
    };
    let shape =
        |shape: &[(php_value::Key, ShapeItem)]| -> Result<Vec<(php_value::Key, ShapeItem)>> {
            shape
                .iter()
                .map(|(k, item)| {
                    Ok((
                        k.clone(),
                        ShapeItem::new(
                            replace_variable_types(&item.ty, variable_types)?,
                            item.optional,
                        ),
                    ))
                })
                .collect()
        };
    Ok(match ty {
        Type::Union(_) | Type::Nullable(_) => {
            let mut types: Vec<Type> = Vec::new();
            for t in ty.get_types().unwrap_or_default() {
                let t = replace_variable_types(t, variable_types)?;
                if matches!(&t, Type::Builtin(b) if b.get_type_identifier() == TypeIdentifier::Mixed)
                {
                    return Ok(t);
                }
                let members = t
                    .get_types()
                    .filter(|_| matches!(t, Type::Union(_) | Type::Nullable(_)));
                for member in members.map_or_else(|| vec![t.clone()], <[Type]>::to_vec) {
                    if !types.contains(&member) {
                        types.push(member);
                    }
                }
            }
            if types.len() == 1 {
                types.remove(0)
            } else {
                Type::union(types)?
            }
        }
        Type::Intersection(t) => Type::intersection(map(t.get_types())?)?,
        Type::ArrayShape(t) => Type::ArrayShape(ArrayShapeType::new(
            shape(t.get_shape())?,
            t.get_extra_key_type()
                .map(|k| replace_variable_types(k, variable_types))
                .transpose()?,
            t.get_extra_value_type()
                .map(|v| replace_variable_types(v, variable_types))
                .transpose()?,
        )?),
        Type::Collection(t) => Type::Collection(CollectionType::new(
            replace_variable_types(t.get_wrapped_type(), variable_types)?,
            t.is_list().into(),
        )?),
        Type::Generic(t) => Type::generic(
            replace_variable_types(t.get_wrapped_type(), variable_types)?,
            map(t.get_variable_types())?,
        )?,
        Type::ObjectShape(t) => Type::object_shape(shape(t.get_shape())?),
        other => other.clone(),
    })
}
