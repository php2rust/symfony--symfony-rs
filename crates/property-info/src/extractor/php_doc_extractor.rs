//! Port of Symfony\Component\PropertyInfo\Extractor\PhpDocExtractor.php:
//! the types, descriptions and doc blocks of properties, read with
//! phpDocumentor's reflection-docblock. PHP's reflection is a lookup in
//! [`class_table`], which holds the doc comments and the source files.
//!
//! Upstream's constructor checks that phpdocumentor/reflection-docblock
//! is installed; here it is a dependency, so the `LogicException` cannot
//! happen.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info Extractor/PhpDocExtractor.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_compatibility_tools::value::reflection::{MethodInfo, PropertyInfo};
use reflection_docblock::doc_block::tag::Tag;
use reflection_docblock::doc_block::tags::{InvalidTag, Param};
use reflection_docblock::exception::{is_invalid_argument, is_runtime_exception};
use reflection_docblock::{DocBlock, DocBlockFactory};
use symfony_type_info::class_table::{self, ClassEntry, ClassKind};
use symfony_type_info::ty::{CollectionType, GenericType};
use symfony_type_info::type_context::TypeContext;
use symfony_type_info::type_context_factory::TypeContextFactory;
use symfony_type_info::{Exception, Type};
use type_resolver::{Context as DocContext, ContextFactory, ReflectionClass, Reflector};

use super::cache::Cache;
use super::php_stan_extractor::{declaring_trait_or_class, trait_of_property};
use super::reflection_extractor::{
    DEFAULT_ACCESSOR_PREFIXES, DEFAULT_ARRAY_MUTATOR_PREFIXES, DEFAULT_MUTATOR_PREFIXES, ucfirst,
};
use crate::util::PhpDocTypeHelper;
use crate::util::php_doc_inheritance::{
    Inheritance, Member, constructor_parameter_of, fits_added_native_type, has_same_native_type,
    is_promoted, overridden_members,
};
use crate::{
    ConstructorArgumentTypeExtractor, Context, PropertyDescriptionExtractor,
    PropertyDocBlockExtractor, PropertyTypeExtractor,
};

/// `PROPERTY`, `ACCESSOR` or `MUTATOR`: where a doc block comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// `PhpDocExtractor::PROPERTY`.
    Property,
    /// `PhpDocExtractor::ACCESSOR`.
    Accessor,
    /// `PhpDocExtractor::MUTATOR`.
    Mutator,
}

/// What `findDocBlock()` returns: the doc block, its source, the mutator
/// prefix and the declaring class (all `None` when there is no doc block).
#[derive(Debug, Clone, Default)]
struct Found {
    doc_block: Option<Arc<DocBlock>>,
    source: Option<Source>,
    prefix: Option<String>,
    declaring_class: Option<String>,
    /// Whether the doc block is the one of a member that this one overrides.
    inherited: bool,
}

/// Whether a member without a type tag of its own inherits the doc block of
/// the member that it overrides (`$inherit`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Inherit {
    Yes,
    No,
}

/// A doc block and its declaring class.
type DocBlockData = (Arc<DocBlock>, String);

/// What `getDocBlockFromConstructor()` returns.
struct ConstructorDocBlock {
    doc_block: Arc<DocBlock>,
    declaring_class: String,
    inherited: bool,
}

/// What `getInheritedDocBlock()` returns: the doc block, the tag to read
/// and the class that `self` refers to in it.
struct InheritedDocBlock {
    doc_block: Arc<DocBlock>,
    source: Source,
    self_class: String,
}

/// Extracts data using a `PHPDoc` parser.
pub struct PhpDocExtractor {
    doc_blocks: Cache<Found>,
    promoted_property_doc_blocks: Cache<Option<DocBlockData>>,
    constructor_doc_blocks: Cache<Option<DocBlockData>>,
    contexts: Mutex<HashMap<String, DocContext>>,
    doc_block_factory: DocBlockFactory,
    context_factory: ContextFactory,
    type_context_factory: TypeContextFactory,
    php_doc_type_helper: PhpDocTypeHelper,
    mutator_prefixes: Vec<String>,
    accessor_prefixes: Vec<String>,
    array_mutator_prefixes: Vec<String>,
}

impl fmt::Debug for PhpDocExtractor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PhpDocExtractor")
            .field("mutator_prefixes", &self.mutator_prefixes)
            .field("accessor_prefixes", &self.accessor_prefixes)
            .field("array_mutator_prefixes", &self.array_mutator_prefixes)
            .finish_non_exhaustive()
    }
}

