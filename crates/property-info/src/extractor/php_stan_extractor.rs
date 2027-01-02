//! Port of Symfony\Component\PropertyInfo\Extractor\PhpStanExtractor.php:
//! the types and descriptions of properties from their doc comments, parsed
//! with `phpstan-phpdoc-parser`. PHP's reflection is a lookup in
//! [`class_table`], which holds the doc comments.
//!
//! Upstream's constructor checks that phpdocumentor/type-resolver and
//! phpstan/phpdoc-parser are installed; here they are dependencies, so
//! the `LogicException` cannot happen.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info Extractor/PhpStanExtractor.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_compatibility_tools::value::reflection::{MethodInfo, PropertyInfo, Visibility};
use phpdoc_parser::ParserConfig;
use phpdoc_parser::ast::php_doc::{
    ParamTagValueNode, PhpDocChildNode, PhpDocNode, PhpDocTagValueNode,
};
use phpdoc_parser::lexer::{Lexer, TokenKind};
use phpdoc_parser::parser::{
    ConstExprParser, ParserException, PhpDocParser, TokenIterator, TypeParser,
};
use symfony_type_info::class_table::{ClassEntry, ClassKind};
use symfony_type_info::type_context::TypeContext;
use symfony_type_info::type_context_factory::TypeContextFactory;
use symfony_type_info::type_resolver::StringTypeResolver;
use symfony_type_info::{Exception, Type, class_table};

use super::cache::Cache;
use super::reflection_extractor::{
    DEFAULT_ACCESSOR_PREFIXES, DEFAULT_ARRAY_MUTATOR_PREFIXES, DEFAULT_MUTATOR_PREFIXES, ucfirst,
};
use crate::util::php_doc_inheritance::{
    Inheritance, Member, constructor_parameter_of, fits_added_native_type, has_same_native_type,
    is_promoted, overridden_members,
};
use crate::{
    ConstructorArgumentTypeExtractor, Context, PropertyDescriptionExtractor, PropertyTypeExtractor,
};

/// Where a doc block comes from: `PROPERTY`, `ACCESSOR` or `MUTATOR`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Property,
    Accessor,
    Mutator,
}

/// What `getDocBlock()` returns: the doc node, its source, the method
/// prefix, the class or trait where the doc block is written, and the class
/// that `self` means.
#[derive(Debug, Clone, Default)]
struct DocBlock {
    doc_node: Option<Arc<PhpDocNode>>,
    source: Option<Source>,
    prefix: Option<String>,
    declaring_class: Option<String>,
    self_class: Option<String>,
}

/// The property's own doc node and the constructor's.
type DocNodes = (Option<Arc<PhpDocNode>>, Option<Arc<PhpDocNode>>);

/// What `getDocBlockFromProperty()` returns.
struct PropertyDocBlock {
    doc_node: Option<Arc<PhpDocNode>>,
    constructor_doc_node: Option<Arc<PhpDocNode>>,
    source: Source,
    declaring_class: String,
    self_class: String,
}

/// What `getDocBlockFromMethod()` returns.
struct MethodDocBlock {
    doc_node: Arc<PhpDocNode>,
    prefix: String,
    declaring_class: String,
    self_class: String,
}

/// What `getDocBlockFromConstructor()` finds: the `@param` tag of the
/// property, the class or trait where the constructor is written, and the
/// class that declares it.
struct ConstructorDocBlock {
    tag: ParamTagValueNode,
    declaring_class: String,
    self_class: String,
}

/// What `getInheritedDocBlock()` returns.
struct InheritedDocBlock {
    doc_node: Arc<PhpDocNode>,
    source: Source,
    declaring_class: String,
    self_class: String,
}

/// The doc node of a constructor, the class or trait where it is written
/// and the class that declares it.
type ConstructorDocNode = (Arc<PhpDocNode>, String, String);

