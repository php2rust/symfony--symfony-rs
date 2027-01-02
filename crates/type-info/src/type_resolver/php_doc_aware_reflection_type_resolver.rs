//! Port of Symfony\Component\TypeInfo\TypeResolver\PhpDocAwareReflectionTypeResolver.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info TypeResolver/PhpDocAwareReflectionTypeResolver.php

use std::sync::Arc;

use phpdoc_parser::ParserConfig;
use phpdoc_parser::ast::php_doc::PhpDocTagValueNode;
use phpdoc_parser::lexer::Lexer;
use phpdoc_parser::parser::{ConstExprParser, PhpDocParser, TokenIterator, TypeParser};

use super::TypeResolverInterface;
use super::overridden_members::{Member, Source};
use super::string_type_resolver::parser_exception;
use crate::reflection::{Function, Subject};
use crate::type_context::TypeContext;
use crate::type_context_factory::{TypeContextFactory, is_component_exception};
use crate::{Exception, Type, TypeIdentifier, class_table};

/// Resolves the type of a property, a parameter or a function from its
/// `@var`, `@param` or `@return` tag, else from the tag of a member that it
/// overrides or implements, else from its declared type.
pub struct PhpDocAwareReflectionTypeResolver {
    reflection_type_resolver: Arc<dyn TypeResolverInterface>,
    string_type_resolver: Arc<dyn TypeResolverInterface>,
    type_context_factory: Arc<TypeContextFactory>,
    php_doc_parser: PhpDocParser,
    lexer: Lexer,
}

impl PhpDocAwareReflectionTypeResolver {
    /// `new PhpDocAwareReflectionTypeResolver($reflectionTypeResolver,
    /// $stringTypeResolver, $typeContextFactory)`.
    pub fn new(
        reflection_type_resolver: Arc<dyn TypeResolverInterface>,
        string_type_resolver: Arc<dyn TypeResolverInterface>,
        type_context_factory: Arc<TypeContextFactory>,
    ) -> Self {
        let config = ParserConfig::default();
        let const_expr_parser = ConstExprParser::new(config);
        Self {
            reflection_type_resolver,
            string_type_resolver,
            type_context_factory,
            php_doc_parser: PhpDocParser::new(
                config,
                TypeParser::new(config, const_expr_parser.clone()),
                const_expr_parser,
            ),
            lexer: Lexer::new(config),
        }
    }
}

/// `getDocComment()` of a method or function, by its declaring class.
fn function_doc_comment(function: Function<'_>) -> Option<String> {
    let method = function.info();
    class_table::get(&method.class)
        .and_then(|e| e.source.method_doc_comment(&method.name).map(str::to_owned))
}

/// The name of a tag, and the doc comment that can hold it.
type TagComment = (&'static str, Option<String>);

/// The doc comments that can hold the tag of a subject, with the names of
/// their tags, and the name of the subject; `None` for a subject that has
/// no doc comment.
fn doc_comments<'a>(subject: &Subject<'a>) -> Option<(Vec<TagComment>, &'a str)> {
    match subject {
        Subject::Property(property) => {
            let entry = class_table::get(&property.class);
            let source = entry.as_ref().map(|e| &e.source);
            let doc = source.and_then(|s| s.property_doc_comment(&property.name));
            let mut docs = vec![("@var", doc.map(str::to_owned))];
            if source.is_some_and(|s| s.promoted_properties.contains(&property.name)) {
                let constructor_doc = source.and_then(|s| s.method_doc_comment("__construct"));
                docs.push(("@param", constructor_doc.map(str::to_owned)));
            }
            Some((docs, &property.name))
        }
        Subject::Parameter {
            function,
            parameter,
        } => Some((
            vec![("@param", function_doc_comment(*function))],
            &parameter.name,
        )),
        Subject::Function(function) => Some((
            vec![("@return", function_doc_comment(*function))],
            &function.info().name,
        )),
        _ => None,
    }
}

/// `addNativeNull()`: a `PHPDoc` type is nullable when the native type is.
fn add_native_null(ty: Type, subject: &Subject<'_>) -> Result<Type, Exception> {
    let native_type = match subject {
        Subject::Property(property) => property.ty.as_ref(),
        Subject::Parameter { parameter, .. } => parameter.ty.as_ref(),
        Subject::Function(function) => function.info().return_type.as_ref(),
        _ => None,
    };
    let adds_null = native_type.is_some_and(|t| t.allows_null() && "mixed" != t.to_string());
    if !adds_null
        || ty.is_identified_by(&[TypeIdentifier::Never.into(), TypeIdentifier::Void.into()])
    {
        return Ok(ty);
    }
    Type::nullable(ty)
}

