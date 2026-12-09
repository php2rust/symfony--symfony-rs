//! Port of Symfony\Component\TypeInfo\TypeContext\TypeContextFactory.php
//!
//! PHP reads a class's use statements from its file at run time; here
//! [`collect_uses`] reads them at build time and the class table keeps
//! them ([`crate::class_table::ClassSource`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info TypeContext/TypeContextFactory.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use php_value::Thrown;

use crate::reflection::{Function, Subject};
use crate::type_context::TypeContext;
use crate::{Exception, class_table};

/// Creates type contexts from class names and reflection subjects.
#[derive(Debug, Default)]
pub struct TypeContextFactory {
    base_type_context_cache: Mutex<HashMap<(String, String), Arc<TypeContext>>>,
    type_context_cache: Mutex<HashMap<(String, String), Arc<TypeContext>>>,
}

impl TypeContextFactory {
    pub fn new() -> Self {
        Self::default()
    }

    /// `createFromClassName($calledClassName, $declaringClassName)`;
    /// the same context for the same names.
    pub fn create_from_class_name(
        &self,
        called_class_name: &str,
        declaring_class_name: Option<&str>,
    ) -> Result<Arc<TypeContext>, Exception> {
        let declaring_class_name = declaring_class_name.unwrap_or(called_class_name);
        let key = (
            declaring_class_name.to_owned(),
            called_class_name.to_owned(),
        );
        if let Some(cached) = self
            .type_context_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
        {
            return Ok(Arc::clone(cached));
        }
        let context = Arc::new(
            self.create_new_instance_from_class_name(called_class_name, declaring_class_name)?,
        );
        self.type_context_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, Arc::clone(&context));
        Ok(context)
    }

    /// `createFromReflection($reflection)`: the context of the class
    /// that declares the subject; `None` for a function outside a class.
    pub fn create_from_reflection(&self, reflection: &Subject<'_>) -> Option<TypeContext> {
        let class_name: &str = match reflection {
            Subject::Class(class) => &class.name,
            Subject::Property(property) => &property.class,
            Subject::Function(function) | Subject::Parameter { function, .. } => match function {
                Function::Method(method) => &method.class,
                Function::Function { scope_class, .. } => (*scope_class)?,
            },
            _ => return None,
        };
        let class_name = class_table::get(class_name)
            .map_or_else(|| class_name.to_owned(), |e| e.info.name.clone());
        let type_context = self.create_base_type_context(&class_name, &class_name);
        Some(TypeContext::clone(&type_context))
    }

    fn create_new_instance_from_class_name(
        &self,
        called_class_name: &str,
        declaring_class_name: &str,
    ) -> Result<TypeContext, Exception> {
        let called = reflection_class_name(called_class_name)?;
        let declaring = reflection_class_name(declaring_class_name)?;
        let type_context = self.create_base_type_context(&called, &declaring);
        Ok(TypeContext::clone(&type_context))
    }

    fn create_base_type_context(
        &self,
        called_class_name: &str,
        declaring_class_name: &str,
    ) -> Arc<TypeContext> {
        let key = (
            declaring_class_name.to_owned(),
            called_class_name.to_owned(),
        );
        let mut cache = self
            .base_type_context_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Arc::clone(cache.entry(key).or_insert_with(|| {
            Arc::new(TypeContext {
                namespace: Some(namespace_name(declaring_class_name).to_owned()),
                uses: class_uses(declaring_class_name, 0),
                ..TypeContext::new(called_class_name, declaring_class_name)
            })
        }))
    }
}

/// `(new \ReflectionClass($name))->getName()`.
fn reflection_class_name(name: &str) -> Result<String, Exception> {
    class_table::get(name)
        .map(|entry| entry.info.name.clone())
        .ok_or_else(|| {
            Exception::Thrown(Thrown::new(
                "ReflectionException",
                format!("Class \"{name}\" does not exist"),
                -1,
            ))
        })
}

/// `ReflectionClass::getNamespaceName()`, without surrounding `\`.
fn namespace_name(class_name: &str) -> &str {
    class_name
        .rsplit_once('\\')
        .map_or("", |(namespace, _)| namespace.trim_matches('\\'))
}

