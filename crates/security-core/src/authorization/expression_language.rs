//! Port of Symfony\Component\Security\Core\Authorization\ExpressionLanguage
//! and `ExpressionLanguageProvider`: the base `ExpressionLanguage` with the
//! functions `is_authenticated()`, `is_fully_authenticated()`,
//! `is_recently_authenticated()`, `is_very_recently_authenticated()`,
//! `is_granted()`, `is_remember_me()` and `current_user()`.
//!
//! The security `ExpressionLanguage` is the base class with one more
//! provider: [`expression_language`] makes it. As a PHP value (a service)
//! it is an [`ExpressionLanguageObject`], which holds what evaluates the
//! expressions ([`Evaluate`], which a test can mock).
//!
//! Upstream: symfony/security-core Authorization/ExpressionLanguage.php Authorization/ExpressionLanguageProvider.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use symfony_expression_language::expression::Expression;
use symfony_expression_language::expression_function::{
    ExpressionFunction, ExpressionFunctionProvider,
};
use symfony_expression_language::expression_language::{
    CacheItemPool, ExpressionLanguage as BaseExpressionLanguage,
};
use symfony_expression_language::syntax_error::Error;

use super::authorization_checker::{AuthorizationCheckerInterface, authorization_checker_of};
use crate::authentication::token::storage::TokenStorageInterface;
use crate::authentication::token::token_interface::token_value;

/// `Symfony\Component\Security\Core\Authorization\ExpressionLanguage`.
pub const EXPRESSION_LANGUAGE: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\ExpressionLanguage";

/// `Symfony\Component\ExpressionLanguage\ExpressionLanguage`, its parent.
const BASE_EXPRESSION_LANGUAGE: &str = "Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage";

/// `Symfony\Component\Security\Core\Authorization\ExpressionLanguageProvider`.
pub const EXPRESSION_LANGUAGE_PROVIDER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\ExpressionLanguageProvider";

/// `class ExpressionLanguageProvider implements
/// ExpressionFunctionProviderInterface`.
///
/// The functions read the `token` and `auth_checker` variables that
/// authorization expressions provide. With the services, they are evaluable
/// where those variables are missing.
#[derive(Default, Clone)]
pub struct ExpressionLanguageProvider {
    authorization_checker: Option<Arc<dyn AuthorizationCheckerInterface>>,
    token_storage: Option<Arc<dyn TokenStorageInterface>>,
    #[cfg(feature = "http-foundation")]
    request_stack: Option<symfony_http_foundation::request_stack::RequestStack>,
}

impl std::fmt::Debug for ExpressionLanguageProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExpressionLanguageProvider")
            .field("has_services", &self.has_services())
            .finish_non_exhaustive()
    }
}

/// A `\LogicException`.
fn logic(message: String) -> Error {
    Thrown::new("LogicException", message, 0).into()
}

impl ExpressionLanguageProvider {
    /// `new ExpressionLanguageProvider($authorizationChecker,
    /// $tokenStorage)`.
    pub fn new(
        authorization_checker: Option<Arc<dyn AuthorizationCheckerInterface>>,
        token_storage: Option<Arc<dyn TokenStorageInterface>>,
    ) -> Self {
        Self {
            authorization_checker,
            token_storage,
            ..Self::default()
        }
    }

    /// `$requestStack`: makes the functions throw outside of a request
    /// instead of an answer that nobody is authenticated.
    #[cfg(feature = "http-foundation")]
    #[must_use]
    pub fn with_request_stack(
        mut self,
        request_stack: symfony_http_foundation::request_stack::RequestStack,
    ) -> Self {
        self.request_stack = Some(request_stack);
        self
    }

    /// `$this->hasServices`.
    fn has_services(&self) -> bool {
        let has_services = self.authorization_checker.is_some() || self.token_storage.is_some();
        #[cfg(feature = "http-foundation")]
        let has_services = has_services || self.request_stack.is_some();
        has_services
    }

    /// `checkRequest($function)`: an answer that nobody is authenticated
    /// outside of a request would change the meaning of the expression.
    fn check_request(&self, function: &str) -> Result<(), Error> {
        #[cfg(feature = "http-foundation")]
        if self
            .request_stack
            .as_ref()
            .is_some_and(|stack| stack.get_main_request().is_none())
        {
            return Err(logic(format!(
                "The \"{function}()\" function cannot be evaluated outside of a request."
            )));
        }
        let _ = function;
        Ok(())
    }

    /// `token($variables, $function)`. A null "token" variable means that
    /// nobody is authenticated, so it wins over the token storage.
    fn token(&self, variables: &PhpArray, function: &str) -> Result<Value, Error> {
        if let Some(token) = variables.get(&"token".into()) {
            return Ok(token.clone());
        }

        self.check_request(function)?;

        let token = match &self.token_storage {
            Some(storage) => storage
                .get_token()
                .map_err(|e| Error::from(e.to_thrown()))?,
            None => None,
        };
        Ok(token.as_ref().map_or(Value::Null, token_value))
    }