impl Default for PhpDocExtractor {
    fn default() -> Self {
        Self::new(None, None, None, None)
    }
}

fn strings(prefixes: Option<Vec<String>>, defaults: &[&str]) -> Vec<String> {
    prefixes.unwrap_or_else(|| defaults.iter().map(|&p| p.to_owned()).collect())
}

/// PHP's truthiness of a string: not `""` and not `"0"`.
fn truthy(string: &str) -> bool {
    !string.is_empty() && string != "0"
}

/// `new \ReflectionProperty($class, $property)`.
fn reflection_property(class: &str, property: &str) -> Option<PropertyInfo> {
    class_table::get(class).and_then(|entry| entry.info.get_property(property).cloned())
}

/// `getDocComment()` of a property, from the class that declares it.
fn property_doc_comment(property: &PropertyInfo) -> Option<String> {
    class_table::get(&property.class).and_then(|entry| {
        entry
            .source
            .property_doc_comment(&property.name)
            .map(str::to_owned)
    })
}

/// `getDocComment()` of a method of `class`: from the class that
/// declares it, else as `class` records it.
fn method_doc_comment(class: &str, method: &MethodInfo) -> Option<String> {
    [method.class.as_str(), class]
        .into_iter()
        .find_map(|name| {
            class_table::get(name).and_then(|entry| {
                entry
                    .source
                    .method_doc_comment(&method.name)
                    .map(str::to_owned)
            })
        })
        .filter(|doc| !doc.is_empty())
}

/// The abstract method of a trait that `method` implements.
fn abstract_trait_method(method: &MethodInfo) -> Option<MethodInfo> {
    let class = class_table::get(&method.class)?;
    class.source.traits.iter().find_map(|name| {
        let entry = class_table::get(name)?;
        let is_abstract = entry
            .source
            .abstract_methods
            .iter()
            .any(|m| m.eq_ignore_ascii_case(&method.name));
        is_abstract
            .then(|| entry.info.get_method(&method.name).cloned())
            .flatten()
    })
}

/// `$reflector->isTrait()`.
fn is_trait(entry: &ClassEntry) -> bool {
    entry.kind == ClassKind::Trait
}

/// The `ReflectionClass` `ContextFactory` reads: the namespace and the
/// source file of `class`.
fn reflection_class(entry: &ClassEntry) -> ReflectionClass {
    let name = &entry.info.name;
    ReflectionClass {
        namespace_name: name
            .rsplit_once('\\')
            .map_or("", |(namespace, _)| namespace)
            .to_owned(),
        file_name: entry.source.file_name.as_deref().and_then(|file_name| {
            php2rs_compatibility_tools::value::path::to_path(file_name.as_bytes())
        }),
    }
}

/// `preg_replace('/@(var|param|return)\s+\?(\S+)/', '@$1 $2|null',
/// $rawDoc)`.
fn nullable_generic_doc(raw_doc: &str) -> String {
    const fn is_space(b: u8) -> bool {
        matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
    }
    let bytes = raw_doc.as_bytes();
    let mut out = String::with_capacity(raw_doc.len());
    let mut copied = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'@'
            && let Some(tag) = ["var", "param", "return"]
                .into_iter()
                .find(|tag| bytes[i + 1..].starts_with(tag.as_bytes()))
        {
            let mut j = i + 1 + tag.len();
            let spaces = j;
            while j < bytes.len() && is_space(bytes[j]) {
                j += 1;
            }
            if j > spaces && bytes.get(j) == Some(&b'?') {
                let start = j + 1;
                let mut end = start;
                while end < bytes.len() && !is_space(bytes[end]) {
                    end += 1;
                }
                if end > start {
                    out.push_str(&raw_doc[copied..i]);
                    out.push('@');
                    out.push_str(tag);
                    out.push(' ');
                    out.push_str(&raw_doc[start..end]);
                    out.push_str("|null");
                    copied = end;
                    i = end;
                    continue;
                }
            }
        }
        i += 1;
    }
    out.push_str(&raw_doc[copied..]);
    out
}

/// `$tag->getDescription()->render()`, `''` without a description.
fn render_description(tag: &dyn Tag) -> String {
    tag.get_description()
        .and_then(|description| description.render(None).ok())
        .unwrap_or_default()
}

