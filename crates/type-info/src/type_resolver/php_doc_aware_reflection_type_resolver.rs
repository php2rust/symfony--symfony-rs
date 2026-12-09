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
use super::string_type_resolver::parser_exception;
use crate::reflection::{Function, Subject};
use crate::type_context::TypeContext;
use crate::type_context_factory::TypeContextFactory;
use crate::{Exception, Type, class_table};

/// Resolves the type of a property, a parameter or a function from its
/// `@var`, `@param` or `@return` tag, else from its declared type.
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

impl TypeResolverInterface for PhpDocAwareReflectionTypeResolver {
    fn resolve(
        &self,
        subject: &Subject<'_>,
        type_context: Option<&TypeContext>,
    ) -> Result<Type, Exception> {
        let (doc_comments, name): (Vec<(&str, Option<String>)>, &str) = match subject {
            Subject::Property(property) => {
                let entry = class_table::get(&property.class);
                let doc = entry.as_ref().and_then(|e| {
                    e.source
                        .property_doc_comment(&property.name)
                        .map(str::to_owned)
                });
                let promoted = entry
                    .as_ref()
                    .is_some_and(|e| e.source.promoted_properties.contains(&property.name));
                let mut docs = vec![("@var", doc)];
                if promoted {
                    let constructor_doc = entry.as_ref().and_then(|e| {
                        e.source
                            .method_doc_comment("__construct")
                            .map(str::to_owned)
                    });
                    docs.push(("@param", constructor_doc));
                }
                (docs, &property.name)
            }
            Subject::Parameter {
                function,
                parameter,
            } => (
                vec![("@param", function_doc_comment(*function))],
                &parameter.name,
            ),
            Subject::Function(function) => (
                vec![("@return", function_doc_comment(*function))],
                &function.info().name,
            ),
            _ => {
                return Err(Exception::unsupported(
                    format!(
                        "Expected subject to be a \"ReflectionProperty\", a \"ReflectionParameter\" or a \"ReflectionFunctionAbstract\", \"{}\" given.",
                        subject.debug_type()
                    ),
                    subject.debug_type(),
                    None,
                ));
            }
        };

        let created;
        let type_context = if type_context.is_some() {
            type_context
        } else {
            created = self.type_context_factory.create_from_reflection(subject)?;
            created.as_ref()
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
                return self
                    .string_type_resolver
                    .resolve(&Subject::String(&type_string), type_context);
            }
        }

        self.reflection_type_resolver.resolve(subject, None)
    }
}
