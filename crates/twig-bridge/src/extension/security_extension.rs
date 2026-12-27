//! Port of Symfony\Bridge\Twig\Extension\SecurityExtension.php: the
//! `is_granted()`, `access_decision()`, `impersonation_*()` and, with a
//! user authorization checker, `is_granted_for_user()` and
//! `access_decision_for_user()` functions.
//!
//! `class_exists(FieldVote::class)` (symfony/acl, not ported) is true
//! once [`register_field_vote()`] gives the class's constructor;
//! [`with_mocked_classes()`] answers `class_exists()` the way
//! phpunit-bridge's `ClassExistsMock` does in upstream's tests.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/SecurityExtension.php

use std::any::Any;
use std::cell::RefCell;
use std::fmt;
use std::sync::{Arc, PoisonError, RwLock};

use php_value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_http_kernel::exception::{Throwable, class_of, message_of};
use symfony_security_core::authorization::access_decision::AccessDecision;
use symfony_security_core::authorization::authorization_checker::{
    AuthorizationCheckerInterface, UserAuthorizationCheckerInterface,
};
use symfony_security_core::exception::{Class, Error as SecurityError};
use symfony_security_core::user::user_interface::{UserRef, user_of};
use symfony_security_http::impersonate::ImpersonateUrlGenerator;
use twig::TwigCallable;
use twig::error::Error;
use twig::extension::Extension;
use twig::runtime::{Call, R};
use twig::util::callable_arguments::Parameter;

use crate::php;

/// `FieldVote::class` (symfony/acl).
pub const FIELD_VOTE: &str = "Symfony\\Component\\Security\\Acl\\Voter\\FieldVote";

/// `AccessDecision::class`.
pub const ACCESS_DECISION: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\AccessDecision";

/// `UserAuthorizationCheckerInterface::class`.
const USER_AUTHORIZATION_CHECKER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\UserAuthorizationCheckerInterface";

/// `new FieldVote($domainObject, $field)`.
pub type FieldVoteConstructor = fn(Value, Value) -> Value;

static FIELD_VOTE_CONSTRUCTOR: RwLock<Option<FieldVoteConstructor>> = RwLock::new(None);

thread_local! {
    /// `ClassExistsMock::withMockedClasses()`.
    static MOCKED_CLASSES: RefCell<Vec<(String, bool)>> = const { RefCell::new(Vec::new()) };
}

/// Declares `FieldVote` (symfony/acl): `class_exists(FieldVote::class)`
/// is true from now on, and `new FieldVote()` calls `constructor`.
pub fn register_field_vote(constructor: FieldVoteConstructor) {
    *FIELD_VOTE_CONSTRUCTOR
        .write()
        .unwrap_or_else(PoisonError::into_inner) = Some(constructor);
}

/// `ClassExistsMock::withMockedClasses($classes)`: what `class_exists()`
/// answers for these classes in this thread, until the next call.
pub fn with_mocked_classes(classes: &[(&str, bool)]) {
    MOCKED_CLASSES.with(|mocked| {
        *mocked.borrow_mut() = classes
            .iter()
            .map(|(class, exists)| ((*class).to_owned(), *exists))
            .collect();
    });
}

/// `class_exists($class)` for `FieldVote` and `AccessDecision`.
fn class_exists(class: &str) -> bool {
    if let Some(exists) = MOCKED_CLASSES.with(|mocked| {
        mocked
            .borrow()
            .iter()
            .find(|(mocked, _)| mocked == class)
            .map(|(_, exists)| *exists)
    }) {
        return exists;
    }
    match class {
        FIELD_VOTE => field_vote_constructor().is_some(),
        _ => true,
    }
}

fn field_vote_constructor() -> Option<FieldVoteConstructor> {
    *FIELD_VOTE_CONSTRUCTOR
        .read()
        .unwrap_or_else(PoisonError::into_inner)
}