/// `getShortDescriptionFromDocBlock()`.
fn short_description_from_doc_block(doc_block: &DocBlock) -> Option<String> {
    let short_description = doc_block.get_summary();
    if truthy(short_description) {
        return Some(short_description.to_owned());
    }

    for var in doc_block.get_tags_by_name("var") {
        if var.downcast_ref::<InvalidTag>().is_some() {
            continue;
        }
        let var_description = render_description(var);
        if truthy(&var_description) {
            return Some(var_description);
        }
    }

    for param in doc_block.get_tags_by_name("param") {
        if param.downcast_ref::<Param>().is_none() {
            continue;
        }
        let param_description = render_description(param);
        if truthy(&param_description) {
            return Some(param_description);
        }
    }

    None
}

/// `filterDocBlockParams()`: the doc block with only the `@param` tags of
/// `allowed_param`.
fn filter_doc_block_params(doc_block: &DocBlock, allowed_param: &str) -> DocBlock {
    let tags = doc_block
        .get_tags_by_name("param")
        .into_iter()
        .filter(|tag| {
            tag.downcast_ref::<Param>()
                .is_some_and(|param| param.get_variable_name() == Some(allowed_param))
        })
        .map(Tag::clone_box)
        .collect();

    DocBlock::new(
        doc_block.get_summary(),
        Some(doc_block.get_description().clone()),
        tags,
        doc_block.get_context().cloned(),
        doc_block.get_location().copied(),
        doc_block.is_template_start(),
        doc_block.is_template_end(),
    )
}

/// The type of a tag: `None` for an `InvalidTag` or a tag without one.
fn tag_type(tag: &dyn Tag) -> Option<&type_resolver::Type> {
    if tag.downcast_ref::<InvalidTag>().is_some() {
        return None;
    }
    tag.as_tag_with_type().and_then(|tag| tag.get_type())
}

/// `array_unique($types)`: types compare by their string form; the first
/// one is kept.
fn unique(types: Vec<Type>) -> Vec<Type> {
    let mut seen = Vec::new();
    let mut unique = Vec::new();
    for ty in types {
        let key = ty.to_string();
        if !seen.contains(&key) {
            seen.push(key);
            unique.push(ty);
        }
    }
    unique
}

/// `resolveClassKeywords($type, $typeContext)`: `self`, `static` and
/// `parent` as the classes of the type context.
fn resolve_class_keywords(ty: &Type, type_context: &TypeContext) -> Result<Type, Exception> {
    match ty {
        Type::Nullable(nullable) => {
            let wrapped_type = resolve_class_keywords(nullable.get_wrapped_type(), type_context)?;
            if wrapped_type == *nullable.get_wrapped_type() {
                return Ok(ty.clone());
            }
            Type::nullable(wrapped_type)
        }
        Type::Collection(collection) => {
            let wrapped_type = resolve_class_keywords(collection.get_wrapped_type(), type_context)?;
            if wrapped_type == *collection.get_wrapped_type() {
                return Ok(ty.clone());
            }
            let is_list = if collection.is_list() {
                symfony_type_info::IsList::Yes
            } else {
                symfony_type_info::IsList::No
            };
            CollectionType::new(wrapped_type, is_list).map(Type::Collection)
        }
        Type::Generic(generic) => {
            let wrapped_type = resolve_class_keywords(generic.get_wrapped_type(), type_context)?;
            let variable_types = generic
                .get_variable_types()
                .iter()
                .map(|variable_type| resolve_class_keywords(variable_type, type_context))
                .collect::<Result<Vec<_>, _>>()?;
            if wrapped_type == *generic.get_wrapped_type()
                && variable_types == generic.get_variable_types()
            {
                return Ok(ty.clone());
            }
            GenericType::new(wrapped_type, variable_types).map(Type::Generic)
        }
        Type::Union(union) => {
            let types = union
                .get_types()
                .iter()
                .map(|union_type| resolve_class_keywords(union_type, type_context))
                .collect::<Result<Vec<_>, _>>()?;
            if types == union.get_types() {
                return Ok(ty.clone());
            }
            let mut types = unique(types);
            if types.len() == 1 {
                return Ok(types.swap_remove(0));
            }
            Type::union(types)
        }
        Type::Object(object) => Ok(match object.get_class_name() {
            "self" => Type::object_of(type_context.get_declaring_class()),
            "static" | "$this" => Type::object_of(type_context.get_called_class()),
            // if there is no parent for the current class, we keep the
            // "parent" raw string
            "parent" => type_context
                .get_parent_class()
                .map_or_else(|_| ty.clone(), |parent| Type::object_of(&parent)),
            _ => ty.clone(),
        }),
        _ => Ok(ty.clone()),
    }
}

