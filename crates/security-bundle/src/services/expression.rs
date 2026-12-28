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

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_dependency_injection::service_object::ServiceObject as PlainObject;
use symfony_expression_language::expression::Expression;
use symfony_expression_language::syntax_error::Error as SyntaxError;
use symfony_expression_language::{
    ExpressionFunctionProvider, ExpressionLanguage as BaseExpressionLanguage,
};
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_kernel::expression_services::FunctionProviderObject;
use symfony_http_kernel::services::argument;
use symfony_security_core::authorization::expression_language::{
    EXPRESSION_LANGUAGE, EXPRESSION_LANGUAGE_PROVIDER, Evaluate, ExpressionLanguageObject,
    ExpressionLanguageProvider, expression_language,
};
use symfony_security_core::authorization::voter::VoterInterface;
use symfony_security_core::authorization::voter::expression_voter::{
    EXPRESSION_VOTER, ExpressionVoter,
};
use symfony_security_core::role::{RoleHierarchy, RoleHierarchyInterface};
use symfony_security_http::attribute::is_granted::IS_GRANTED;

use super::lazy::Iterable;
use super::object::ServiceObject;
use super::{
    VOTER_INTERFACES, add, authorization_checker_of, iterable, lazy_handlers, optional, required,
    token_checks, token_storage_of, type_error,
};
use crate::cache_warmer::{ExpressionCacheWarmer, ParseExpression};
use crate::debug::debug_role_hierarchy::{DEBUG_ROLE_HIERARCHY, DebugRoleHierarchy};

/// `Symfony\Component\Security\Core\Role\RoleHierarchy`.
const ROLE_HIERARCHY: &str = "Symfony\\Component\\Security\\Core\\Role\\RoleHierarchy";

/// `Symfony\Component\Security\Core\Role\RoleHierarchyInterface`.
pub(super) const ROLE_HIERARCHY_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Role\\RoleHierarchyInterface";

/// `ExpressionFunctionProviderInterface::class`.
const PROVIDER_INTERFACE: &str =
    "Symfony\\Component\\ExpressionLanguage\\ExpressionFunctionProviderInterface";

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

/// The security `ExpressionLanguage` service: a container calls
/// `registerProvider()` before anything else has the language.
struct Language(Mutex<Arc<BaseExpressionLanguage>>);

