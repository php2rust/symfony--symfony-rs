//! `mergeIndistinguishableTypes()` of the stream reader and writer
//! generators: the parts of a union that share the same runtime check
//! cannot be told apart, so they are merged into one.
//!
//! Upstream: symfony/json-streamer Read/StreamReaderGenerator.php Write/StreamWriterGenerator.php

use symfony_type_info::ty::{CollectionType, GenericType, IsList};
use symfony_type_info::{Identifier, Type, TypeIdentifier};

use crate::Result;

/// Which generator merges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// Lists are told apart from the other arrays, so they are not merged
    /// with them; a type that names `object` stays alone, as it would
    /// replace the class names, which are needed to read objects.
    Read,
    /// A merged collection is a list only when all the merged ones are.
    Write,
}

/// Types that share a runtime check.
struct Group<'a> {
    key: Option<String>,
    types: Vec<&'a Type>,
}

/// `$type instanceof CollectionType`.
const fn as_collection(ty: &Type) -> Option<&CollectionType> {
    match ty {
        Type::Collection(collection) => Some(collection),
        Type::ArrayShape(shape) => Some(shape.as_collection()),
        _ => None,
    }
}

/// The generic type of a type, or of the collection it is.
fn generic_type(ty: &Type) -> Option<&GenericType> {
    match as_collection(ty).map_or(ty, CollectionType::get_wrapped_type) {
        Type::Generic(generic) => Some(generic),
        _ => None,
    }
}

fn is_builtin_object(ty: &Type) -> bool {
    matches!(ty, Type::Builtin(b) if b.get_type_identifier() == TypeIdentifier::Object)
}

/// `$groupKey`, or `None` for a type that stays alone.
fn group_key(ty: &Type, purpose: Purpose) -> Option<String> {
    let generic = generic_type(ty)?;
    let variable_types = generic.get_variable_types();
    if purpose == Purpose::Read
        && variable_types
            .iter()
            .any(|t| t.is_satisfied_by(&is_builtin_object))
    {
        return None;
    }
    let mut key = format!("{}<{}", generic.get_wrapped_type(), variable_types.len());
    if let Some(collection) = as_collection(ty) {
        key.push(' ');
        key.push_str(&collection.get_collection_key_type().to_string());
        if purpose == Purpose::Read && collection.is_list() {
            key.push_str(" list");
        }
    }
    Some(key)
}

/// The one type that replaces the types of a group.
fn merged(types: &[&Type]) -> Result<Type> {
    let generics: Vec<&GenericType> = types.iter().filter_map(|t| generic_type(t)).collect();
    let empty = [
        Identifier::from(TypeIdentifier::Never),
        Identifier::from(TypeIdentifier::Void),
    ];
    let variable_types = (0..generics[0].get_variable_types().len())
        .map(|i| {
            let parts: Vec<Type> = generics
                .iter()
                .map(|generic| &generic.get_variable_types()[i])
                // "never" and "void" cannot be part of a union
                .map(|t| {
                    if t.is_identified_by(&empty) {
                        Type::null()
                    } else {
                        t.clone()
                    }
                })
                .collect();
            CollectionType::merge_collection_value_types(&parts)
        })
        .collect::<std::result::Result<_, _>>()?;
    let generic = Type::generic(generics[0].get_wrapped_type().clone(), variable_types)?;
    let lists: Vec<bool> = types
        .iter()
        .filter_map(|t| as_collection(t))
        .map(CollectionType::is_list)
        .collect();
    if lists.is_empty() {
        return Ok(generic);
    }
    let is_list = IsList::from(lists.iter().all(|is_list| *is_list));
    Ok(Type::Collection(CollectionType::new(generic, is_list)?))
}

/// `mergeIndistinguishableTypes($types)`: the union of the merged types, or
/// `None` when no type is merged.
///
/// # Errors
///
/// The exceptions of the type classes.
pub(crate) fn merge(types: &[Type], purpose: Purpose) -> Result<Option<Type>> {
    let mut groups: Vec<Group<'_>> = Vec::new();
    for ty in types {
        let key = group_key(ty, purpose);
        match groups.iter_mut().find(|g| key.is_some() && g.key == key) {
            Some(group) => group.types.push(ty),
            None => groups.push(Group {
                key,
                types: vec![ty],
            }),
        }
    }
    if groups.len() == types.len() {
        return Ok(None);
    }
    let mut merged_types = groups
        .iter()
        .map(|group| match group.types.as_slice() {
            [ty] => Ok((*ty).clone()),
            types => merged(types),
        })
        .collect::<Result<Vec<Type>>>()?;
    if merged_types.len() == 1 {
        return Ok(merged_types.pop());
    }
    Ok(Some(Type::union(merged_types)?))
}