/// `new FieldVote($object, $field)`.
fn field_vote(object: Value, field: &str) -> Result<Value, SecurityError> {
    let constructor = field_vote_constructor()
        .ok_or_else(|| SecurityError::php("Error", format!("Class \"{FIELD_VOTE}\" not found")))?;
    Ok(constructor(object, Value::from(field)))
}

fn logic(message: impl Into<String>) -> SecurityError {
    SecurityError::php("LogicException", message)
}

/// The authorization checker: `$securityChecker`, and the same object
/// when it is a `UserAuthorizationCheckerInterface` too.
#[derive(Clone)]
pub struct SecurityChecker {
    checker: Arc<dyn AuthorizationCheckerInterface>,
    user_checker: Option<Arc<dyn UserAuthorizationCheckerInterface>>,
}

impl fmt::Debug for SecurityChecker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SecurityChecker")
            .field("user_checker", &self.user_checker.is_some())
            .finish_non_exhaustive()
    }
}

impl SecurityChecker {
    /// A checker that implements `AuthorizationCheckerInterface` only.
    pub fn new(checker: Arc<dyn AuthorizationCheckerInterface>) -> Self {
        Self {
            checker,
            user_checker: None,
        }
    }

    /// A checker that implements both `AuthorizationCheckerInterface` and
    /// `UserAuthorizationCheckerInterface`.
    pub fn with_user_checker<T>(checker: Arc<T>) -> Self
    where
        T: AuthorizationCheckerInterface + UserAuthorizationCheckerInterface + 'static,
    {
        Self {
            checker: Arc::clone(&checker) as Arc<dyn AuthorizationCheckerInterface>,
            user_checker: Some(checker),
        }
    }
}

/// `final class SecurityExtension extends AbstractExtension`.
#[derive(Debug, Default)]
pub struct SecurityExtension {
    security_checker: Option<SecurityChecker>,
    impersonate_url_generator: Option<Arc<ImpersonateUrlGenerator>>,
}

impl SecurityExtension {
    /// `Symfony\Bridge\Twig\Extension\SecurityExtension`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\SecurityExtension";

    /// `new SecurityExtension($securityChecker, $impersonateUrlGenerator)`.
    #[must_use]
    pub const fn new(
        security_checker: Option<SecurityChecker>,
        impersonate_url_generator: Option<Arc<ImpersonateUrlGenerator>>,
    ) -> Self {
        Self {
            security_checker,
            impersonate_url_generator,
        }
    }