    /// `authChecker($variables, $function)`.
    fn auth_checker(
        &self,
        variables: &PhpArray,
        function: &str,
    ) -> Result<Arc<dyn AuthorizationCheckerInterface>, Error> {
        if let Some(checker) = variables.get(&"auth_checker".into()) {
            return authorization_checker_of(checker).ok_or_else(|| {
                Thrown::new(
                    "Error",
                    format!(
                        "Call to a member function isGranted() on {}",
                        checker.debug_type()
                    ),
                    0,
                )
                .into()
            });
        }

        self.check_request(function)?;

        self.authorization_checker.clone().ok_or_else(|| {
            logic(format!(
                "The \"{function}()\" function cannot be evaluated without an \"auth_checker\" variable, unless an authorization checker is passed to \"{EXPRESSION_LANGUAGE_PROVIDER}\"."
            ))
        })
    }

    /// `$this->authChecker($variables, $function)->isGranted($attribute,
    /// $subject)`.
    fn is_granted(
        &self,
        variables: &PhpArray,
        function: &str,
        attribute: &Value,
        subject: &Value,
    ) -> Result<Value, Error> {
        self.auth_checker(variables, function)?
            .is_granted(attribute, subject, None)
            .map(Value::Bool)
            .map_err(|e| Error::from(e.to_thrown()))
    }

    /// `$this->compiler($function, $compile)`: a compiled expression reads
    /// the variables, so it cannot fall back to the services.
    fn compile(&self, function: &str, source: &str) -> Result<PhpString, Error> {
        if self.has_services() {
            return Err(logic(format!(
                "The \"{function}()\" function cannot be compiled, it can only be evaluated."
            )));
        }
        Ok(PhpString::from(source))
    }

    /// The function `$function`, that asks for `$attribute` when there is a
    /// token.
    fn attribute_function(
        &self,
        function: &'static str,
        attribute: &'static str,
    ) -> ExpressionFunction {
        let (compiler, evaluator) = (self.clone(), self.clone());
        ExpressionFunction::new(
            function,
            move |_| {
                compiler.compile(
                    function,
                    &format!("($token && $auth_checker->isGranted(\"{attribute}\"))"),
                )
            },
            move |variables, _| {
                if !evaluator.token(variables, function)?.is_truthy() {
                    return Ok(Value::Bool(false));
                }
                evaluator.is_granted(variables, function, &Value::from(attribute), &Value::Null)
            },
        )
    }

    /// The function `is_authenticated()`.
    fn is_authenticated_function(&self) -> ExpressionFunction {
        let (compiler, evaluator) = (self.clone(), self.clone());
        ExpressionFunction::new(
            "is_authenticated",
            move |_| {
                compiler.compile(
                    "is_authenticated",
                    "$auth_checker->isGranted(\"IS_AUTHENTICATED\")",
                )
            },
            move |variables, _| {
                evaluator.is_granted(
                    variables,
                    "is_authenticated",
                    &Value::from("IS_AUTHENTICATED"),
                    &Value::Null,
                )
            },
        )
    }

    /// The function `is_granted()`.
    fn is_granted_function(&self) -> ExpressionFunction {
        let (compiler, evaluator) = (self.clone(), self.clone());
        ExpressionFunction::new(
            "is_granted",
            move |arguments| {
                compiler.compile("is_granted", "")?;
                let attributes = arguments.first().cloned().unwrap_or_default();
                let object = arguments
                    .get(1)
                    .cloned()
                    .unwrap_or_else(|| PhpString::from("null"));
                let mut source = b"$auth_checker->isGranted(".to_vec();
                source.extend_from_slice(attributes.as_bytes());
                source.extend_from_slice(b", ");
                source.extend_from_slice(object.as_bytes());
                source.push(b')');
                Ok(PhpString::from(source))
            },
            move |variables, arguments| {
                let attributes = arguments.first().cloned().unwrap_or_default();
                let object = arguments.get(1).cloned().unwrap_or_default();
                evaluator.is_granted(variables, "is_granted", &attributes, &object)
            },
        )
    }

    /// The function `current_user()`.
    fn current_user_function(&self) -> ExpressionFunction {
        let (compiler, evaluator) = (self.clone(), self.clone());
        ExpressionFunction::new(
            "current_user",
            move |_| compiler.compile("current_user", "($token ? $token->getUser() : null)"),
            move |variables, _| {
                let token = evaluator.token(variables, "current_user")?;
                let Value::Object(token) = &token else {
                    return Ok(Value::Null);
                };
                match token.call_method("getUser", &[]) {
                    Some(user) => user.map_err(Error::from),
                    None => Err(Thrown::new(
                        "Error",
                        format!("Call to undefined method {}::getUser()", token.class()),
                        0,
                    )
                    .into()),
                }
            },
        )
    }
}

