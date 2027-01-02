//! Port of Symfony\Component\TypeInfo\TypeContext\TypeContextFactory.php
//!
//! PHP reads a class's use statements from its file at run time; here
//! [`collect_uses`] reads them at build time and the class table keeps
//! them ([`crate::class_table::ClassSource`]), with the doc comments in
//! front of its `use` statements for traits.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info TypeContext/TypeContextFactory.php

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::Thrown;
use phpdoc_parser::ParserConfig;
use phpdoc_parser::ast::php_doc::{PhpDocNode, PhpDocTagValueNode};
use phpdoc_parser::lexer::Lexer;
use phpdoc_parser::parser::{ConstExprParser, PhpDocParser, TokenIterator, TypeParser};

use crate::class_table::{ClassEntry, ClassKind};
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
        if called != declaring {
            let mut declaring_templates =
                self.collect_templates(declaring_doc.as_deref(), &type_context)?;
            if !declaring_templates.is_empty() {
                let names: Vec<String> =
                    declaring_templates.iter().map(|(n, _)| n.clone()).collect();
                type_context.inherited_template_types =
                    self.collect_inherited_template_types(&called, &declaring, &templates, &names)?;
                union_by_key(&mut declaring_templates, templates);
                templates = declaring_templates;
            }
        }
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

    /// `collectTemplates()`: the [`TEMPLATE_TAGS`], in the order of their
    /// declaration, name to bound (`mixed` when it has none or it does not
    /// resolve).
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

        let mut templates = Vec::new();
        for tag in doc_node.get_tags() {
            let PhpDocTagValueNode::Template(value) = &tag.value else {
                continue;
            };
            if !TEMPLATE_TAGS.contains(&tag.name.as_str()) {
                continue;
            }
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

    /// `collectInheritedTemplateTypes()`: the types that the called class
    /// gives to the templates of the declaring class.
    ///
    /// The types come from the `@extends`, `@implements` and `@use` tags of
    /// the classes in between. A parent that gets no types from such a tag
    /// gets the types of the templates that have the same name. The result
    /// is empty when no tag is involved.
    fn collect_inherited_template_types(
        &self,
        called: &str,
        declaring: &str,
        called_class_templates: &[(String, Type)],
        declaring_class_templates: &[String],
    ) -> Result<Vec<(String, Type)>, Exception> {
        let called_types: Vec<(String, Type)> = called_class_templates
            .iter()
            .map(|(name, bound)| (name.clone(), Type::template(name, Some(bound.clone()))))
            .collect();
        let mut seen = HashSet::from([called.to_owned()]);
        let mut queue = VecDeque::from([(called.to_owned(), called_types, false)]);

        while let Some((class_name, class_template_types, is_tagged)) = queue.pop_front() {
            for (parent, variable_types) in self.parents_of(&class_name, declaring)? {
                if !seen.insert(parent.clone()) {
                    continue;
                }

                let parent_templates = if parent == declaring {
                    declaring_class_templates.to_vec()
                } else {
                    let context = self.create_from_class_name(&parent, None)?;
                    context.templates.iter().map(|(n, _)| n.clone()).collect()
                };
                let is_tagged = is_tagged || variable_types.is_some();
                let template_types = template_types_of(
                    parent_templates,
                    variable_types.as_deref(),
                    &class_template_types,
                )?;

                if parent == declaring {
                    return Ok(if is_tagged {
                        template_types
                    } else {
                        Vec::new()
                    });
                }
                queue.push_back((parent, template_types, is_tagged));
            }
        }
        Ok(Vec::new())
    }

    /// `getParents()`: the parent class, interfaces and traits of a class
    /// that can lead to the declaring class, each with the variable types
    /// from the matching tag of the class, or `None` when it has no such
    /// tag.
    fn parents_of(&self, class_name: &str, declaring: &str) -> Result<Vec<Parent>, Exception> {
        let Some(entry) = class_table::get(class_name) else {
            return Ok(Vec::new());
        };
        let declaring_kind = class_table::get(declaring).map(|e| e.kind);
        let in_trait = declaring_kind == Some(ClassKind::Trait);

        let mut parents = Vec::new();
        let mut untagged = Vec::new();
        if in_trait {
            for doc_comment in &entry.source.trait_use_doc_comments {
                let types = self.collect_parent_variable_types(&entry, Some(doc_comment))?;
                union_by_key(&mut parents, types);
            }
            untagged.clone_from(&entry.source.traits);
        } else if declaring_kind == Some(ClassKind::Interface) {
            // the walk reaches the interfaces of the parent class and of
            // other interfaces from there
            untagged = class_table::own_interfaces(class_name);
        }
        let own_doc = class_doc_comment(class_name);
        union_by_key(
            &mut parents,
            self.collect_parent_variable_types(&entry, own_doc.as_deref())?,
        );
        let mut parents: Vec<Parent> = parents.into_iter().map(|(n, t)| (n, Some(t))).collect();

        let without_tag = entry.info.parent().map(str::to_owned).into_iter();
        for name in without_tag.chain(untagged) {
            let name = class_table::get(&name).map_or(name, |e| e.info.name.clone());
            if !parents.iter().any(|(n, _)| *n == name) {
                parents.push((name, None));
            }
        }

        parents.retain(|(name, _)| {
            if in_trait {
                !class_table::interface_exists(name)
            } else {
                class_table::is_a(name, declaring)
            }
        });
        Ok(parents)
    }

    /// `collectParentVariableTypes()`: the variable types that a class gives
    /// to its parent class, interfaces and traits in `@extends`,
    /// `@implements` and `@use` tags.
    ///
    /// Like `PHPStan` does, `@phpstan-` tags have precedence over
    /// `@template-` tags, which have precedence over unprefixed tags.
    fn collect_parent_variable_types(
        &self,
        entry: &ClassEntry,
        doc_comment: Option<&str>,
    ) -> Result<Vec<(String, Vec<Type>)>, Exception> {
        let class_name = &entry.info.name;
        let Some(string_type_resolver) = &self.string_type_resolver else {
            return Ok(Vec::new());
        };
        let Some(doc_node) = doc_comment.and_then(php_doc_node) else {
            return Ok(Vec::new());
        };

        let mut parent_variable_types = Vec::new();
        let mut priorities: HashMap<String, u8> = HashMap::new();
        for tag in doc_node.get_tags() {
            let type_string = match &tag.value {
                PhpDocTagValueNode::Extends(value) => value.r#type.to_string(),
                PhpDocTagValueNode::Implements(value) => value.r#type.to_string(),
                PhpDocTagValueNode::Uses(value) => value.r#type.to_string(),
                _ => continue,
            };
            let ty = self
                .create_from_class_name(class_name, None)
                .and_then(|context| {
                    string_type_resolver.resolve_string(&type_string, Some(&context))
                });
            let ty = match ty {
                Ok(ty) => ty,
                Err(e) if is_component_exception(&e) => continue,
                Err(e) => return Err(e),
            };

            let ty = match &ty {
                Type::Collection(collection) => collection.get_wrapped_type(),
                other => other,
            };
            let Type::Generic(generic) = ty else {
                continue;
            };
            let Some(parent) = generic.get_wrapped_type().get_class_name() else {
                continue;
            };
            let parent = reflection_class_name(parent)?;
            let priority = if tag.name.starts_with("@phpstan-") {
                2
            } else {
                u8::from(tag.name.starts_with("@template-"))
            };
            let is_higher = priorities.get(&parent).is_none_or(|p| priority > *p);
            if is_higher
                && (class_table::is_subclass_of(class_name, &parent)
                    || entry.source.traits.contains(&parent))
            {
                set_by_key(
                    &mut parent_variable_types,
                    parent.clone(),
                    generic.get_variable_types().to_vec(),
                );
                priorities.insert(parent, priority);
            }
        }
        Ok(parent_variable_types)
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
            let imported_from_type = match &imported_from_type {
                Type::Collection(collection) => collection.get_wrapped_type(),
                other => other,
            };
            let imported_from = match imported_from_type {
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

/// The tags that declare a template.
const TEMPLATE_TAGS: &[&str] = &[
    "@template",
    "@template-covariant",
    "@template-contravariant",
    "@psalm-template",
    "@psalm-template-covariant",
    "@psalm-template-contravariant",
    "@phpstan-template",
    "@phpstan-template-covariant",
    "@phpstan-template-contravariant",
];

/// A parent class, interface or trait, and the variable types that a tag
/// gives it.
type Parent = (String, Option<Vec<Type>>);

/// The types of a parent's templates: those of its tag, with the templates
/// of the class replaced by their types, else the types of the class's
/// templates that have the same names.
fn template_types_of(
    templates: Vec<String>,
    variable_types: Option<&[Type]>,
    class_template_types: &[(String, Type)],
) -> Result<Vec<(String, Type)>, Exception> {
    let class_type = |name: &str| {
        class_template_types
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, ty)| ty.clone())
    };
    let mut template_types = Vec::new();
    for (i, template) in templates.into_iter().enumerate() {
        let ty = match variable_types {
            None => class_type(&template),
            Some(types) => types
                .get(i)
                .map(|ty| {
                    ty.map(&mut |t| match &t {
                        Type::Template(template) => class_type(template.get_name()).unwrap_or(t),
                        _ => t,
                    })
                })
                .transpose()?,
        };
        if let Some(ty) = ty {
            template_types.push((template, ty));
        }
    }
    Ok(template_types)
}

/// `$e instanceof ExceptionInterface`: not what PHP or user code threw.
pub(crate) const fn is_component_exception(e: &Exception) -> bool {
    !matches!(e, Exception::TypeError(_) | Exception::Thrown(_))
}

/// `getDeclaringTrait()`: the trait where a property, a method or a
/// parameter is written, since reflection gives the class using the trait
/// as their declaring class.
pub(crate) fn declaring_trait(reflection: &Subject<'_>, class_name: &str) -> Option<String> {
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

/// The comments of a PHP file, as `collectUses()` removes them.
static COMMENTS: LazyLock<Option<Pcre>> =
    LazyLock::new(|| Pcre::new(br"~/\*.*?\*/|(?://|#(?!\[))\N*+~s").ok());

/// The use statements of classes.
static IMPORTS: LazyLock<Option<Pcre>> =
    LazyLock::new(|| Pcre::new(br"/^use\s++(?!(?:function|const)\s)([^;(]++);/m").ok());

/// The first declaration of a class, interface, trait or enum.
static DECLARATION: LazyLock<Option<Pcre>> = LazyLock::new(|| {
    Pcre::new(
        br"/^\s*(?:(?:abstract|final|readonly)\s+)*(?:class|interface|trait|enum)\s+[A-Za-z_\x80-\xff]/mi",
    )
    .ok()
});

/// The use statements of a PHP file, as `collectUses()` reads them: alias
/// to class name, in file order. For a converter, at build time.
///
/// PHP reads the lines up to the first line of the class, which this
/// function does not know: it reads up to the first declaration of the
/// file.
pub fn collect_uses(source: &str) -> Vec<(String, String)> {
    collect_imports(source.as_bytes()).unwrap_or_default()
}

fn collect_imports(source: &[u8]) -> Option<Vec<(String, String)>> {
    // imports come before the class, and comments can be written anywhere
    // around them
    let code = COMMENTS.as_ref()?.replace(source, b"").ok()?;
    let declarations = DECLARATION.as_ref()?.captures_all(&code).ok()?;
    let end = declarations
        .first()
        .and_then(|groups| groups.first().copied().flatten())
        .map_or(code.len(), |(start, _)| start);

    let mut uses = Vec::new();
    for groups in IMPORTS.as_ref()?.captures_all(&code[..end]).ok()? {
        let Some((start, end)) = groups.get(1).copied().flatten() else {
            continue;
        };
        let import = String::from_utf8_lossy(&code[start..end]);
        let (prefix, members) = import.split_once('{').unwrap_or(("", &import));
        parse_grouped_use_members(members, prefix.trim(), &mut uses);
    }
    Some(uses)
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