    /// `isGranted($role, $object, $field, $accessDecision)`.
    ///
    /// # Errors
    ///
    /// A `\LogicException` for a field without `FieldVote`, and what the
    /// checker throws but `AuthenticationCredentialsNotFoundException`.
    pub fn is_granted(
        &self,
        role: &Value,
        object: Value,
        field: Option<&str>,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, SecurityError> {
        let Some(security_checker) = &self.security_checker else {
            return Ok(false);
        };

        let object = match field {
            Some(field) => {
                if !class_exists(FIELD_VOTE) {
                    return Err(logic(
                        "Passing a $field to the \"is_granted()\" function requires symfony/acl. Try running \"composer require symfony/acl-bundle\" if you need field-level access control.",
                    ));
                }
                field_vote(object, field)?
            }
            None => object,
        };

        match security_checker
            .checker
            .is_granted(role, &object, access_decision)
        {
            Err(e) if matches!(e.class, Class::AuthenticationCredentialsNotFound) => Ok(false),
            result => result,
        }
    }

    /// `getAccessDecision($role, $object, $field)`.
    ///
    /// # Errors
    ///
    /// A `\LogicException` without `AccessDecision`, and what
    /// [`SecurityExtension::is_granted`] throws.
    pub fn get_access_decision(
        &self,
        role: &Value,
        object: Value,
        field: Option<&str>,
    ) -> Result<AccessDecision, SecurityError> {
        if !class_exists(ACCESS_DECISION) {
            return Err(logic(format!(
                "Using the \"access_decision()\" function requires symfony/security-core >= 7.3. Try running \"composer {} symfony/security-core\".",
                if self.security_checker.is_some() {
                    "update"
                } else {
                    "require"
                }
            )));
        }

        let mut access_decision = AccessDecision::default();
        self.is_granted(role, object, field, Some(&mut access_decision))?;

        Ok(access_decision)
    }

    /// `isGrantedForUser($user, $attribute, $subject, $field,
    /// $accessDecision)`.
    ///
    /// # Errors
    ///
    /// A `\LogicException` when the checker is no user authorization
    /// checker or for a field without `FieldVote`, and what the checker
    /// throws but `AuthenticationCredentialsNotFoundException`.
    pub fn is_granted_for_user(
        &self,
        user: &UserRef,
        attribute: &Value,
        subject: Value,
        field: Option<&str>,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, SecurityError> {
        let Some(security_checker) = &self.security_checker else {
            return Ok(false);
        };

        let Some(user_checker) = &security_checker.user_checker else {
            return Err(logic(format!(
                "You cannot use \"{}::isGrantedForUser()\" if the authorization checker doesn't implement \"{USER_AUTHORIZATION_CHECKER_INTERFACE}\".",
                Self::CLASS
            )));
        };

        let subject = match field {
            Some(field) => {
                if !class_exists(FIELD_VOTE) {
                    return Err(logic(
                        "Passing a $field to the \"is_granted_for_user()\" function requires symfony/acl. Try running \"composer require symfony/acl-bundle\" if you need field-level access control.",
                    ));
                }
                field_vote(subject, field)?
            }
            None => subject,
        };

        match user_checker.is_granted_for_user(user, attribute, &subject, access_decision) {
            Err(e) if matches!(e.class, Class::AuthenticationCredentialsNotFound) => Ok(false),
            result => result,
        }
    }

    /// `getAccessDecisionForUser($user, $attribute, $subject, $field)`.
    ///
    /// # Errors
    ///
    /// A `\LogicException` without `AccessDecision`, and what
    /// [`SecurityExtension::is_granted_for_user`] throws.
    pub fn get_access_decision_for_user(
        &self,
        user: &UserRef,
        attribute: &Value,
        subject: Value,
        field: Option<&str>,
    ) -> Result<AccessDecision, SecurityError> {
        if !class_exists(ACCESS_DECISION) {
            return Err(logic(format!(
                "Using the \"access_decision_for_user()\" function requires symfony/security-core >= 7.3. Try running \"composer {} symfony/security-core\".",
                if self.security_checker.is_some() {
                    "update"
                } else {
                    "require"
                }
            )));
        }

        let mut access_decision = AccessDecision::default();
        self.is_granted_for_user(user, attribute, subject, field, Some(&mut access_decision))?;

        Ok(access_decision)
    }

    /// `getImpersonateExitUrl($exitTo)`.
    ///
    /// # Errors
    ///
    /// What the generator throws.
    pub fn get_impersonate_exit_url(&self, exit_to: Option<&[u8]>) -> Result<PhpString, Throwable> {
        self.impersonate_url_generator
            .as_ref()
            .map_or_else(|| Ok(PhpString::from("")), |g| g.generate_exit_url(exit_to))
    }

    /// `getImpersonateExitPath($exitTo)`.
    ///
    /// # Errors
    ///
    /// What the generator throws.
    pub fn get_impersonate_exit_path(
        &self,
        exit_to: Option<&[u8]>,
    ) -> Result<PhpString, Throwable> {
        self.impersonate_url_generator.as_ref().map_or_else(
            || Ok(PhpString::from("")),
            |g| g.generate_exit_path(exit_to),
        )
    }

    /// `getImpersonateUrl($identifier)`.
    ///
    /// # Errors
    ///
    /// What the generator throws.
    pub fn get_impersonate_url(&self, identifier: &str) -> Result<PhpString, Throwable> {
        self.impersonate_url_generator.as_ref().map_or_else(
            || Ok(PhpString::from("")),
            |g| g.generate_impersonation_url(identifier, None),
        )
    }

    /// `getImpersonatePath($identifier)`.
    ///
    /// # Errors
    ///
    /// What the generator throws.
    pub fn get_impersonate_path(&self, identifier: &str) -> Result<PhpString, Throwable> {
        self.impersonate_url_generator.as_ref().map_or_else(
            || Ok(PhpString::from("")),
            |g| g.generate_impersonation_path(identifier, None),
        )
    }
}

/// A function of the extension, compiled as a call to `path`.
fn function(name: &str, method: &str, path: &str, parameters: Vec<Parameter>) -> TwigCallable {
    TwigCallable::function(
        name,
        Some(&format!(
            "Symfony\\Bridge\\Twig\\Extension\\SecurityExtension::{method}"
        )),
    )
    .rust(
        &format!("::symfony_twig_bridge::extension::security_extension::{path}"),
        parameters,
    )
}

impl Extension for SecurityExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn functions(&self) -> Vec<TwigCallable> {
        let mut functions = vec![
            function(
                "is_granted",
                "isGranted",
                "is_granted",
                vec![
                    Parameter::required("role"),
                    Parameter::optional_null("object"),
                    Parameter::optional_null("field"),
                    Parameter::optional_null("accessDecision"),
                ],
            ),
            function(
                "access_decision",
                "getAccessDecision",
                "access_decision",
                vec![
                    Parameter::required("role"),
                    Parameter::optional_null("object"),
                    Parameter::optional_null("field"),
                ],
            ),
            function(
                "impersonation_exit_url",
                "getImpersonateExitUrl",
                "impersonation_exit_url",
                vec![Parameter::optional_null("exitTo")],
            ),
            function(
                "impersonation_exit_path",
                "getImpersonateExitPath",
                "impersonation_exit_path",
                vec![Parameter::optional_null("exitTo")],
            ),
            function(
                "impersonation_url",
                "getImpersonateUrl",
                "impersonation_url",
                vec![Parameter::required("identifier")],
            ),
            function(
                "impersonation_path",
                "getImpersonatePath",
                "impersonation_path",
                vec![Parameter::required("identifier")],
            ),
        ];

        if self
            .security_checker
            .as_ref()
            .is_some_and(|checker| checker.user_checker.is_some())
        {
            functions.push(function(
                "is_granted_for_user",
                "isGrantedForUser",
                "is_granted_for_user",
                vec![
                    Parameter::required("user"),
                    Parameter::required("attribute"),
                    Parameter::optional_null("subject"),
                    Parameter::optional_null("field"),
                    Parameter::optional_null("accessDecision"),
                ],
            ));
            functions.push(function(
                "access_decision_for_user",
                "getAccessDecisionForUser",
                "access_decision_for_user",
                vec![
                    Parameter::required("user"),
                    Parameter::required("attribute"),
                    Parameter::optional_null("subject"),
                    Parameter::optional_null("field"),
                ],
            ));
        }

        functions
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// `AccessDecision` as the object a template gets: its public
/// properties, and `getMessage()`.
#[derive(Debug, Clone)]
pub struct AccessDecisionObject(pub AccessDecision);

impl PhpObject for AccessDecisionObject {
    fn class(&self) -> &str {
        ACCESS_DECISION
    }

    fn properties(&self) -> PhpArray {
        let votes = self.0.votes.iter().map(|vote| {
            let mut properties = PhpArray::new();
            properties.insert(Key::from("voter"), Value::from(vote.voter.as_str()));
            properties.insert(Key::from("result"), Value::Int(i64::from(vote.result)));
            properties.insert(
                Key::from("reasons"),
                Value::Array(PhpArray::list(
                    vote.reasons.iter().map(|r| Value::from(r.as_str())),
                )),
            );
            properties.insert(
                Key::from("extraData"),
                Value::Array(vote.extra_data.clone()),
            );
            Value::Array(properties)
        });
        let mut properties = PhpArray::new();
        properties.insert(
            Key::from("strategy"),
            self.0.strategy.as_deref().map_or(Value::Null, Value::from),
        );
        properties.insert(Key::from("isGranted"), Value::Bool(self.0.is_granted));
        properties.insert(Key::from("votes"), Value::Array(PhpArray::list(votes)));
        properties
    }

    fn methods(&self) -> Vec<String> {
        vec!["getMessage".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("getMessage")
            .then(|| Ok(Value::from(self.0.get_message().as_str())))
    }
}

/// The extension the template's environment holds.
#[expect(
    clippy::disallowed_types,
    reason = "twig's environment holds its extensions as Rc"
)]
fn extension(call: &Call<'_>) -> Result<std::rc::Rc<dyn Extension>, Error> {
    let extension = call.env.extension(SecurityExtension::CLASS)?;
    if extension
        .as_any()
        .is_some_and(<dyn std::any::Any>::is::<SecurityExtension>)
    {
        return Ok(extension);
    }
    Err(Error::logic(format!(
        "The \"{}\" extension is not this port's.",
        SecurityExtension::CLASS
    )))
}

fn with_extension<T>(
    call: &Call<'_>,
    f: impl FnOnce(&SecurityExtension) -> Result<T, Error>,
) -> Result<T, Error> {
    let extension = extension(call)?;
    let extension = extension
        .as_any()
        .and_then(|any| any.downcast_ref::<SecurityExtension>())
        .ok_or_else(|| Error::logic("The security extension is not this port's."))?;
    f(extension)
}

/// A security exception, thrown on through the template.
fn security_error(error: &SecurityError) -> Error {
    let thrown = error.to_thrown();
    Error::exception(thrown.class.as_str(), thrown.message.as_bytes())
}

/// What PHP throws, as the template's exception.
fn thrown(e: &Throwable) -> Error {
    Error::exception(class_of(e.as_ref()), message_of(e.as_ref()).as_bytes())
}

fn argument(arguments: &[Value], index: usize) -> Value {
    arguments.get(index).cloned().unwrap_or(Value::Null)
}

/// A `?string` parameter.
fn optional_string(
    arguments: &[Value],
    index: usize,
    method: &str,
    name: &str,
) -> Result<Option<PhpString>, Error> {
    match arguments.get(index) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => php::string(value, method, index + 1, name).map(Some),
    }
}

/// An `AccessDecision` argument, which a template cannot give back to
/// the port: `null` only.
fn no_access_decision(arguments: &[Value], index: usize, method: &str) -> Result<(), Error> {
    match arguments.get(index) {
        None | Some(Value::Null) => Ok(()),
        Some(value) => Err(php::type_error(
            method,
            index + 1,
            "accessDecision",
            &format!("?{ACCESS_DECISION}"),
            value,
        )),
    }
}

/// A `UserInterface` parameter.
fn user(arguments: &[Value], method: &str) -> Result<UserRef, Error> {
    let value = argument(arguments, 0);
    user_of(&value).ok_or_else(|| {
        php::type_error(
            method,
            1,
            "user",
            "Symfony\\Component\\Security\\Core\\User\\UserInterface",
            &value,
        )
    })
}

fn text(value: &PhpString) -> String {
    String::from_utf8_lossy(value.as_bytes()).into_owned()
}

/// The `is_granted(role, object, field)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn is_granted(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\SecurityExtension::isGranted";
    let field = optional_string(&arguments, 2, METHOD, "field")?;
    no_access_decision(&arguments, 3, METHOD)?;
    with_extension(call, |extension| {
        extension
            .is_granted(
                &argument(&arguments, 0),
                argument(&arguments, 1),
                field.as_ref().map(text).as_deref(),
                None,
            )
            .map(Value::Bool)
            .map_err(|e| security_error(&e))
    })
}

