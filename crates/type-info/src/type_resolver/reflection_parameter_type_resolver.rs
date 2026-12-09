//! Port of Symfony\Component\TypeInfo\TypeResolver\ReflectionParameterTypeResolver.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info TypeResolver/ReflectionParameterTypeResolver.php

use std::sync::Arc;

use crate::reflection::Subject;
use crate::type_context::TypeContext;
use crate::type_context_factory::TypeContextFactory;
use crate::type_resolver::reflection_type_resolver::type_subject;
use crate::type_resolver::{ReflectionTypeResolver, TypeResolverInterface};
use crate::{Exception, Type};

/// Resolves the type of a parameter reflection.
pub struct ReflectionParameterTypeResolver {
    reflection_type_resolver: Arc<ReflectionTypeResolver>,
    type_context_factory: Arc<TypeContextFactory>,
}

impl ReflectionParameterTypeResolver {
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

impl TypeResolverInterface for ReflectionParameterTypeResolver {
    fn resolve(
        &self,
        subject: &Subject<'_>,
        type_context: Option<&TypeContext>,
    ) -> Result<Type, Exception> {
        let Subject::Parameter {
            function,
            parameter,
        } = subject
        else {
            return Err(Exception::unsupported(
                format!(
                    "Expected subject to be a \"ReflectionParameter\", \"{}\" given.",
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
        match self
            .reflection_type_resolver
            .resolve(&type_subject(parameter.ty.as_ref()), type_context)
        {
            Err(e @ Exception::Unsupported(_)) => {
                let path = match type_context {
                    Some(context) => format!(
                        "{}::{}(${})",
                        context.called_class_name,
                        function.name(),
                        parameter.name
                    ),
                    None => format!("{}(${})", function.name(), parameter.name),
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