/// `collectUses()`: the use statements of the class's file, then those
/// of its traits' files (a later alias replaces an earlier one).
fn class_uses(class_name: &str, depth: usize) -> Vec<(String, String)> {
    let Some(entry) = class_table::get(class_name) else {
        return Vec::new();
    };
    if entry.source.file_name.is_none() {
        return Vec::new();
    }
    let mut uses = entry.source.uses.clone();
    // A trait using itself is a broken declaration; PHP cannot load it.
    if depth < 64 {
        for trait_name in &entry.source.traits {
            for (alias, class) in class_uses(trait_name, depth + 1) {
                match uses.iter_mut().find(|(a, _)| *a == alias) {
                    Some(existing) => existing.1 = class,
                    None => uses.push((alias, class)),
                }
            }
        }
    }
    uses
}

/// The use statements of a PHP file, as `collectUses()` reads them line
/// by line: alias to class name, in file order. For a converter, at
/// build time.
pub fn collect_uses(source: &str) -> Vec<(String, String)> {
    let mut uses = Vec::new();
    let mut in_use_section = false;
    let mut in_grouped_use = false;
    let mut group_prefix = String::new();
    for line in file_lines(source) {
        let trimmed = line.trim_matches([' ', '\t']);
        if in_grouped_use {
            parse_grouped_use_members(trimmed, &group_prefix, &mut uses);
            if trimmed.contains('}') {
                in_grouped_use = false;
            }
            continue;
        }
        if line.starts_with("use ") {
            in_use_section = true;
            let body = trimmed.get(4..).unwrap_or_default();
            if let Some(brace) = body.find('{') {
                body[..brace].clone_into(&mut group_prefix);
                in_grouped_use = !body.contains('}');
                let segment = body[brace..].trim_matches([' ', '\t', '\r', '\n', '{', '}', ';']);
                parse_grouped_use_members(segment, &group_prefix, &mut uses);
            } else {
                let (name, alias) = split_as(body.trim_end_matches(';'));
                insert_use(&mut uses, name, alias);
            }
        } else if in_use_section {
            break;
        }
    }
    uses
}

/// `file($fileName, FILE_IGNORE_NEW_LINES | FILE_SKIP_EMPTY_LINES)`:
/// the lines without their `\n` or `\r\n`, empty ones left out (a lone
/// `\r` is no line end).
fn file_lines(source: &str) -> impl Iterator<Item = &str> {
    source
        .split_inclusive('\n')
        .map(|line| match line.strip_suffix('\n') {
            Some(line) => line.strip_suffix('\r').unwrap_or(line),
            None => line,
        })
        .filter(|line| !line.is_empty())
}

/// `preg_split('/\s+as\s+/', $use, 2)`.
fn split_as(text: &str) -> (&str, Option<&str>) {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_whitespace() {
            let start = i;
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if text[j..].starts_with("as") {
                let mut k = j + 2;
                let after_as = k;
                while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                    k += 1;
                }
                if k > after_as {
                    return (&text[..start], Some(&text[k..]));
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    (text, None)
}

fn insert_use(uses: &mut Vec<(String, String)>, name: &str, alias: Option<&str>) {
    let fqcn = name.trim_start_matches('\\');
    let alias = alias.map_or_else(
        || fqcn.rsplit_once('\\').map_or(fqcn, |(_, last)| last),
        |alias| alias,
    );
    match uses.iter_mut().find(|(a, _)| a == alias) {
        Some(existing) => fqcn.clone_into(&mut existing.1),
        None => uses.push((alias.to_owned(), fqcn.to_owned())),
    }
}

fn parse_grouped_use_members(segment: &str, prefix: &str, uses: &mut Vec<(String, String)>) {
    for member in segment.split(',') {
        let member = member.trim_matches([' ', '\t', '\r', '\n', '}', ';']);
        if member.is_empty() {
            continue;
        }
        let (name, alias) = split_as(member);
        insert_use(uses, &format!("{prefix}{name}"), alias);
    }
}