/// `hasUnknownClass()`: whether the type names a class that does not
/// exist.
fn has_unknown_class(ty: &Type) -> bool {
    let unknown = |class_name: &str| {
        !class_table::class_exists(class_name) && !class_table::interface_exists(class_name)
    };
    if let Some(class_name) = ty.get_class_name() {
        return unknown(class_name);
    }
    if let Type::Generic(generic) = ty {
        return has_unknown_class(generic.get_wrapped_type())
            || generic.get_variable_types().iter().any(has_unknown_class);
    }
    if let Some(wrapped_type) = ty.get_wrapped_type() {
        return has_unknown_class(wrapped_type);
    }
    ty.get_types()
        .is_some_and(|types| types.iter().any(has_unknown_class))
}

impl PhpDocExtractor {
    /// `new PhpDocExtractor($docBlockFactory, $mutatorPrefixes,
    /// $accessorPrefixes, $arrayMutatorPrefixes)`; `None` takes
    /// `DocBlockFactory::createInstance()` and `ReflectionExtractor`'s
    /// default prefixes.
    pub fn new(
        doc_block_factory: Option<DocBlockFactory>,
        mutator_prefixes: Option<Vec<String>>,
        accessor_prefixes: Option<Vec<String>>,
        array_mutator_prefixes: Option<Vec<String>>,
    ) -> Self {
        Self {
            doc_blocks: Cache::default(),
            promoted_property_doc_blocks: Cache::default(),
            constructor_doc_blocks: Cache::default(),
            contexts: Mutex::new(HashMap::new()),
            doc_block_factory: doc_block_factory.unwrap_or_else(|| {
                DocBlockFactory::new(
                    reflection_docblock::doc_block::standard_tag_factory::StandardTagFactory::create_instance(
                        type_resolver::FqsenResolver::new(),
                    ),
                )
            }),
            context_factory: ContextFactory::new(),
            type_context_factory: TypeContextFactory::default(),
            php_doc_type_helper: PhpDocTypeHelper::new(),
            mutator_prefixes: strings(mutator_prefixes, &DEFAULT_MUTATOR_PREFIXES),
            accessor_prefixes: strings(accessor_prefixes, &DEFAULT_ACCESSOR_PREFIXES),
            array_mutator_prefixes: strings(
                array_mutator_prefixes,
                &DEFAULT_ARRAY_MUTATOR_PREFIXES,
            ),
        }
    }

    /// `$this->docBlockFactory->create($reflector, $context)`: `None` for
    /// a reflector without a doc comment (PHP's assertion fails with an
    /// `InvalidArgumentException`, which the callers catch).
    fn create_doc_block(
        &self,
        doc_comment: Option<&str>,
        context: &DocContext,
    ) -> Result<DocBlock, Thrown> {
        let Some(doc_comment) = doc_comment else {
            return Err(Thrown::new(
                reflection_docblock::exception::ASSERT_EXCEPTION,
                "Expected a string. Got: boolean",
                0,
            ));
        };
        self.doc_block_factory
            .create(doc_comment, Some(context), None)
    }

    /// The doc block of the constructor of `class` and the class that
    /// declares it, cached per class.
    fn constructor_doc_block(&self, class: &str) -> Result<Option<DocBlockData>, Exception> {
        if let Some(cached) = self.constructor_doc_blocks.get(class) {
            return Ok(cached);
        }

        let Some(entry) = class_table::get(class) else {
            return Ok(None);
        };
        let data = match entry.info.constructor() {
            Some(reflection_constructor) => {
                let context = self.create_from_method(reflection_constructor)?;
                match self.create_doc_block(
                    method_doc_comment(class, reflection_constructor).as_deref(),
                    &context,
                ) {
                    Ok(doc_block) => {
                        Some((Arc::new(doc_block), reflection_constructor.class.clone()))
                    }
                    Err(e) if is_invalid_argument(&e) => None,
                    Err(e) => return Err(Exception::Thrown(e)),
                }
            }
            None => None,
        };

        self.constructor_doc_blocks
            .insert(class.to_owned(), data.clone());
        Ok(data)
    }

    /// `getDocBlockFromConstructor()`: the constructor's doc block with
    /// only the `@param` tags of `property`, and the class that declares
    /// the constructor.
    fn doc_block_from_constructor(
        &self,
        class: &str,
        property: &str,
        inherit: Inherit,
    ) -> Result<Option<ConstructorDocBlock>, Exception> {
        let data = self
            .constructor_doc_block(class)?
            .map(|(doc_block, declaring_class)| ConstructorDocBlock {
                doc_block: Arc::new(filter_doc_block_params(&doc_block, property)),
                declaring_class,
                inherited: false,
            });

        if inherit == Inherit::No
            || data
                .as_ref()
                .is_some_and(|data| data.doc_block.has_tag("param"))
        {
            return Ok(data);
        }
        let Some(parameter) = constructor_parameter_of(class, property) else {
            return Ok(data);
        };

        Ok(
            match self.inherited_doc_block(&parameter)?.into_doc_block() {
                Some(inherited) => Some(ConstructorDocBlock {
                    doc_block: inherited.doc_block,
                    declaring_class: inherited.self_class,
                    inherited: true,
                }),
                None => data,
            },
        )
    }