/// The `access_decision(role, object, field)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn access_decision(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\SecurityExtension::getAccessDecision";
    let field = optional_string(&arguments, 2, METHOD, "field")?;
    with_extension(call, |extension| {
        extension
            .get_access_decision(
                &argument(&arguments, 0),
                argument(&arguments, 1),
                field.as_ref().map(text).as_deref(),
            )
            .map(|decision| Value::Object(Arc::new(AccessDecisionObject(decision))))
            .map_err(|e| security_error(&e))
    })
}

/// The `is_granted_for_user(user, attribute, subject, field)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn is_granted_for_user(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\SecurityExtension::isGrantedForUser";
    let user = user(&arguments, METHOD)?;
    let field = optional_string(&arguments, 3, METHOD, "field")?;
    no_access_decision(&arguments, 4, METHOD)?;
    with_extension(call, |extension| {
        extension
            .is_granted_for_user(
                &user,
                &argument(&arguments, 1),
                argument(&arguments, 2),
                field.as_ref().map(text).as_deref(),
                None,
            )
            .map(Value::Bool)
            .map_err(|e| security_error(&e))
    })
}

/// The `access_decision_for_user(user, attribute, subject, field)`
/// function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn access_decision_for_user(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str =
        "Symfony\\Bridge\\Twig\\Extension\\SecurityExtension::getAccessDecisionForUser";
    let user = user(&arguments, METHOD)?;
    let field = optional_string(&arguments, 3, METHOD, "field")?;
    with_extension(call, |extension| {
        extension
            .get_access_decision_for_user(
                &user,
                &argument(&arguments, 1),
                argument(&arguments, 2),
                field.as_ref().map(text).as_deref(),
            )
            .map(|decision| Value::Object(Arc::new(AccessDecisionObject(decision))))
            .map_err(|e| security_error(&e))
    })
}

