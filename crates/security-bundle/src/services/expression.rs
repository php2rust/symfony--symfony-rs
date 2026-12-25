//! The constructors of the expression services of `security.php`: the
//! security `ExpressionLanguage`, `ExpressionVoter` and the
//! `RoleHierarchy` it reads, `ExpressionCacheWarmer`, and the
//! `Expression`s of `access_control`'s `allow_if` that the voter and the
//! warmer get.
//!
//! `ExpressionLanguage`'s cache pool only keeps parsed expressions: the
//! language parses each one again without it.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::value::Thrown;
use php_value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_expression_language::expression::Expression;
use symfony_expression_language::syntax_error::Error as SyntaxError;
use symfony_http_kernel::services::argument;
use symfony_security_core::authorization::expression_language::{
    EXPRESSION_LANGUAGE, Evaluate, ExpressionLanguageObject, expression_language,
};
use symfony_security_core::authorization::voter::VoterInterface;
use symfony_security_core::authorization::voter::expression_voter::{
    EXPRESSION_VOTER, ExpressionVoter,
};
use symfony_security_core::role::{RoleHierarchy, RoleHierarchyInterface};

use super::lazy::Iterable;
use super::object::ServiceObject;
use super::{
    VOTER_INTERFACES, add, authorization_checker_of, iterable, optional, required, token_checks,
    type_error,
};
use crate::cache_warmer::{ExpressionCacheWarmer, ParseExpression};

/// `Symfony\Component\Security\Core\Role\RoleHierarchy`.
const ROLE_HIERARCHY: &str = "Symfony\\Component\\Security\\Core\\Role\\RoleHierarchy";

/// `Symfony\Component\Security\Core\Role\RoleHierarchyInterface`.
const ROLE_HIERARCHY_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Role\\RoleHierarchyInterface";

/// `Symfony\Bundle\SecurityBundle\CacheWarmer\ExpressionCacheWarmer`.
const EXPRESSION_CACHE_WARMER: &str =
    "Symfony\\Bundle\\SecurityBundle\\CacheWarmer\\ExpressionCacheWarmer";

/// The interfaces of `ExpressionCacheWarmer`.
const CACHE_WARMER_INTERFACES: &[&str] = &[
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface",
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\WarmableInterface",
];

/// The security `ExpressionLanguage` service, as the warmer parses with
/// it.
struct Parser(Arc<dyn Evaluate>);

impl ParseExpression for Parser {
    fn parse(&self, expression: &Expression, names: &[&str]) -> Result<(), SyntaxError> {
        let names = PhpArray::list(names.iter().map(|&name| Value::from(name)));
        self.0.parse(expression, &names)
    }
}

/// `ExpressionCacheWarmer` as the container makes it: its iterable of
/// expressions is iterated when it warms up, as PHP's `foreach` does.
struct LazyExpressionCacheWarmer {
    expressions: Iterable,
    language: Arc<dyn Evaluate>,
}

impl LazyExpressionCacheWarmer {
    /// `warmUp($cacheDir, $buildDir)`.
    fn warm_up(&self, arguments: &[Value]) -> Result<Value, Thrown> {
        let mut expressions = Vec::new();
        for value in self
            .expressions
            .values()
            .map_err(|e| symfony_http_kernel::exception::to_thrown(&e))?
        {
            // `$expression` is a string or an `Expression`.
            let expression = match Expression::of(&value) {
                Some(expression) => expression.clone(),
                None => Expression::new(value.to_php_string().unwrap_or_default()),
            };
            expressions.push(expression);
        }
        let string = |value: Option<&Value>| {
            value.filter(|v| !v.is_null()).map(|v| {
                v.to_php_string()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            })
        };
        let cache_dir = string(arguments.first()).unwrap_or_default();
        let build_dir = string(arguments.get(1));
        ExpressionCacheWarmer::new(expressions, Arc::new(Parser(Arc::clone(&self.language))))
            .warm_up(&cache_dir, build_dir.as_deref())
            .map(|classes| Value::Array(PhpArray::list(classes.into_iter().map(Value::from))))
            .map_err(|e| Thrown::new(e.class().name(), e.message().clone(), 0))
    }
}