    /// `findDocBlock()`, cached per class and property.
    fn find_doc_block(
        &self,
        class: &str,
        property: &str,
        inherit: Inherit,
    ) -> Result<Found, Exception> {
        let mut property_hash = format!("{class}::{property}");
        if inherit == Inherit::Yes {
            property_hash.push_str(":inherit");
        }

        if let Some(found) = self.doc_blocks.get(&property_hash) {
            return Ok(found);
        }

        let data = self.search_doc_block(class, property, inherit)?;

        self.doc_blocks.insert(property_hash, data.clone());
        Ok(data)
    }

    /// The search of `findDocBlock()`.
    fn search_doc_block(
        &self,
        class: &str,
        property: &str,
        inherit: Inherit,
    ) -> Result<Found, Exception> {
        let reflection_property = reflection_property(class, property);

        if let Some(reflection_property) = reflection_property {
            if is_promoted(&reflection_property) {
                if let Some(found) =
                    self.doc_block_from_constructor(&reflection_property.class, property, inherit)?
                {
                    return Ok(Found {
                        doc_block: Some(found.doc_block),
                        source: Some(Source::Mutator),
                        prefix: None,
                        declaring_class: Some(found.declaring_class),
                        inherited: found.inherited,
                    });
                }
            } else if inherit == Inherit::Yes
                && !property_doc_comment(&reflection_property)
                    .is_some_and(|doc| doc.contains("@var"))
                && let Some(inherited) = self
                    .inherited_doc_block(&Member::Property(reflection_property))?
                    .into_doc_block()
            {
                return Ok(Found {
                    doc_block: Some(inherited.doc_block),
                    source: Some(inherited.source),
                    prefix: None,
                    declaring_class: Some(inherited.self_class),
                    inherited: true,
                });
            }
        }

        if let Some((doc_block, declaring_class)) =
            self.doc_block_from_property(class, property, None)?
        {
            return Ok(Found {
                doc_block: Some(doc_block),
                source: Some(Source::Property),
                prefix: None,
                declaring_class: Some(declaring_class),
                inherited: false,
            });
        }

        let uc_first_property = ucfirst(property);
        let mut inherit = inherit;
        for source in [Source::Accessor, Source::Mutator] {
            if let Some(found) =
                self.doc_block_from_method(class, &uc_first_property, source, &mut inherit)?
            {
                return Ok(found);
            }
        }

        Ok(Found::default())
    }

    /// `getInheritedDocBlock()`: the doc block that a member without a type
    /// tag of its own inherits, with the tag to read and the class that
    /// `self` refers to in it.
    fn inherited_doc_block(
        &self,
        member: &Member,
    ) -> Result<Inheritance<InheritedDocBlock>, Exception> {
        for overridden in overridden_members(member, None) {
            let context = class_table::get(&overridden.doc_class).map_or_else(
                || Ok(DocContext::default()),
                |entry| self.create_from_reflector(&entry),
            )?;
            let mut doc_block =
                match self.create_doc_block(overridden.member.doc_comment().as_deref(), &context) {
                    Ok(doc_block) => doc_block,
                    Err(e) if is_invalid_argument(&e) || is_runtime_exception(&e) => continue,
                    Err(e) => return Err(Exception::Thrown(e)),
                };

            let (tag, source) = match &overridden.member {
                Member::Method(_) => ("return", Source::Accessor),
                Member::Parameter { .. } => ("param", Source::Mutator),
                Member::Property(_) => ("var", Source::Property),
            };

            if let Some(parameter) = overridden.member.as_parameter() {
                doc_block = filter_doc_block_params(&doc_block, &parameter.name);
            }

            if doc_block.has_tag(tag) {
                if !has_same_native_type(member, &overridden.member, &overridden.self_class) {
                    return Ok(Inheritance::None);
                }

                let doc_block = Arc::new(doc_block);
                let found = Found {
                    doc_block: Some(Arc::clone(&doc_block)),
                    source: Some(source),
                    prefix: None,
                    declaring_class: Some(overridden.self_class.clone()),
                    inherited: true,
                };
                let ty = self.type_from_doc_block(&found, member.declaring_class())?;

                return Ok(
                    if ty.is_none_or(|ty| fits_added_native_type(&ty, member, &overridden.member)) {
                        Inheritance::DocBlock(InheritedDocBlock {
                            doc_block,
                            source,
                            self_class: overridden.self_class,
                        })
                    } else {
                        Inheritance::NativeTypeIsMorePrecise
                    },
                );
            }
        }

        Ok(Inheritance::None)
    }