/// The `impersonation_exit_url(exitTo)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn impersonation_exit_url(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str =
        "Symfony\\Bridge\\Twig\\Extension\\SecurityExtension::getImpersonateExitUrl";
    let exit_to = optional_string(&arguments, 0, METHOD, "exitTo")?;
    with_extension(call, |extension| {
        extension
            .get_impersonate_exit_url(exit_to.as_ref().map(PhpString::as_bytes))
            .map(Value::String)
            .map_err(|e| thrown(&e))
    })
}

/// The `impersonation_exit_path(exitTo)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn impersonation_exit_path(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str =
        "Symfony\\Bridge\\Twig\\Extension\\SecurityExtension::getImpersonateExitPath";
    let exit_to = optional_string(&arguments, 0, METHOD, "exitTo")?;
    with_extension(call, |extension| {
        extension
            .get_impersonate_exit_path(exit_to.as_ref().map(PhpString::as_bytes))
            .map(Value::String)
            .map_err(|e| thrown(&e))
    })
}

/// The `impersonation_url(identifier)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn impersonation_url(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\SecurityExtension::getImpersonateUrl";
    let identifier = php::string(&argument(&arguments, 0), METHOD, 1, "identifier")?;
    with_extension(call, |extension| {
        extension
            .get_impersonate_url(&text(&identifier))
            .map(Value::String)
            .map_err(|e| thrown(&e))
    })
}

/// The `impersonation_path(identifier)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn impersonation_path(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\SecurityExtension::getImpersonatePath";
    let identifier = php::string(&argument(&arguments, 0), METHOD, 1, "identifier")?;
    with_extension(call, |extension| {
        extension
            .get_impersonate_path(&text(&identifier))
            .map(Value::String)
            .map_err(|e| thrown(&e))
    })
}