impl PhpDocAwareReflectionTypeResolver {
    /// `getTagValue()`: the type in the subject's own tag.
    fn tag_value(&self, subject: &Subject<'_>) -> Result<Option<String>, Exception> {
        let Some((doc_comments, name)) = doc_comments(subject) else {
            return Ok(None);
        };
        for (tag_name, doc_comment) in doc_comments {
            let Some(doc_comment) = doc_comment.filter(|d| !d.is_empty()) else {
                continue;
            };

            let mut tokens = TokenIterator::new(self.lexer.tokenize(&doc_comment), 0);
            let doc_node = self
                .php_doc_parser
                .parse(&mut tokens)
                .map_err(|e| parser_exception(&e))?;

            for tag in doc_node.get_tags_by_name(tag_name) {
                let type_string = match (&tag.value, tag_name) {
                    (PhpDocTagValueNode::Var(value), "@var") => value.to_string(),
                    (PhpDocTagValueNode::Param(value), "@param")
                        if value.parameter_name == format!("${name}") =>
                    {
                        value.to_string()
                    }
                    (PhpDocTagValueNode::Return(value), "@return") => value.to_string(),
                    _ => continue,
                };
                return Ok(Some(type_string));
            }
        }
        Ok(None)
    }

    /// `resolveInheritedType()`: the `PHPDoc` type that a member without a tag
    /// of its own inherits from the members that it overrides or implements,
    /// like `PHPStan` does.
    ///
    /// The type is read where its doc comment is written, and it applies
    /// only when the member has the same native type as the member it comes
    /// from, or when that member has no native type.
    fn resolve_inherited_type(
        &self,
        subject: &Subject<'_>,
        type_context: Option<&TypeContext>,
    ) -> Result<Option<Type>, Exception> {
        let Some(member) = Member::of(subject) else {
            return Ok(None);
        };
        for source in member.overridden_members() {
            let Some(tag_value) = self.tag_value(&source.member.as_subject())? else {
                continue;
            };
            if !member.has_same_native_type(&source.member, &source.self_class) {
                return Ok(None);
            }
            let called_class =
                type_context.map_or_else(|| member.declaring_class(), |c| &c.called_class_name);
            return match self.resolve_in_source(&tag_value, &source, called_class) {
                Ok(ty) => Ok(member
                    .fits_added_native_type(&ty, &source.member)
                    .then_some(ty)),
                // unlike an own tag, an inherited tag that cannot be
                // resolved falls back to the native type
                Err(e) if is_component_exception(&e) => Ok(None),
                Err(e) => Err(e),
            };
        }
        Ok(None)
    }

    /// The type of a tag, in the context of the member that has it.
    fn resolve_in_source(
        &self,
        tag_value: &str,
        source: &Source,
        called_class: &str,
    ) -> Result<Type, Exception> {
        let source_type_context = self
            .type_context_factory
            .create_from_reflection(&source.member.as_subject())?
            .unwrap_or_else(|| TypeContext::new(called_class, &source.self_class));
        let inherited = self
            .type_context_factory
            .create_from_class_name(called_class, Some(&source.doc_class))?;
        let type_context = TypeContext {
            called_class_name: called_class.to_owned(),
            declaring_class_name: source.self_class.clone(),
            inherited_template_types: inherited.inherited_template_types.clone(),
            ..source_type_context
        };
        self.string_type_resolver
            .resolve(&Subject::String(tag_value), Some(&type_context))
    }
}

impl TypeResolverInterface for PhpDocAwareReflectionTypeResolver {
    fn resolve(
        &self,
        subject: &Subject<'_>,
        type_context: Option<&TypeContext>,
    ) -> Result<Type, Exception> {
        if !matches!(
            subject,
            Subject::Property(_) | Subject::Parameter { .. } | Subject::Function(_)
        ) {
            return Err(Exception::unsupported(
                format!(
                    "Expected subject to be a \"ReflectionProperty\", a \"ReflectionParameter\" or a \"ReflectionFunctionAbstract\", \"{}\" given.",
                    subject.debug_type()
                ),
                subject.debug_type(),
                None,
            ));
        }

        let created;
        let type_context = if type_context.is_some() {
            type_context
        } else {
            created = self.type_context_factory.create_from_reflection(subject)?;
            created.as_ref()
        };

        if let Some(tag_value) = self.tag_value(subject)? {
            let ty = self
                .string_type_resolver
                .resolve(&Subject::String(&tag_value), type_context)?;
            return add_native_null(ty, subject);
        }
        if let Some(ty) = self.resolve_inherited_type(subject, type_context)? {
            return add_native_null(ty, subject);
        }
        self.reflection_type_resolver.resolve(subject, None)
    }
}