    /// `getDocBlockFromProperty()`.
    fn doc_block_from_property(
        &self,
        class: &str,
        property: &str,
        original_class: Option<&str>,
    ) -> Result<Option<DocBlockData>, Exception> {
        let original_class = original_class.unwrap_or(class);

        // Use a ReflectionProperty instead of $class to get the parent
        // class if applicable
        let Some(reflection_property) = reflection_property(class, property) else {
            return Ok(None);
        };

        let Some(reflector) = class_table::get(&reflection_property.class) else {
            return Ok(None);
        };
        let declaring_class = if is_trait(&reflector) {
            original_class.to_owned()
        } else {
            reflector.info.name.clone()
        };

        if let Some(trait_name) = trait_of_property(&reflector, &reflection_property) {
            return self.doc_block_from_property(trait_name, property, Some(&declaring_class));
        }

        let context = self.create_from_reflector(&reflector)?;

        let raw_doc = property_doc_comment(&reflection_property);
        match self.create_doc_block(raw_doc.as_deref(), &context) {
            Ok(doc_block) => Ok(Some((Arc::new(doc_block), declaring_class))),
            Err(e) if is_invalid_argument(&e) => Ok(None),
            Err(e) if is_runtime_exception(&e) => Ok(raw_doc
                .as_deref()
                .filter(|raw_doc| truthy(raw_doc))
                .and_then(|raw_doc| self.nullable_generic_doc_block(raw_doc, &context))
                .map(|doc_block| (Arc::new(doc_block), declaring_class))),
            Err(e) => Err(Exception::Thrown(e)),
        }
    }

    /// `getDocBlockFromMethod()`.
    ///
    /// `inherit` tells whether a method without a type tag of its own
    /// inherits the doc block of the method that it overrides; it becomes
    /// `No` when the native type of the accessor is more precise than the
    /// type that it inherits.
    fn doc_block_from_method(
        &self,
        class: &str,
        uc_first_property: &str,
        source: Source,
        inherit: &mut Inherit,
    ) -> Result<Option<Found>, Exception> {
        let prefixes = if source == Source::Accessor {
            &self.accessor_prefixes
        } else {
            &self.mutator_prefixes
        };

        let found = prefixes.iter().find_map(|prefix| {
            let method = class_table::method(class, &format!("{prefix}{uc_first_property}"))?;
            if method.is_static() {
                return None;
            }

            if source == Source::Accessor
                && matches!(
                    method
                        .return_type
                        .as_ref()
                        .map(ToString::to_string)
                        .as_deref(),
                    Some("void" | "never")
                )
            {
                return None;
            }

            let usable = match source {
                Source::Accessor => method.number_of_required_parameters() == 0,
                _ => {
                    method.number_of_parameters() >= 1
                        && method.number_of_required_parameters() <= 1
                }
            };
            usable.then(|| (prefix.clone(), method))
        });

        let Some((prefix, mut method)) = found else {
            return Ok(None);
        };

        let declaring_class = method.class.clone();

        let (tag, prefix) = if source == Source::Accessor {
            ("@return", None)
        } else {
            ("@param", Some(prefix))
        };
        if !method_doc_comment(class, &method).is_some_and(|doc| doc.contains(tag)) {
            if *inherit == Inherit::Yes {
                let member = if source == Source::Accessor {
                    Member::Method(method.clone())
                } else {
                    Member::parameter(method.clone(), 0)
                };
                match self.inherited_doc_block(&member)? {
                    Inheritance::DocBlock(inherited) => {
                        return Ok(Some(Found {
                            doc_block: Some(inherited.doc_block),
                            source: Some(source),
                            prefix,
                            declaring_class: Some(inherited.self_class),
                            inherited: true,
                        }));
                    }
                    Inheritance::None => {}
                    Inheritance::NativeTypeIsMorePrecise => *inherit = Inherit::No,
                }
            } else if let Some(abstract_method) = abstract_trait_method(&method) {
                // a method that implements an abstract trait method uses the docblock of
                // the trait when its own docblock has no tag for the type, for example
                // when PHP gives it the docblock of a "use" statement
                method = abstract_method;
            }
        }

        let context = self.create_from_method(&method)?;

        let raw_doc = method_doc_comment(class, &method);
        let doc_block = match self.create_doc_block(raw_doc.as_deref(), &context) {
            Ok(doc_block) => doc_block,
            Err(e) if is_invalid_argument(&e) => return Ok(None),
            Err(e) if is_runtime_exception(&e) => {
                // Workaround for phpdocumentor/reflection-docblock < 6 not
                // supporting ?Type<...> syntax
                match raw_doc
                    .as_deref()
                    .filter(|raw_doc| truthy(raw_doc))
                    .and_then(|raw_doc| self.nullable_generic_doc_block(raw_doc, &context))
                {
                    Some(doc_block) => doc_block,
                    None => return Ok(None),
                }
            }
            Err(e) => return Err(Exception::Thrown(e)),
        };

        Ok(Some(Found {
            doc_block: Some(Arc::new(doc_block)),
            source: Some(source),
            prefix,
            declaring_class: Some(declaring_class),
            inherited: false,
        }))
    }

