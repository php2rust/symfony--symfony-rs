//! Port of Symfony\Component\TypeInfo\TypeResolver\TypeResolverInterface.php
//! and TypeResolver.php: resolvers of types from reflection and strings,
//! and the resolver that picks one by the subject's kind.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info TypeResolver/TypeResolverInterface.php TypeResolver/TypeResolver.php

mod overridden_members;
mod php_doc_aware_reflection_type_resolver;
mod reflection_parameter_type_resolver;
mod reflection_property_type_resolver;
mod reflection_return_type_resolver;
mod reflection_type_resolver;
mod string_type_resolver;

use std::sync::Arc;

pub use php_doc_aware_reflection_type_resolver::PhpDocAwareReflectionTypeResolver;
pub use reflection_parameter_type_resolver::ReflectionParameterTypeResolver;
pub use reflection_property_type_resolver::ReflectionPropertyTypeResolver;
pub use reflection_return_type_resolver::ReflectionReturnTypeResolver;
pub use reflection_type_resolver::ReflectionTypeResolver;
pub use string_type_resolver::StringTypeResolver;

use crate::reflection::Subject;
use crate::type_context::TypeContext;
use crate::type_context_factory::TypeContextFactory;
use crate::{Exception, Type};

/// `TypeResolverInterface`: resolves the type of a subject, or fails
/// with an `UnsupportedException`.
pub trait TypeResolverInterface: Send + Sync {
    fn resolve(
        &self,
        subject: &Subject<'_>,
        type_context: Option<&TypeContext>,
    ) -> Result<Type, Exception>;
}

/// The key of the resolver for a subject: `ReflectionType` for any
/// reflected type, `ReflectionFunctionAbstract` for a function or a
/// method, else the subject's class or `get_debug_type()`.
pub const STRING: &str = "string";
pub const REFLECTION_TYPE: &str = "ReflectionType";
pub const REFLECTION_PARAMETER: &str = "ReflectionParameter";
pub const REFLECTION_PROPERTY: &str = "ReflectionProperty";
pub const REFLECTION_FUNCTION_ABSTRACT: &str = "ReflectionFunctionAbstract";

/// Resolves the type of a subject with the nested resolver for the
/// subject's kind.
pub struct TypeResolver {
    resolvers: Vec<(String, Arc<dyn TypeResolverInterface>)>,
}

impl TypeResolver {
    /// `new TypeResolver($resolvers)`: the resolvers by subject kind.
    pub const fn new(resolvers: Vec<(String, Arc<dyn TypeResolverInterface>)>) -> Self {
        Self { resolvers }
    }

    /// `TypeResolver::create($resolvers)`: by default the reflection
    /// resolvers, the string resolver, and the `PHPDoc` aware resolvers
    /// around the reflection ones (phpstan/phpdoc-parser is installed).
    pub fn create(resolvers: Option<Vec<(String, Arc<dyn TypeResolverInterface>)>>) -> Self {
        let resolvers = resolvers.unwrap_or_else(|| {
            let string_type_resolver = Arc::new(StringTypeResolver::default());
            let type_context_factory = Arc::new(TypeContextFactory::with_string_type_resolver(
                Arc::clone(&string_type_resolver),
                Vec::new(),
            ));
            let reflection_type_resolver = Arc::new(ReflectionTypeResolver);
            let php_doc_aware = |resolver: Arc<dyn TypeResolverInterface>| {
                Arc::new(PhpDocAwareReflectionTypeResolver::new(
                    resolver,
                    Arc::clone(&string_type_resolver) as Arc<dyn TypeResolverInterface>,
                    Arc::clone(&type_context_factory),
                )) as Arc<dyn TypeResolverInterface>
            };
            vec![
                (
                    REFLECTION_TYPE.to_owned(),
                    Arc::clone(&reflection_type_resolver) as Arc<dyn TypeResolverInterface>,
                ),
                (
                    REFLECTION_PARAMETER.to_owned(),
                    php_doc_aware(Arc::new(ReflectionParameterTypeResolver::new(
                        Arc::clone(&reflection_type_resolver),
                        Arc::clone(&type_context_factory),
                    ))),
                ),
                (
                    REFLECTION_PROPERTY.to_owned(),
                    php_doc_aware(Arc::new(ReflectionPropertyTypeResolver::new(
                        Arc::clone(&reflection_type_resolver),
                        Arc::clone(&type_context_factory),
                    ))),
                ),
                (
                    REFLECTION_FUNCTION_ABSTRACT.to_owned(),
                    php_doc_aware(Arc::new(ReflectionReturnTypeResolver::new(
                        Arc::clone(&reflection_type_resolver),
                        Arc::clone(&type_context_factory),
                    ))),
                ),
                (
                    STRING.to_owned(),
                    Arc::clone(&string_type_resolver) as Arc<dyn TypeResolverInterface>,
                ),
            ]
        });
        Self::new(resolvers)
    }

    fn subject_type(subject: &Subject<'_>) -> String {
        match subject {
            Subject::Type(_) => REFLECTION_TYPE.to_owned(),
            Subject::Function(_) => REFLECTION_FUNCTION_ABSTRACT.to_owned(),
            other => other.debug_type(),
        }
    }
}

impl TypeResolverInterface for TypeResolver {
    fn resolve(
        &self,
        subject: &Subject<'_>,
        type_context: Option<&TypeContext>,
    ) -> Result<Type, Exception> {
        let subject_type = Self::subject_type(subject);
        let Some((_, resolver)) = self.resolvers.iter().find(|(key, _)| *key == subject_type)
        else {
            if subject_type == STRING {
                return Err(Exception::unsupported(
                    "Cannot find any resolver for \"string\" type. Try running \"composer require phpstan/phpdoc-parser\".",
                    subject.debug_type(),
                    None,
                ));
            }
            return Err(Exception::unsupported(
                format!("Cannot find any resolver for \"{subject_type}\" type."),
                subject.debug_type(),
                None,
            ));
        };
        resolver.resolve(subject, type_context)
    }
}