/// Extracts data using the `PHPStan` parser.
pub struct PhpStanExtractor {
    php_doc_parser: PhpDocParser,
    lexer: Lexer,
    string_type_resolver: Arc<StringTypeResolver>,
    type_context_factory: Arc<TypeContextFactory>,
    doc_blocks: Cache<DocBlock>,
    constructor_doc_blocks: Cache<Option<ConstructorDocNode>>,
    mutator_prefixes: Vec<String>,
    accessor_prefixes: Vec<String>,
    array_mutator_prefixes: Vec<String>,
    allow_private_access: bool,
}

impl fmt::Debug for PhpStanExtractor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PhpStanExtractor")
            .field("mutator_prefixes", &self.mutator_prefixes)
            .field("accessor_prefixes", &self.accessor_prefixes)
            .field("array_mutator_prefixes", &self.array_mutator_prefixes)
            .field("allow_private_access", &self.allow_private_access)
            .finish_non_exhaustive()
    }
}

impl Default for PhpStanExtractor {
    fn default() -> Self {
        Self::new(None, None, None, AccessFilter::AllowPrivate)
    }
}

/// `$allowPrivateAccess`: whether private and protected members count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessFilter {
    /// `true`: every member.
    AllowPrivate,
    /// `false`: public members only.
    PublicOnly,
}

fn strings(prefixes: Option<Vec<String>>, defaults: &[&str]) -> Vec<String> {
    prefixes.unwrap_or_else(|| defaults.iter().map(|&p| p.to_owned()).collect())
}

/// PHP's truthiness of a string: not `""` and not `"0"`.
fn truthy(string: &str) -> bool {
    !string.is_empty() && string != "0"
}

/// `ParserException` as the exception PHP throws.
fn parser_exception(e: &ParserException) -> Exception {
    Exception::Thrown(Thrown::new(
        "PHPStan\\PhpDocParser\\Parser\\ParserException",
        e.get_message(),
        0,
    ))
}

/// `$node instanceof PhpDocTextNode && ('#@+' === $node->text || '#@-' === $node->text)`.
fn is_template_marker(text: &str) -> bool {
    text == "#@+" || text == "#@-"
}