    /// `getNullableGenericDocBlock()`: converts `?Type<...>` to
    /// `Type<...>|null`.
    fn nullable_generic_doc_block(&self, raw_doc: &str, context: &DocContext) -> Option<DocBlock> {
        let processed_doc = nullable_generic_doc(raw_doc);
        if raw_doc == processed_doc {
            return None;
        }

        self.doc_block_factory
            .create(&processed_doc, Some(context), None)
            .ok()
    }

    /// The context of the class or trait where the method is written.
    fn create_from_method(&self, method: &MethodInfo) -> Result<DocContext, Exception> {
        class_table::get(&declaring_trait_or_class(method)).map_or_else(
            || Ok(DocContext::default()),
            |entry| self.create_from_reflector(&entry),
        )
    }

    /// `createFromReflector($reflector)`, cached per namespace and file.
    /// When the class's PHP file is not there, its declared use statements
    /// are read in its place.
    fn create_from_reflector(&self, reflector: &ClassEntry) -> Result<DocContext, Exception> {
        let reflection_class = reflection_class(reflector);
        if !reflector.source.uses.is_empty()
            && !reflection_class
                .file_name
                .as_ref()
                .is_some_and(|file| file.is_file())
        {
            return Ok(DocContext::new(
                &reflection_class.namespace_name,
                reflector.source.uses.clone(),
            ));
        }
        let cache_key = format!(
            "{}:{}",
            reflection_class.namespace_name,
            reflector.source.file_name.as_deref().unwrap_or_default()
        );

        if let Some(context) = self
            .contexts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&cache_key)
        {
            return Ok(context.clone());
        }

        let context = self
            .context_factory
            .create_from_reflector(&Reflector::Class(reflection_class))
            .map_err(Exception::Thrown)?;
        self.contexts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(cache_key, context.clone());
        Ok(context)
    }

    /// `getPromotedPropertyDocBlockData()`, cached per class and property.
    fn promoted_property_doc_block_data(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<DocBlockData>, Exception> {
        let property_hash = format!("{class}::{property}");

        if let Some(data) = self.promoted_property_doc_blocks.get(&property_hash) {
            return Ok(data);
        }

        let data = match reflection_property(class, property) {
            Some(reflection_property) if is_promoted(&reflection_property) => {
                self.doc_block_from_property(class, property, None)?
            }
            _ => None,
        };

        self.promoted_property_doc_blocks
            .insert(property_hash, data.clone());
        Ok(data)
    }

    /// `getTypeFromDocBlock()` of what [`Self::find_doc_block`] gives.
    fn type_from_doc_block(&self, found: &Found, class: &str) -> Result<Option<Type>, Exception> {
        let (Some(doc_block), Some(source)) = (&found.doc_block, found.source) else {
            return Ok(None);
        };
        let tag = match source {
            Source::Property => "var",
            Source::Accessor => "return",
            Source::Mutator => "param",
        };

        let mut types = Vec::new();
        let type_context = self.type_context_factory.create_from_class_name(
            class,
            Some(found.declaring_class.as_deref().unwrap_or(class)),
        )?;

        for tag in doc_block.get_tags_by_name(tag) {
            let Some(tag_type) = tag_type(tag) else {
                continue;
            };

            let ty = match self.php_doc_type_helper.get_type(tag_type) {
                Err(Exception::InvalidArgument(_)) => None,
                ty => ty?,
            };
            types.push(match ty {
                Some(ty) => Some(resolve_class_keywords(&ty, &type_context)?),
                None => None,
            });
        }

        let Some(Some(ty)) = types.into_iter().next() else {
            return Ok(None);
        };

        // templates and type aliases are read as class names, so an inherited type that names a class that doesn't exist is ignored
        if found.inherited && has_unknown_class(&ty) {
            return Ok(None);
        }

        if source != Source::Mutator
            || !found
                .prefix
                .as_ref()
                .is_some_and(|prefix| self.array_mutator_prefixes.contains(prefix))
        {
            return Ok(Some(ty));
        }

        Type::list(Some(ty)).map(Some)
    }

    /// `isPromotedProperty()`.
    fn is_promoted_property(class: &str, property: &str) -> bool {
        reflection_property(class, property).is_some_and(|p| is_promoted(&p))
    }
}

