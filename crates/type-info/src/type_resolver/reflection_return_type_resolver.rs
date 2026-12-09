//! Port of Symfony\Component\TypeInfo\TypeResolver\ReflectionReturnTypeResolver.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info TypeResolver/ReflectionReturnTypeResolver.php

use std::sync::Arc;

use crate::reflection::Subject;
use crate::type_context::TypeContext;
use crate::type_context_factory::TypeContextFactory;
use crate::type_resolver::reflection_type_resolver::type_subject;
use crate::type_resolver::{ReflectionTypeResolver, TypeResolverInterface};
use crate::{Exception, Type, class_table};

/// Resolves the return type of a function or method reflection.
pub struct ReflectionReturnTypeResolver {
    reflection_type_resolver: Arc<ReflectionTypeResolver>,
    type_context_factory: Arc<TypeContextFactory>,
}

impl ReflectionReturnTypeResolver {
    pub const fn new(
        reflection_type_resolver: Arc<ReflectionTypeResolver>,
        type_context_factory: Arc<TypeContextFactory>,
    ) -> Self {
        Self {
            reflection_type_resolver,
            type_context_factory,
        }
    }
}

impl TypeResolverInterface for ReflectionReturnTypeResolver {
    fn resolve(
        &self,
        subject: &Subject<'_>,
        type_context: Option<&TypeContext>,
    ) -> Result<Type, Exception> {
        let Subject::Function(function) = subject else {
            return Err(Exception::unsupported(
                format!(
                    "Expected subject to be a \"ReflectionFunctionAbstract\", \"{}\" given.",
                    subject.debug_type()
                ),
                subject.debug_type(),
                None,
            ));
        };
        let created;
        let type_context = if type_context.is_some() {
            type_context
        } else {
            created = self.type_context_factory.create_from_reflection(subject)?;
            created.as_ref()
        };
        let info = function.info();
        let tentative = match (&info.return_type, function.declaring_class()) {
            (None, Some(class)) => class_table::get(class)
                .and_then(|e| e.source.tentative_return_type(&info.name).cloned()),
            _ => None,
        };
        match self.reflection_type_resolver.resolve(
            &type_subject(info.return_type.as_ref().or(tentative.as_ref())),
            type_context,
        ) {
            Err(e @ Exception::Unsupported(_)) => {
                let path = match type_context {
                    Some(context) => format!("{}::{}()", context.called_class_name, info.name),
                    None => format!("{}()", info.name),
                };
                Err(Exception::unsupported(
                    format!("Cannot resolve type for \"{path}\"."),
                    subject.debug_type(),
                    Some(e),
                ))
            }
            other => other,
        }
    }
}
