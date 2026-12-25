//! Port of Symfony\Component\TypeInfo\TypeContext\TypeContextFactory.php
//!
//! PHP reads a class's use statements from its file at run time; here
//! [`collect_uses`] reads them at build time and the class table keeps
//! them ([`crate::class_table::ClassSource`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info TypeContext/TypeContextFactory.php

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php_value::Thrown;
use phpdoc_parser::ParserConfig;
use phpdoc_parser::ast::php_doc::{PhpDocNode, PhpDocTagValueNode};
use phpdoc_parser::lexer::Lexer;
use phpdoc_parser::parser::{ConstExprParser, PhpDocParser, TokenIterator, TypeParser};

use crate::reflection::{Function, Subject};
use crate::type_context::TypeContext;
use crate::type_resolver::StringTypeResolver;
use crate::{Exception, Type, class_table};

/// Creates type contexts from class names and reflection subjects.
#[derive(Debug, Default)]
pub struct TypeContextFactory {
    base_type_context_cache: Mutex<HashMap<(String, String), Arc<TypeContext>>>,
    type_context_cache: Mutex<HashMap<(String, String), Arc<TypeContext>>>,
    collecting_type_aliases: Mutex<HashSet<String>>,
    /// Class name to the aliases that did not resolve.
    unresolvable_type_aliases: Mutex<HashMap<String, HashSet<String>>>,
    string_type_resolver: Option<Arc<StringTypeResolver>>,
    extra_type_aliases: Vec<(String, String)>,
}

impl TypeContextFactory {
    /// `new TypeContextFactory()`: no string resolver, so no templates
    /// and no type aliases.
    pub fn new() -> Self {
        Self::default()
    }