impl ExpressionFunctionProvider for ExpressionLanguageProvider {
    /// `getFunctions()`.
    fn functions(&self) -> Result<Vec<ExpressionFunction>, Error> {
        Ok(vec![
            self.is_authenticated_function(),
            self.attribute_function("is_fully_authenticated", "IS_AUTHENTICATED_FULLY"),
            self.attribute_function("is_recently_authenticated", "IS_AUTHENTICATED_RECENTLY"),
            self.attribute_function(
                "is_very_recently_authenticated",
                "IS_AUTHENTICATED_VERY_RECENTLY",
            ),
            self.is_granted_function(),
            self.attribute_function("is_remember_me", "IS_REMEMBERED"),
            self.current_user_function(),
        ])
    }
}

/// `new ExpressionLanguage($cache, $providers)`: the base class with the
/// security functions first (`array_unshift`), so that `providers` can
/// override them. `constant()` and `enum()` read every constant of the
/// application, see
/// [`application_constants`](symfony_expression_language::application_constants).
///
/// # Errors
///
/// What registering a provider throws.
pub fn expression_language(
    cache: Option<Arc<dyn CacheItemPool>>,
    providers: &[&dyn ExpressionFunctionProvider],
) -> Result<BaseExpressionLanguage, Error> {
    let constants = symfony_expression_language::application_constants::provider()?;
    let default = ExpressionLanguageProvider::default();
    let mut all: Vec<&dyn ExpressionFunctionProvider> = vec![&constants, &default];
    all.extend_from_slice(providers);
    BaseExpressionLanguage::with(cache, &all)
}

/// `$expressionLanguage->evaluate($expression, $values)`, what
/// `ExpressionVoter` calls.
pub trait Evaluate: Send + Sync {
    /// `evaluate($expression, $values)`.
    ///
    /// # Errors
    ///
    /// What the expression throws, or a syntax error.
    fn evaluate(&self, expression: &Expression, values: &PhpArray) -> Result<Value, Error>;

    /// `parse($expression, $names)` (what `ExpressionCacheWarmer`
    /// calls); a language that only evaluates (a test double) parses
    /// nothing.
    ///
    /// # Errors
    ///
    /// A syntax error.
    fn parse(&self, _expression: &Expression, _names: &PhpArray) -> Result<(), Error> {
        Ok(())
    }
}

impl Evaluate for BaseExpressionLanguage {
    fn evaluate(&self, expression: &Expression, values: &PhpArray) -> Result<Value, Error> {
        Self::evaluate(self, expression, values)
    }

    fn parse(&self, expression: &Expression, names: &PhpArray) -> Result<(), Error> {
        Self::parse(self, expression, names, 0).map(|_| ())
    }
}

/// `registerProvider($provider)` of an [`ExpressionLanguageObject`].
pub type RegisterProvider = Arc<dyn Fn(&Value) -> Result<(), Thrown> + Send + Sync>;

/// A security `ExpressionLanguage` as a PHP value (a service).
pub struct ExpressionLanguageObject {
    language: Arc<dyn Evaluate>,
    register_provider: Option<RegisterProvider>,
}

impl std::fmt::Debug for ExpressionLanguageObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ExpressionLanguageObject")
    }
}

impl ExpressionLanguageObject {
    /// `language` as a PHP value.
    pub fn value(language: Arc<dyn Evaluate>) -> Value {
        Value::new_object(Self {
            language,
            register_provider: None,
        })
    }

    /// `language` as a PHP value on which PHP code can call
    /// `registerProvider($provider)`.
    pub fn with_register_provider(
        language: Arc<dyn Evaluate>,
        register_provider: RegisterProvider,
    ) -> Value {
        Value::new_object(Self {
            language,
            register_provider: Some(register_provider),
        })
    }

    /// What evaluates the expressions, when `value` is an
    /// `ExpressionLanguageObject`.
    pub fn of(value: &Value) -> Option<Arc<dyn Evaluate>> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .map(|object| Arc::clone(&object.language))
    }
}

impl php2rs_compatibility_tools::value::PhpObject for ExpressionLanguageObject {
    fn class(&self) -> &'static str {
        EXPRESSION_LANGUAGE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(EXPRESSION_LANGUAGE)
            || class.eq_ignore_ascii_case(BASE_EXPRESSION_LANGUAGE)
    }

    fn methods(&self) -> Vec<String> {
        self.register_provider
            .iter()
            .map(|_| "registerProvider".to_owned())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let register = self.register_provider.as_ref()?;
        name.eq_ignore_ascii_case("registerProvider")
            .then(|| register(arguments.first().unwrap_or(&Value::Null)).map(|()| Value::Null))
    }
}