impl Language {
    fn language(&self) -> Arc<BaseExpressionLanguage> {
        Arc::clone(&self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// `registerProvider($provider)`.
    fn register_provider(&self, provider: &Value) -> Result<(), Thrown> {
        let given = FunctionProviderObject::of(provider).ok_or_else(|| {
            Thrown::new(
                "TypeError",
                format!(
                    "Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage::registerProvider(): Argument #1 ($provider) must be of type {PROVIDER_INTERFACE}, {} given",
                    provider.debug_type()
                ),
                0,
            )
        })?;
        let mut language = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::get_mut(&mut language)
            .ok_or_else(|| {
                Thrown::new(
                    "LogicException",
                    "Registering functions after calling evaluate(), compile() or parse() is not supported.",
                    0,
                )
            })?
            .register_provider(&*given)
            .map_err(|e| Thrown::new(e.class().name(), e.message().clone(), 0))
    }
}

impl Evaluate for Language {
    fn evaluate(&self, expression: &Expression, values: &PhpArray) -> Result<Value, SyntaxError> {
        self.language().evaluate(expression, values)
    }

    fn parse(&self, expression: &Expression, names: &PhpArray) -> Result<(), SyntaxError> {
        Evaluate::parse(&*self.language(), expression, names)
    }
}

/// The role hierarchy a value holds.
pub fn role_hierarchy_of(value: &Value) -> Option<Arc<dyn RoleHierarchyInterface>> {
    debug_role_hierarchy_of(value)
        .map(|hierarchy| hierarchy as Arc<dyn RoleHierarchyInterface>)
        .or_else(|| ServiceObject::<dyn RoleHierarchyInterface>::of(value))
}

/// The `DebugRoleHierarchy` a value holds.
pub(super) fn debug_role_hierarchy_of(value: &Value) -> Option<Arc<DebugRoleHierarchy>> {
    ServiceObject::<DebugRoleHierarchy>::of(value)
}

/// A shared role hierarchy as the voter's own.
pub(super) struct SharedHierarchy(pub(super) Arc<dyn RoleHierarchyInterface>);

impl RoleHierarchyInterface for SharedHierarchy {
    fn get_reachable_role_names(&self, roles: &[String]) -> Vec<String> {
        self.0.get_reachable_role_names(roles)
    }

    fn as_role_hierarchy(&self) -> Option<&RoleHierarchy> {
        self.0.as_role_hierarchy()
    }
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

/// The controller attributes that hold expressions, which the cache warmer
/// compiles and `lint:expressions` checks, with the names of their
/// constructors' parameters.
const ATTRIBUTES: &[(&str, &[&str])] = &[
    (
        "Symfony\\Component\\Security\\Http\\Attribute\\IsCsrfTokenValid",
        &["id", "tokenKey", "methods", "tokenSource"],
    ),
    (
        IS_GRANTED,
        &[
            "attribute",
            "subject",
            "message",
            "statusCode",
            "exceptionCode",
            "methods",
        ],
    ),
];

/// Declares the constructors to `registry`.
#[expect(
    clippy::too_many_lines,
    reason = "one constructor per class, as the service files list them"
)]
pub fn register_classes(registry: &mut ClassRegistry) {
    for (class, parameters) in ATTRIBUTES {
        add(registry, class, move |arguments| {
            let mut attribute = PlainObject::new(*class);
            for (position, name) in (0..).zip(*parameters) {
                attribute = attribute.with_property(name, argument(arguments, position, name));
            }
            Ok(attribute.into_value())
        });
    }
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
    // `new DebugRoleHierarchy($hierarchy)`.
    add(registry, DEBUG_ROLE_HIERARCHY, |arguments| {
        let value = argument(arguments, 0, "hierarchy");
        if value.as_array().is_none() {
            return Err(type_error(
                DEBUG_ROLE_HIERARCHY,
                0,
                "hierarchy",
                "array",
                &value,
            ));
        }
        Ok(ServiceObject::value(
            DEBUG_ROLE_HIERARCHY,
            &[ROLE_HIERARCHY_INTERFACE, ROLE_HIERARCHY],
            Arc::new(DebugRoleHierarchy::new(hierarchy(&value))),
        ))
    });
    // `new ExpressionLanguage($cache, $providers)`.
    add(registry, EXPRESSION_LANGUAGE, |arguments| {
        let mut providers = Vec::new();
        if let Some(given) = Iterable::of(&argument(arguments, 1, "providers")) {
            for provider in given.values()? {
                providers.push(FunctionProviderObject::of(&provider).ok_or_else(|| {
                    type_error(
                        EXPRESSION_LANGUAGE,
                        1,
                        "providers",
                        &format!("iterable<{PROVIDER_INTERFACE}>"),
                        &provider,
                    )
                })?);
            }
        }
        let providers: Vec<&dyn ExpressionFunctionProvider> = providers
            .iter()
            .map(|provider| &**provider as &dyn ExpressionFunctionProvider)
            .collect();
        let language = expression_language(None, &providers).map_err(|e| {
            Error::new(
                ErrorKind::Other(e.class().name().to_owned()),
                e.message().to_string_lossy().into_owned(),
            )
        })?;
        let language = Arc::new(Language(Mutex::new(Arc::new(language))));
        let registered = Arc::clone(&language);
        Ok(ExpressionLanguageObject::with_register_provider(
            language,
            Arc::new(move |provider| registered.register_provider(provider)),
        ))
    });
    // `new ExpressionLanguageProvider($authorizationChecker,
    // $tokenStorage, $requestStack)`.
    add(registry, EXPRESSION_LANGUAGE_PROVIDER, |arguments| {
        let checker = optional(
            arguments,
            EXPRESSION_LANGUAGE_PROVIDER,
            0,
            "authorizationChecker",
            "Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationCheckerInterface",
            authorization_checker_of,
        )?;
        let storage = optional(
            arguments,
            EXPRESSION_LANGUAGE_PROVIDER,
            1,
            "tokenStorage",
            "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorageInterface",
            token_storage_of,
        )?;
        let mut provider = ExpressionLanguageProvider::new(checker, storage);
        if let Some(stack) = RequestStackObject::stack(&argument(arguments, 2, "requestStack")) {
            provider = provider.with_request_stack(stack);
        }
        Ok(FunctionProviderObject::value(
            EXPRESSION_LANGUAGE_PROVIDER,
            Arc::new(provider),
        ))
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
            lazy_handlers::expression_language,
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
            lazy_handlers::expression_language,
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