    /// `new TypeContextFactory($stringTypeResolver, $extraTypeAliases)`:
    /// templates and type aliases from doc comments; the extra aliases
    /// (name to type string) come with every class's aliases.
    pub fn with_string_type_resolver(
        string_type_resolver: Arc<StringTypeResolver>,
        extra_type_aliases: Vec<(String, String)>,
    ) -> Self {
        Self {
            string_type_resolver: Some(string_type_resolver),
            extra_type_aliases,
            ..Self::default()
        }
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
    pub fn create_from_reflection(
        &self,
        reflection: &Subject<'_>,
    ) -> Result<Option<TypeContext>, Exception> {
        let class_name: &str = match reflection {
            Subject::Class(class) => &class.name,
            Subject::Property(property) => &property.class,
            Subject::Function(function) | Subject::Parameter { function, .. } => match function {
                Function::Method(method) => &method.class,
                Function::Function { scope_class, .. } => match scope_class {
                    Some(scope_class) => scope_class,
                    None => return Ok(None),
                },
            },
            _ => return Ok(None),
        };
        let class_name = class_table::get(class_name)
            .map_or_else(|| class_name.to_owned(), |e| e.info.name.clone());

        // a trait member is read in the scope of the trait, but "self" and
        // "parent" refer to the class using the trait
        if let Some(trait_name) = declaring_trait(reflection, &class_name) {
            let mut type_context =
                TypeContext::clone(&*self.create_from_class_name(&class_name, Some(&trait_name))?);
            if let Subject::Function(function) | Subject::Parameter { function, .. } = reflection {
                let mut templates = self
                    .collect_templates(function_doc_comment(*function).as_deref(), &type_context)?;
                union_by_key(&mut templates, type_context.templates);
                type_context.templates = templates;
            }
            type_context.declaring_class_name = class_name;
            return Ok(Some(type_context));
        }

        let mut type_context =
            TypeContext::clone(&self.create_base_type_context(&class_name, &class_name));

        let class_doc = class_doc_comment(&class_name);
        let function_doc = match reflection {
            Subject::Function(function) | Subject::Parameter { function, .. } => {
                function_doc_comment(*function)
            }
            _ => None,
        };
        let mut templates = match reflection {
            Subject::Function(_) | Subject::Parameter { .. } => {
                self.collect_templates(function_doc.as_deref(), &type_context)?
            }
            _ => Vec::new(),
        };
        let class_templates = self.collect_templates(class_doc.as_deref(), &type_context)?;
        union_by_key(&mut templates, class_templates);
        type_context.templates = templates;

        type_context.type_aliases =
            self.collect_type_aliases(class_doc.as_deref(), &type_context)?;
        Ok(Some(type_context))
    }

    fn create_new_instance_from_class_name(
        &self,
        called_class_name: &str,
        declaring_class_name: &str,
    ) -> Result<TypeContext, Exception> {
        let called = reflection_class_name(called_class_name)?;
        let declaring = reflection_class_name(declaring_class_name)?;

        let called_class_type_context = self.create_base_type_context(&called, &called);
        let mut type_context =
            TypeContext::clone(&self.create_base_type_context(&called, &declaring));

        let mut templates = self.collect_templates(
            class_doc_comment(&called).as_deref(),
            &called_class_type_context,
        )?;
        let declaring_doc = class_doc_comment(&declaring);
        union_by_key(
            &mut templates,
            self.collect_templates(declaring_doc.as_deref(), &type_context)?,
        );
        type_context.templates = templates;

        type_context.type_aliases =
            self.collect_type_aliases(declaring_doc.as_deref(), &type_context)?;
        Ok(type_context)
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

    /// `collectTemplates()`: `@template`, `@phpstan-template` and
    /// `@psalm-template` tags, name to bound (`mixed` when it has none or
    /// it does not resolve).
    fn collect_templates(
        &self,
        doc_comment: Option<&str>,
        type_context: &TypeContext,
    ) -> Result<Vec<(String, Type)>, Exception> {
        let Some(string_type_resolver) = &self.string_type_resolver else {
            return Ok(Vec::new());
        };
        let Some(doc_node) = doc_comment.and_then(php_doc_node) else {
            return Ok(Vec::new());
        };

        let tags = list_union(&[
            doc_node.get_tags_by_name("@template"),
            doc_node.get_tags_by_name("@phpstan-template"),
            doc_node.get_tags_by_name("@psalm-template"),
        ]);
        let mut templates = Vec::new();
        for tag in tags {
            let PhpDocTagValueNode::Template(value) = &tag.value else {
                continue;
            };
            let mut ty = Type::mixed();
            let type_string = value.bound.as_ref().map(ToString::to_string);
            if let Some(type_string) = type_string.filter(|s| !s.is_empty()) {
                match string_type_resolver.resolve_string(&type_string, Some(type_context)) {
                    Ok(resolved) => ty = resolved,
                    Err(e) if is_component_exception(&e) => {}
                    Err(e) => return Err(e),
                }
            }
            set_by_key(&mut templates, value.name.clone(), ty);
        }
        Ok(templates)
    }

    /// `collectTypeAliases()`: imported aliases, then the class's own
    /// (`@phpstan-type`, `@psalm-type`), then the extra aliases.
    fn collect_type_aliases(
        &self,
        doc_comment: Option<&str>,
        type_context: &TypeContext,
    ) -> Result<Vec<(String, Type)>, Exception> {
        let Some(string_type_resolver) = &self.string_type_resolver else {
            return Ok(Vec::new());
        };

        let mut extra_aliases = Vec::new();
        for (name, type_string) in &self.extra_type_aliases {
            match string_type_resolver.resolve_string(type_string, None) {
                Ok(ty) => set_by_key(&mut extra_aliases, name.clone(), ty),
                Err(e) if is_component_exception(&e) => {}
                Err(e) => return Err(e),
            }
        }

        let Some(doc_node) = doc_comment.and_then(php_doc_node) else {
            return Ok(extra_aliases);
        };

        let mut aliases: Vec<(String, String)> = Vec::new();
        let mut resolved_aliases: Vec<(String, Type)> = Vec::new();

        for tag in list_union(&[
            doc_node.get_tags_by_name("@psalm-import-type"),
            doc_node.get_tags_by_name("@phpstan-import-type"),
        ]) {
            let PhpDocTagValueNode::TypeAliasImport(value) = &tag.value else {
                continue;
            };

            let imported_from_type = string_type_resolver
                .resolve_string(&value.imported_from.to_string(), Some(type_context))?;
            let imported_from = match &imported_from_type {
                Type::Object(t) => t.get_class_name().to_owned(),
                Type::Enum(t) => t.get_class_name().to_owned(),
                Type::BackedEnum(t) => t.get_class_name().to_owned(),
                _ => {
                    return Err(Exception::Logic(format!(
                        "Type alias \"{}\" is not imported from a valid class name.",
                        value.imported_alias
                    )));
                }
            };
            let imported_from = reflection_class_name(&imported_from)?;

            if self.collecting().contains(&imported_from) {
                return Err(Exception::Logic(format!(
                    "Cannot import \"{}\" type alias from \"{imported_from}\" as it is recursive.",
                    value.imported_alias
                )));
            }

            let declaring = type_context.declaring_class_name.clone();
            self.collecting().insert(declaring.clone());
            let imported_from_context = self.create_from_class_name(&imported_from, None);
            self.collecting().remove(&declaring);
            let imported_from_context = imported_from_context?;

            let imported_as = value.imported_as.as_ref().unwrap_or(&value.imported_alias);
            let Some(type_alias) = imported_from_context.type_alias(&value.imported_alias) else {
                let unresolvable = self
                    .unresolvable()
                    .get(&imported_from_context.declaring_class_name)
                    .is_some_and(|aliases| aliases.contains(&value.imported_alias));
                if unresolvable {
                    self.mark_unresolvable(&declaring, imported_as.clone());
                    continue;
                }
                return Err(Exception::Logic(format!(
                    "Cannot find any \"{}\" type alias in \"{imported_from}\".",
                    value.imported_alias
                )));
            };

            set_by_key(
                &mut resolved_aliases,
                imported_as.clone(),
                type_alias.clone(),
            );
        }

        for tag in list_union(&[
            doc_node.get_tags_by_name("@psalm-type"),
            doc_node.get_tags_by_name("@phpstan-type"),
        ]) {
            let PhpDocTagValueNode::TypeAlias(value) = &tag.value else {
                continue;
            };
            match aliases.iter_mut().find(|(n, _)| *n == value.alias) {
                Some(entry) => entry.1 = value.r#type.to_string(),
                None => aliases.push((value.alias.clone(), value.r#type.to_string())),
            }
        }

        let mut type_aliases =
            self.resolve_type_aliases(aliases, resolved_aliases, type_context)?;
        union_by_key(&mut type_aliases, extra_aliases);
        Ok(type_aliases)
    }

    /// `resolveTypeAliases()`: resolves the aliases that it can, then the
    /// others with those, until none is left or a round resolves none.
    fn resolve_type_aliases(
        &self,
        mut to_resolve: Vec<(String, String)>,
        mut resolved: Vec<(String, Type)>,
        type_context: &TypeContext,
    ) -> Result<Vec<(String, Type)>, Exception> {
        let Some(string_type_resolver) = &self.string_type_resolver else {
            return Ok(resolved);
        };
        loop {
            if to_resolve.is_empty() {
                return Ok(resolved);
            }

            let mut type_context = type_context.clone();
            union_by_key(&mut type_context.type_aliases, resolved.clone());

            let mut succeeded = false;
            let mut remaining = Vec::new();
            for (alias, ty) in to_resolve {
                match string_type_resolver.resolve_string(&ty, Some(&type_context)) {
                    Ok(t) => {
                        set_by_key(&mut resolved, alias, t);
                        succeeded = true;
                    }
                    Err(e) if is_component_exception(&e) => remaining.push((alias, ty)),
                    Err(e) => return Err(e),
                }
            }

            // nothing has succeeded, the result won't be different from the
            // previous one, so the remaining aliases are left out.
            if !succeeded {
                for (alias, _) in remaining {
                    self.mark_unresolvable(&type_context.declaring_class_name, alias);
                }
                return Ok(resolved);
            }
            to_resolve = remaining;
        }
    }

    fn collecting(&self) -> MutexGuard<'_, HashSet<String>> {
        self.collecting_type_aliases
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn unresolvable(&self) -> MutexGuard<'_, HashMap<String, HashSet<String>>> {
        self.unresolvable_type_aliases
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn mark_unresolvable(&self, class_name: &str, alias: String) {
        self.unresolvable()
            .entry(class_name.to_owned())
            .or_default()
            .insert(alias);
    }
}

/// `$e instanceof ExceptionInterface`: not what PHP or user code threw.
const fn is_component_exception(e: &Exception) -> bool {
    !matches!(e, Exception::TypeError(_) | Exception::Thrown(_))
}

/// `getDeclaringTrait()`: the trait where a property, a method or a
/// parameter is written, since reflection gives the class using the trait
/// as their declaring class.
fn declaring_trait(reflection: &Subject<'_>, class_name: &str) -> Option<String> {
    match reflection {
        Subject::Function(Function::Method(method))
        | Subject::Parameter {
            function: Function::Method(method),
            ..
        } => class_table::get(class_name)?
            .source
            .method_trait(&method.name)
            .map(str::to_owned),
        Subject::Property(property) => {
            let entry = class_table::get(class_name)?;
            let doc_comment = entry.source.property_doc_comment(&property.name);
            property_trait(&entry.source.traits, &property.name, doc_comment, 0)
        }
        _ => None,
    }
}

/// The one of `traits`, or of the traits they use, that declares a
/// property with this doc comment: a class can declare a property of its
/// traits again, with another doc comment.
fn property_trait(
    traits: &[String],
    property: &str,
    doc_comment: Option<&str>,
    depth: usize,
) -> Option<String> {
    // A trait using itself is a broken declaration; PHP cannot load it.
    if depth >= 64 {
        return None;
    }
    traits.iter().find_map(|name| {
        let entry = class_table::get(name)?;
        property_trait(&entry.source.traits, property, doc_comment, depth + 1).or_else(|| {
            let same = entry.info.properties.iter().any(|p| p.name == property)
                && entry.source.property_doc_comment(property) == doc_comment;
            same.then(|| entry.info.name.clone())
        })
    })
}

/// `getPhpDocNode()`: the parsed doc comment; `None` when it does not
/// parse (a doc comment always starts with `/**`, so it does).
fn php_doc_node(doc_comment: &str) -> Option<PhpDocNode> {
    let config = ParserConfig::default();
    let const_expr_parser = ConstExprParser::new(config);
    let parser = PhpDocParser::new(
        config,
        TypeParser::new(config, const_expr_parser.clone()),
        const_expr_parser,
    );
    let mut tokens = TokenIterator::new(Lexer::new(config).tokenize(doc_comment), 0);
    parser.parse(&mut tokens).ok()
}

/// `getDocComment()` of a class, a non-empty one.
fn class_doc_comment(class_name: &str) -> Option<String> {
    class_table::get(class_name)
        .and_then(|e| e.source.doc_comment.clone())
        .filter(|d| !d.is_empty())
}

/// `getDocComment()` of a method or a function.
fn function_doc_comment(function: Function<'_>) -> Option<String> {
    let method = function.info();
    class_table::get(&method.class)
        .and_then(|e| e.source.method_doc_comment(&method.name).map(str::to_owned))
        .filter(|d| !d.is_empty())
}

/// `getTagsByName($a) + getTagsByName($b) + ...`: the lists keep the
/// tags' child indexes, which differ, so the union keeps them all.
fn list_union<'a, T>(lists: &[Vec<&'a T>]) -> Vec<&'a T> {
    lists.iter().flatten().copied().collect()
}

/// `$a[$key] = $value`.
fn set_by_key<T>(map: &mut Vec<(String, T)>, key: String, value: T) {
    match map.iter_mut().find(|(k, _)| *k == key) {
        Some(entry) => entry.1 = value,
        None => map.push((key, value)),
    }
}

/// `$a += $b`: keys `$a` lacks are appended.
fn union_by_key<T>(map: &mut Vec<(String, T)>, other: Vec<(String, T)>) {
    for (key, value) in other {
        if !map.iter().any(|(k, _)| *k == key) {
            map.push((key, value));
        }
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
/// of its traits' files that it lacks (the alias of a later trait replaces
/// the one of an earlier trait).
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
        let mut trait_uses = Vec::new();
        for trait_name in &entry.source.traits {
            for (alias, class) in class_uses(trait_name, depth + 1) {
                set_by_key(&mut trait_uses, alias, class);
            }
        }
        union_by_key(&mut uses, trait_uses);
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