impl PropertyDescriptionExtractor for PhpDocExtractor {
    fn get_short_description(
        &self,
        class: &str,
        property: &str,
        _context: &Context,
    ) -> Option<String> {
        if let Ok(Some((doc_block, _))) = self.promoted_property_doc_block_data(class, property)
            && let Some(short_description) = short_description_from_doc_block(&doc_block)
        {
            return Some(short_description);
        }

        let doc_block = self
            .find_doc_block(class, property, Inherit::No)
            .ok()?
            .doc_block?;

        short_description_from_doc_block(&doc_block)
    }

    fn get_long_description(
        &self,
        class: &str,
        property: &str,
        _context: &Context,
    ) -> Option<String> {
        if let Ok(Some((doc_block, _))) = self.promoted_property_doc_block_data(class, property) {
            let contents = doc_block.get_description().render(None).unwrap_or_default();
            if !contents.is_empty() {
                return Some(contents);
            }
        }

        let doc_block = self
            .find_doc_block(class, property, Inherit::No)
            .ok()?
            .doc_block?;

        let contents = doc_block.get_description().render(None).unwrap_or_default();

        (!contents.is_empty()).then_some(contents)
    }
}

impl PropertyTypeExtractor for PhpDocExtractor {
    fn get_type(
        &self,
        class: &str,
        property: &str,
        _context: &Context,
    ) -> Result<Option<Type>, Exception> {
        if let Some((property_doc_block, property_declaring_class)) =
            self.promoted_property_doc_block_data(class, property)?
            && let Some(ty) = self.type_from_doc_block(
                &Found {
                    doc_block: Some(property_doc_block),
                    source: Some(Source::Property),
                    declaring_class: Some(property_declaring_class),
                    ..Found::default()
                },
                class,
            )?
        {
            return Ok(Some(ty));
        }

        let found = self.find_doc_block(class, property, Inherit::Yes)?;
        self.type_from_doc_block(&found, class)
    }
}

impl ConstructorArgumentTypeExtractor for PhpDocExtractor {
    fn get_type_from_constructor(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<Type>, Exception> {
        if let Some(found) = self.doc_block_from_constructor(class, property, Inherit::Yes)?
            && let Some(ty) = self.type_from_doc_block(
                &Found {
                    doc_block: Some(found.doc_block),
                    source: Some(Source::Mutator),
                    prefix: None,
                    declaring_class: Some(found.declaring_class),
                    inherited: found.inherited,
                },
                class,
            )?
        {
            return Ok(Some(ty));
        }

        // the doc block of a promoted property describes the constructor
        // argument, the one of a plain property does not
        if Self::is_promoted_property(class, property) {
            self.get_type(class, property, &Context::default())
        } else {
            Ok(None)
        }
    }
}

impl PropertyDocBlockExtractor for PhpDocExtractor {
    fn get_doc_block(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<Arc<DocBlock>>, Exception> {
        Ok(self.find_doc_block(class, property, Inherit::No)?.doc_block)
    }
}

#[cfg(test)]
mod tests {
    use php2rs_compatibility_tools::value::reflection::ClassInfo;

    use super::*;

    #[test]
    #[expect(non_snake_case, reason = "the test name is PHPUnit's")]
    fn testDocBlocksCacheSizeLimit() {
        let class = "PhpDocExtractorCacheDummy";
        class_table::declare_class(ClassInfo::new(class));
        let extractor = PhpDocExtractor::default();
        for i in 0..2000 {
            let ty = extractor.get_type(class, &format!("unknown{i}"), &Context::default());
            assert_eq!(ty.unwrap(), None);
        }
        assert!(extractor.doc_blocks.len() <= 1001);
        assert!(extractor.promoted_property_doc_blocks.len() <= 1001);
        assert!(
            extractor
                .doc_blocks
                .get(&format!("{class}::unknown1999:inherit"))
                .is_some()
        );
    }
}