/// `preg_replace('/^#@[+-]{1}/m', '', $string)`.
fn strip_template_markers(string: &str) -> String {
    string
        .split('\n')
        .map(|line| {
            line.strip_prefix("#@+")
                .or_else(|| line.strip_prefix("#@-"))
                .unwrap_or(line)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `getDescriptionsFromDocNode()`: the short and the long description.
///
/// A docblock is split into a template marker, a short description, an
/// optional long description and a tags section. The short description
/// runs until one or more empty lines; the long description until a tag.
fn descriptions(doc_node: &PhpDocNode) -> (Option<String>, Option<String>) {
    let mut short_description = String::new();
    let mut long_description = String::new();
    let mut short_description_completed = false;

    for child in &doc_node.children {
        let PhpDocChildNode::Text(child) = child else {
            break;
        };
        if is_template_marker(&child.text) {
            continue;
        }
        for line in child.text.split('\n') {
            if line.is_empty() && !short_description_completed {
                if truthy(&short_description) {
                    short_description_completed = true;
                }
                continue;
            }
            let description = if short_description_completed {
                &mut long_description
            } else {
                &mut short_description
            };
            description.push('\n');
            description.push_str(line);
        }
    }

    let short_description = strip_template_markers(&short_description)
        .trim_matches('\n')
        .to_owned();
    let long_description = long_description.trim_matches('\n').to_owned();
    (
        truthy(&short_description).then_some(short_description),
        truthy(&long_description).then_some(long_description),
    )
}

/// `getShortDescriptionFromDocNode()`.
fn short_description_from_doc_node(doc_node: &PhpDocNode, property: &str) -> Option<String> {
    if let (Some(short_description), _) = descriptions(doc_node) {
        return Some(short_description);
    }

    let parameter_name = format!("${property}");
    for var in doc_node.get_var_tag_values("@var") {
        if !truthy(&var.description) {
            continue;
        }
        if !var.variable_name.is_empty() && var.variable_name != parameter_name {
            continue;
        }
        return Some(var.description.clone());
    }

    for tag in doc_node.get_tags_by_name("@param") {
        let PhpDocTagValueNode::Param(value) = &tag.value else {
            continue;
        };
        if value.parameter_name != parameter_name {
            continue;
        }
        if truthy(&value.description) {
            return Some(value.description.clone());
        }
    }

    None
}

/// `filterDocBlockParams()`: the first `@param` tag of `$allowedParam`.
fn filter_doc_block_params<'a>(
    doc_node: &'a PhpDocNode,
    allowed_param: &str,
) -> Option<&'a ParamTagValueNode> {
    let parameter_name = format!("${allowed_param}");
    doc_node
        .get_tags_by_name("@param")
        .into_iter()
        .find_map(|tag| match &tag.value {
            PhpDocTagValueNode::Param(value) if value.parameter_name == parameter_name => {
                Some(value)
            }
            _ => None,
        })
}

/// `$docNode->getReturnTagValues()` is not empty.
fn has_return_tag(doc_node: &PhpDocNode) -> bool {
    return_type(doc_node).is_some()
}

/// `$docNode->getReturnTagValues()[0]->type`.
fn return_type(doc_node: &PhpDocNode) -> Option<String> {
    doc_node
        .get_tags_by_name("@return")
        .iter()
        .find_map(|tag| match &tag.value {
            PhpDocTagValueNode::Return(value) => Some(value.r#type.to_string()),
            _ => None,
        })
}

/// `$docNode->getParamTagValues()` is not empty.
fn has_param_tag(doc_node: &PhpDocNode) -> bool {
    doc_node
        .get_tags_by_name("@param")
        .iter()
        .any(|tag| matches!(tag.value, PhpDocTagValueNode::Param(_)))
}

impl From<InheritedDocBlock> for DocBlock {
    fn from(inherited: InheritedDocBlock) -> Self {
        Self {
            doc_node: Some(inherited.doc_node),
            source: Some(inherited.source),
            prefix: None,
            declaring_class: Some(inherited.declaring_class),
            self_class: Some(inherited.self_class),
        }
    }
}

/// `getDeclaringTrait($method)?->name ?? $method->class`: where the method
/// is written.
pub(super) fn declaring_trait_or_class(method: &MethodInfo) -> String {
    class_table::get(&method.class)
        .and_then(|entry| entry.source.method_trait(&method.name).map(str::to_owned))
        .unwrap_or_else(|| method.class.clone())
}

/// The trait of `reflector` that declares `property` with the same doc
/// comment: a class can declare a property of its traits again, with
/// another doc comment.
pub(super) fn trait_of_property<'a>(
    reflector: &'a ClassEntry,
    property: &PropertyInfo,
) -> Option<&'a str> {
    let doc_comment = reflector.source.property_doc_comment(&property.name);
    reflector
        .source
        .traits
        .iter()
        .find(|name| {
            class_table::get(name).is_some_and(|t| {
                t.info.has_property(&property.name)
                    && t.source.property_doc_comment(&property.name) == doc_comment
            })
        })
        .map(String::as_str)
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

impl PhpStanExtractor {
    /// `new PhpStanExtractor($mutatorPrefixes, $accessorPrefixes,
    /// $arrayMutatorPrefixes, $allowPrivateAccess)`; `None` takes
    /// `ReflectionExtractor`'s default prefixes.
    pub fn new(
        mutator_prefixes: Option<Vec<String>>,
        accessor_prefixes: Option<Vec<String>>,
        array_mutator_prefixes: Option<Vec<String>>,
        access: AccessFilter,
    ) -> Self {
        let string_type_resolver = Arc::new(StringTypeResolver::default());
        let type_context_factory = Arc::new(TypeContextFactory::with_string_type_resolver(
            Arc::clone(&string_type_resolver),
            Vec::new(),
        ));
        Self::with_type_resolver(
            mutator_prefixes,
            accessor_prefixes,
            array_mutator_prefixes,
            access,
            string_type_resolver,
            type_context_factory,
        )
    }

    /// `new PhpStanExtractor($mutatorPrefixes, $accessorPrefixes,
    /// $arrayMutatorPrefixes, $allowPrivateAccess, $stringTypeResolver,
    /// $typeContextFactory)`, for example with extra type aliases.
    pub fn with_type_resolver(
        mutator_prefixes: Option<Vec<String>>,
        accessor_prefixes: Option<Vec<String>>,
        array_mutator_prefixes: Option<Vec<String>>,
        access: AccessFilter,
        string_type_resolver: Arc<StringTypeResolver>,
        type_context_factory: Arc<TypeContextFactory>,
    ) -> Self {
        let config = ParserConfig::default();
        let const_expr_parser = ConstExprParser::new(config);
        Self {
            php_doc_parser: PhpDocParser::new(
                config,
                TypeParser::new(config, const_expr_parser.clone()),
                const_expr_parser,
            ),
            lexer: Lexer::new(config),
            type_context_factory,
            string_type_resolver,
            doc_blocks: Cache::default(),
            constructor_doc_blocks: Cache::default(),
            mutator_prefixes: strings(mutator_prefixes, &DEFAULT_MUTATOR_PREFIXES),
            accessor_prefixes: strings(accessor_prefixes, &DEFAULT_ACCESSOR_PREFIXES),
            array_mutator_prefixes: strings(
                array_mutator_prefixes,
                &DEFAULT_ARRAY_MUTATOR_PREFIXES,
            ),
            allow_private_access: access == AccessFilter::AllowPrivate,
        }
    }

    /// `getPhpDocNode()`.
    fn php_doc_node(&self, raw_doc_node: &str) -> Result<Arc<PhpDocNode>, Exception> {
        let mut tokens = TokenIterator::new(self.lexer.tokenize(raw_doc_node), 0);
        let php_doc_node = self
            .php_doc_parser
            .parse(&mut tokens)
            .map_err(|e| parser_exception(&e))?;
        tokens
            .consume_token_type(TokenKind::End)
            .map_err(|e| parser_exception(&e))?;
        Ok(Arc::new(php_doc_node))
    }

    /// `canAccessMemberBasedOnItsVisibility()`.
    fn can_access(&self, visibility: Visibility) -> bool {
        self.allow_private_access || visibility == Visibility::Public
    }

    /// `createTypeContext()`: a type context that reads class names where
    /// the doc block is written, and that resolves `self` to the class using
    /// a trait.
    fn create_type_context(
        &self,
        class: &str,
        declaring_class: Option<&str>,
        self_class: Option<&str>,
    ) -> Result<Arc<TypeContext>, Exception> {
        let type_context = self
            .type_context_factory
            .create_from_class_name(class, declaring_class)?;
        Ok(match self_class {
            Some(self_class) if self_class != type_context.declaring_class_name => {
                Arc::new(TypeContext {
                    declaring_class_name: self_class.to_owned(),
                    ..TypeContext::clone(&type_context)
                })
            }
            _ => type_context,
        })
    }

    /// `getDocBlockFromProperty()`.
    fn doc_block_from_property(
        &self,
        class: &str,
        property: &str,
        self_class: Option<&str>,
    ) -> Result<Option<PropertyDocBlock>, Exception> {
        // A ReflectionProperty instead of $class, to get the parent class
        // if applicable.
        let Some(entry) = class_table::get(class) else {
            return Ok(None);
        };
        let Some(reflection_property) = entry.info.get_property(property) else {
            return Ok(None);
        };
        if !self.can_access(reflection_property.visibility) {
            return Ok(None);
        }

        let Some(reflector) = class_table::get(&reflection_property.class) else {
            return Ok(None);
        };
        let is_trait = reflector.kind == ClassKind::Trait;
        if let Some(trait_name) = trait_of_property(&reflector, reflection_property) {
            let self_class = if is_trait {
                self_class
            } else {
                Some(reflector.info.name.as_str())
            };
            return self.doc_block_from_property(trait_name, property, self_class);
        }

        let php_doc_node = property_doc_comment(reflection_property)
            .filter(|doc| !doc.is_empty())
            .map(|doc| self.php_doc_node(&doc))
            .transpose()?;

        let constructor_php_doc_node = if is_promoted(reflection_property) {
            self.constructor_doc_block(&reflection_property.class)?
                .map(|(doc_node, ..)| doc_node)
        } else {
            None
        };

        let has_var = php_doc_node
            .as_ref()
            .is_some_and(|node| !node.get_tags_by_name("@var").is_empty());
        let source = if !has_var && constructor_php_doc_node.is_some() {
            Source::Mutator
        } else {
            Source::Property
        };

        if php_doc_node.is_none() && constructor_php_doc_node.is_none() {
            return Ok(None);
        }

        Ok(Some(PropertyDocBlock {
            doc_node: php_doc_node,
            constructor_doc_node: constructor_php_doc_node,
            source,
            declaring_class: reflection_property.class.clone(),
            self_class: if is_trait {
                self_class.unwrap_or(class).to_owned()
            } else {
                reflection_property.class.clone()
            },
        }))
    }

    /// `getDocBlockFromMethod()`.
    ///
    /// `inherit` tells whether a method without a type tag of its own
    /// inherits the doc block of the method that it overrides; it becomes
    /// `false` when the native type of the accessor is more precise than
    /// the type that it inherits.
    fn doc_block_from_method(
        &self,
        class: &str,
        uc_first_property: &str,
        source: Source,
        inherit: &mut bool,
    ) -> Result<Option<MethodDocBlock>, Exception> {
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
            let return_type = method.return_type.as_ref().map(ToString::to_string);
            if source == Source::Accessor
                && matches!(return_type.as_deref(), Some("void" | "never"))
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
            (usable && self.can_access(method.visibility)).then_some((prefix, method))
        });

        let Some((prefix, method)) = found else {
            return Ok(None);
        };
        let php_doc_node = method_doc_comment(class, &method)
            .map(|raw_doc_node| self.php_doc_node(&raw_doc_node))
            .transpose()?;

        let has_type = php_doc_node.as_ref().is_some_and(|node| {
            if source == Source::Accessor {
                has_return_tag(node)
            } else {
                has_param_tag(node)
            }
        });
        if *inherit && !has_type {
            let member = if source == Source::Accessor {
                Member::Method(method.clone())
            } else {
                Member::parameter(method.clone(), 0)
            };
            match self.inherited_doc_block(&member)? {
                Inheritance::DocBlock(inherited) => {
                    return Ok(Some(MethodDocBlock {
                        doc_node: inherited.doc_node,
                        prefix: prefix.clone(),
                        declaring_class: inherited.declaring_class,
                        self_class: inherited.self_class,
                    }));
                }
                Inheritance::None => {}
                Inheritance::NativeTypeIsMorePrecise => *inherit = false,
            }
        }

        let Some(doc_node) = php_doc_node else {
            return Ok(None);
        };

        Ok(Some(MethodDocBlock {
            doc_node,
            prefix: prefix.clone(),
            declaring_class: declaring_trait_or_class(&method),
            self_class: method.class.clone(),
        }))
    }

    /// `getDocBlock()`, cached per class and property.
    fn doc_block(&self, class: &str, property: &str) -> Result<DocBlock, Exception> {
        let property_hash = format!("{class}::{property}");
        if let Some(cached) = self.doc_blocks.get(&property_hash) {
            return Ok(cached);
        }

        let uc_first_property = ucfirst(property);
        let mut inherit = true;

        let data = if let Some(found) = self.doc_block_from_property(class, property, None)? {
            let has_var = found
                .doc_node
                .as_ref()
                .is_some_and(|node| !node.get_tags_by_name("@var").is_empty());
            let doc_node = match found.constructor_doc_node {
                Some(constructor_doc_node) if !has_var => Some(constructor_doc_node),
                _ => found.doc_node,
            };
            let has_type = doc_node.as_ref().is_some_and(|node| {
                if found.source == Source::Property {
                    !node.get_var_tag_values("@var").is_empty()
                } else {
                    filter_doc_block_params(node, property).is_some()
                }
            });
            let inherited = if has_type {
                None
            } else {
                self.inherited_doc_block_from_property(class, property)?
            };
            match inherited {
                Some(inherited) => inherited.into(),
                None => DocBlock {
                    doc_node,
                    source: Some(found.source),
                    prefix: None,
                    declaring_class: Some(found.declaring_class),
                    self_class: Some(found.self_class),
                },
            }
        } else if let Some(inherited) = self.inherited_doc_block_from_property(class, property)? {
            inherited.into()
        } else if let Some(found) =
            self.doc_block_from_method(class, &uc_first_property, Source::Accessor, &mut inherit)?
        {
            DocBlock {
                doc_node: Some(found.doc_node),
                source: Some(Source::Accessor),
                prefix: None,
                declaring_class: Some(found.declaring_class),
                self_class: Some(found.self_class),
            }
        } else if let Some(found) =
            self.doc_block_from_method(class, &uc_first_property, Source::Mutator, &mut inherit)?
        {
            DocBlock {
                doc_node: Some(found.doc_node),
                source: Some(Source::Mutator),
                prefix: Some(found.prefix),
                declaring_class: Some(found.declaring_class),
                self_class: Some(found.self_class),
            }
        } else {
            DocBlock::default()
        };

        self.doc_blocks.insert(property_hash, data.clone());
        Ok(data)
    }

    /// `getDocBlockFromConstructor()`.
    fn doc_block_from_constructor(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<ConstructorDocBlock>, Exception> {
        if let Some((php_doc_node, declaring_class, self_class)) =
            self.constructor_doc_block(class)?
            && let Some(tag) = filter_doc_block_params(&php_doc_node, property)
        {
            return Ok(Some(ConstructorDocBlock {
                tag: tag.clone(),
                declaring_class,
                self_class,
            }));
        }

        let Some(parameter) = constructor_parameter_of(class, property) else {
            return Ok(None);
        };
        let Some(inherited) = self.inherited_doc_block(&parameter)?.into_doc_block() else {
            return Ok(None);
        };
        Ok(
            filter_doc_block_params(&inherited.doc_node, property).map(|tag| ConstructorDocBlock {
                tag: tag.clone(),
                declaring_class: inherited.declaring_class.clone(),
                self_class: inherited.self_class.clone(),
            }),
        )
    }

    /// `getConstructorDocBlock()`, cached per class.
    fn constructor_doc_block(&self, class: &str) -> Result<Option<ConstructorDocNode>, Exception> {
        if let Some(cached) = self.constructor_doc_blocks.get(class) {
            return Ok(cached);
        }

        let Some(entry) = class_table::get(class) else {
            return Ok(None);
        };
        let data = match entry.info.constructor() {
            Some(constructor) => method_doc_comment(class, constructor)
                .map(|raw_doc_node| self.php_doc_node(&raw_doc_node))
                .transpose()?
                .map(|doc_node| {
                    (
                        doc_node,
                        declaring_trait_or_class(constructor),
                        constructor.class.clone(),
                    )
                }),
            None => None,
        };

        self.constructor_doc_blocks
            .insert(class.to_owned(), data.clone());
        Ok(data)
    }

    /// `getInheritedDocBlockFromProperty()`.
    fn inherited_doc_block_from_property(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<InheritedDocBlock>, Exception> {
        let Some(reflection_property) =
            class_table::get(class).and_then(|entry| entry.info.get_property(property).cloned())
        else {
            return Ok(None);
        };
        if !self.can_access(reflection_property.visibility) {
            return Ok(None);
        }
        Ok(self
            .inherited_doc_block(&Member::Property(reflection_property))?
            .into_doc_block())
    }

    /// `getInheritedDocBlock()`: the doc block that a member without a type
    /// tag of its own inherits, with the tag to read, the class where the
    /// doc block is written and the class that `self` refers to in it.
    fn inherited_doc_block(
        &self,
        member: &Member,
    ) -> Result<Inheritance<InheritedDocBlock>, Exception> {
        for overridden in overridden_members(member, None) {
            let Some(raw_doc_node) = overridden.member.doc_comment() else {
                continue;
            };
            let doc_node = self.php_doc_node(&raw_doc_node)?;

            // the type of the first tag
            let (doc_type, source) = match &overridden.member {
                Member::Method(_) => (return_type(&doc_node), Source::Accessor),
                Member::Parameter { .. } => (
                    overridden
                        .member
                        .as_parameter()
                        .and_then(|p| filter_doc_block_params(&doc_node, &p.name))
                        .map(|value| value.r#type.to_string()),
                    Source::Mutator,
                ),
                Member::Property(_) => (
                    doc_node
                        .get_var_tag_values("@var")
                        .first()
                        .map(|value| value.r#type.to_string()),
                    Source::Property,
                ),
            };

            let Some(doc_type) = doc_type else {
                continue;
            };
            if !has_same_native_type(member, &overridden.member, &overridden.self_class) {
                return Ok(Inheritance::None);
            }

            let type_context = self.create_type_context(
                member.declaring_class(),
                Some(&overridden.doc_class),
                Some(&overridden.self_class),
            )?;
            let ty = match self
                .string_type_resolver
                .resolve_string(&doc_type, Some(&type_context))
            {
                Ok(ty) => Some(ty),
                Err(Exception::Unsupported(_) | Exception::InvalidArgument(_)) => None,
                Err(error) => return Err(error),
            };

            return Ok(
                if ty.is_none_or(|ty| fits_added_native_type(&ty, member, &overridden.member)) {
                    Inheritance::DocBlock(InheritedDocBlock {
                        doc_node,
                        source,
                        declaring_class: overridden.doc_class,
                        self_class: overridden.self_class,
                    })
                } else {
                    Inheritance::NativeTypeIsMorePrecise
                },
            );
        }

        Ok(Inheritance::None)
    }

    /// `isPromotedProperty()`.
    fn is_promoted_property(class: &str, property: &str) -> bool {
        class_table::get(class)
            .is_some_and(|entry| entry.info.get_property(property).is_some_and(is_promoted))
    }

    /// The doc nodes `getShortDescription()` and `getLongDescription()`
    /// read; a doc comment the parser rejects counts as none.
    fn description_doc_nodes(&self, class: &str, property: &str) -> Option<DocNodes> {
        self.doc_block_from_property(class, property, None)
            .ok()
            .flatten()
            .map(|found| (found.doc_node, found.constructor_doc_node))
    }
}

impl PropertyTypeExtractor for PhpStanExtractor {
    fn get_type(
        &self,
        class: &str,
        property: &str,
        _context: &Context,
    ) -> Result<Option<Type>, Exception> {
        let DocBlock {
            doc_node,
            source,
            prefix,
            declaring_class,
            self_class,
        } = self.doc_block(class, property)?;
        let Some(doc_node) = doc_node else {
            return Ok(None);
        };

        let type_context =
            self.create_type_context(class, declaring_class.as_deref(), self_class.as_deref())?;

        let tag = match source {
            Some(Source::Property) => "@var",
            Some(Source::Accessor) => "@return",
            Some(Source::Mutator) => "@param",
            None => "invalid",
        };

        let parameter_name = format!("${property}");
        let mut types = Vec::new();
        for tag_doc_node in doc_node.get_tags_by_name(tag) {
            let type_node = match &tag_doc_node.value {
                PhpDocTagValueNode::Param(value) => {
                    if prefix.is_none() && value.parameter_name != parameter_name {
                        continue;
                    }
                    &value.r#type
                }
                PhpDocTagValueNode::Return(value) => &value.r#type,
                PhpDocTagValueNode::Var(value) => &value.r#type,
                _ => continue,
            };

            match self
                .string_type_resolver
                .resolve_string(&type_node.to_string(), Some(&type_context))
            {
                Ok(ty) => types.push(ty),
                Err(Exception::Unsupported(_) | Exception::InvalidArgument(_)) => {}
                Err(error) => return Err(error),
            }
        }

        let Some(ty) = types.into_iter().next() else {
            return Ok(None);
        };

        if !prefix
            .as_ref()
            .is_some_and(|prefix| self.array_mutator_prefixes.contains(prefix))
        {
            return Ok(Some(ty));
        }

        Type::list(Some(ty)).map(Some)
    }
}

impl ConstructorArgumentTypeExtractor for PhpStanExtractor {
    fn get_type_from_constructor(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<Type>, Exception> {
        let Some(found) = self.doc_block_from_constructor(class, property)? else {
            // The doc block of a promoted property describes the
            // constructor argument, the one of a plain property does not.
            return if Self::is_promoted_property(class, property) {
                self.get_type(class, property, &Context::default())
            } else {
                Ok(None)
            };
        };

        let type_context =
            self.create_type_context(class, Some(&found.declaring_class), Some(&found.self_class))?;

        match self
            .string_type_resolver
            .resolve_string(&found.tag.r#type.to_string(), Some(&type_context))
        {
            Ok(ty) => Ok(Some(ty)),
            Err(Exception::Unsupported(_) | Exception::InvalidArgument(_)) => Ok(None),
            Err(error) => Err(error),
        }
    }
}

impl PropertyDescriptionExtractor for PhpStanExtractor {
    fn get_short_description(
        &self,
        class: &str,
        property: &str,
        _context: &Context,
    ) -> Option<String> {
        let (doc_node, constructor_doc_node) = self.description_doc_nodes(class, property)?;

        if let Some(short_description) = doc_node
            .as_deref()
            .and_then(|node| short_description_from_doc_node(node, property))
        {
            return Some(short_description);
        }

        constructor_doc_node
            .as_deref()
            .and_then(|node| short_description_from_doc_node(node, property))
    }

    fn get_long_description(
        &self,
        class: &str,
        property: &str,
        _context: &Context,
    ) -> Option<String> {
        let (doc_node, constructor_doc_node) = self.description_doc_nodes(class, property)?;

        if let Some(long_description) = doc_node.as_deref().and_then(|node| descriptions(node).1) {
            return Some(long_description);
        }

        constructor_doc_node
            .as_deref()
            .and_then(|node| descriptions(node).1)
    }
}

#[cfg(test)]
mod tests {
    use php2rs_compatibility_tools::value::reflection::ClassInfo;

    use super::*;

    #[test]
    #[expect(non_snake_case, reason = "the test name is PHPUnit's")]
    fn testDocBlocksCacheSizeLimit() {
        let class = "PhpStanExtractorCacheDummy";
        class_table::declare_class(ClassInfo::new(class));
        let extractor = PhpStanExtractor::default();
        for i in 0..2000 {
            let ty = extractor.get_type(class, &format!("unknown{i}"), &Context::default());
            assert_eq!(ty.unwrap(), None);
        }
        assert!(extractor.doc_blocks.len() <= 1001);
        assert!(
            extractor
                .doc_blocks
                .get(&format!("{class}::unknown1999"))
                .is_some()
        );
    }
}