/// The methods PHP calls on the warmer.
const WARMER_METHODS: &[super::object::Method<LazyExpressionCacheWarmer>] = &[
    ("warmUp", |warmer, arguments| warmer.warm_up(arguments)),
    ("isOptional", |_, _| {
        Ok(Value::Bool(ExpressionCacheWarmer::is_optional()))
    }),
];

/// The role hierarchy a value holds.
pub fn role_hierarchy_of(value: &Value) -> Option<Arc<dyn RoleHierarchyInterface>> {
    ServiceObject::<dyn RoleHierarchyInterface>::of(value)
}

/// `array<string, list<string>>`: each role and the roles it includes.
fn hierarchy(value: &Value) -> Vec<(String, Vec<String>)> {
    let Some(array) = value.as_array() else {
        return Vec::new();
    };
    array
        .iter()
        .map(|(role, roles)| {
            let roles = roles.as_array().map_or_else(Vec::new, |roles| {
                roles
                    .values()
                    .map(|role| {
                        role.to_php_string()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned()
                    })
                    .collect()
            });
            (String::from_utf8_lossy(&role.bytes()).into_owned(), roles)
        })
        .collect()
}

/// Declares the constructors to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add(registry, ROLE_HIERARCHY, |arguments| {
        let value = argument(arguments, 0, "hierarchy");
        if value.as_array().is_none() {
            return Err(type_error(ROLE_HIERARCHY, 0, "hierarchy", "array", &value));
        }
        Ok(ServiceObject::value(
            ROLE_HIERARCHY,
            &[ROLE_HIERARCHY_INTERFACE],
            Arc::new(RoleHierarchy::new(hierarchy(&value))) as Arc<dyn RoleHierarchyInterface>,
        ))
    });
    add(registry, EXPRESSION_LANGUAGE, |_| {
        let language = expression_language(None, &[]).map_err(|e| {
            Error::new(
                ErrorKind::Other(e.class().name().to_owned()),
                e.message().to_string_lossy().into_owned(),
            )
        })?;
        Ok(ExpressionLanguageObject::value(Arc::new(language)))
    });
    // `new Expression($expression)`.
    add(registry, Expression::CLASS, |arguments: &PhpArray| {
        let expression = argument(arguments, 0, "expression");
        Ok(Expression::object(
            expression.to_php_string().unwrap_or_default(),
        ))
    });
    add(registry, EXPRESSION_CACHE_WARMER, |arguments: &PhpArray| {
        let expressions = iterable(arguments, EXPRESSION_CACHE_WARMER, 0, "expressions")?;
        let language = required(
            arguments,
            EXPRESSION_CACHE_WARMER,
            1,
            "expressionLanguage",
            EXPRESSION_LANGUAGE,
            ExpressionLanguageObject::of,
        )?;
        Ok(ServiceObject::with_methods(
            EXPRESSION_CACHE_WARMER,
            CACHE_WARMER_INTERFACES,
            Arc::new(LazyExpressionCacheWarmer {
                expressions,
                language,
            }),
            WARMER_METHODS,
        ))
    });
    add(registry, EXPRESSION_VOTER, |arguments: &PhpArray| {
        let language = required(
            arguments,
            EXPRESSION_VOTER,
            0,
            "expressionLanguage",
            EXPRESSION_LANGUAGE,
            ExpressionLanguageObject::of,
        )?;
        let trust_resolver = argument(arguments, 1, "trustResolver");
        let trust_resolver = (!trust_resolver.is_null()).then_some(trust_resolver);
        let auth_checker = argument(arguments, 2, "authChecker");
        if authorization_checker_of(&auth_checker).is_none() {
            return Err(type_error(
                EXPRESSION_VOTER,
                2,
                "authChecker",
                "Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationCheckerInterface",
                &auth_checker,
            ));
        }
        let role_hierarchy = optional(
            arguments,
            EXPRESSION_VOTER,
            3,
            "roleHierarchy",
            ROLE_HIERARCHY_INTERFACE,
            role_hierarchy_of,
        )?;
        let mut voter =
            ExpressionVoter::new(language, trust_resolver, auth_checker, role_hierarchy);
        if let Some((manager, storage)) = token_checks(arguments, EXPRESSION_VOTER, 4)? {
            voter = voter.deciding_for_the_token(manager, storage);
        }
        Ok(ServiceObject::value(
            EXPRESSION_VOTER,
            VOTER_INTERFACES,
            Arc::new(voter) as Arc<dyn VoterInterface>,
        ))
    });
}
