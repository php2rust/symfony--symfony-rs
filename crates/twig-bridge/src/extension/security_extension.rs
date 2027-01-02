//! Port of Symfony\Bridge\Twig\Extension\SecurityExtension.php: the
//! `is_granted()`, `access_decision()`, `impersonation_*()` and, with a
//! user authorization checker, `is_granted_for_user()` and
//! `access_decision_for_user()` functions. A null user of these two is a
//! guest, for a checker that takes one.
//!
//! `class_exists(FieldVote::class)` (symfony/acl, not ported) is true
//! once [`register_field_vote()`] gives the class's constructor;
//! [`with_mocked_classes()`] answers `class_exists()` the way
//! phpunit-bridge's `ClassExistsMock` does in upstream's tests.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/SecurityExtension.php

pub mod definition;

use std::any::Any;
use std::cell::RefCell;
use std::fmt;
use std::sync::{Arc, PoisonError, RwLock};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_http_kernel::exception::{Throwable, class_of, message_of};
use symfony_security_core::authorization::access_decision::AccessDecision;
use symfony_security_core::authorization::authorization_checker::{
    AuthorizationCheckerInterface, GUEST_AUTHORIZATION_CHECKER_INTERFACE,
    GuestAuthorizationCheckerInterface, USER_AUTHORIZATION_CHECKER_INTERFACE,
    UserAuthorizationCheckerInterface,
};
use symfony_security_core::exception::{Class, Error as SecurityError};
use symfony_security_core::user::user_interface::{UserRef, user_of};
use symfony_security_http::impersonate::ImpersonateUrlGenerator;
use symfony_security_http::util::UrlForm;
use twig::error::Error;
use twig::extension::Extension;
use twig::extension::attribute::ClassMetadata;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::{Call, R};
use twig::{Environment, TwigCallable, named_functions};

use super::attribute_declarations::{Declaration, class_metadata};
use super::post_form_renderer::{self, PostFormRenderer};
use crate::php;

/// `FieldVote::class` (symfony/acl).
pub const FIELD_VOTE: &str = "Symfony\\Component\\Security\\Acl\\Voter\\FieldVote";

/// `AccessDecision::class`.
pub const ACCESS_DECISION: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\AccessDecision";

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
/// when it is a `UserAuthorizationCheckerInterface` or a
/// `GuestAuthorizationCheckerInterface` too.
#[derive(Clone)]
pub struct SecurityChecker {
    checker: Arc<dyn AuthorizationCheckerInterface>,
    user_checker: Option<Arc<dyn UserAuthorizationCheckerInterface>>,
    guest_checker: Option<Arc<dyn GuestAuthorizationCheckerInterface>>,
}

impl fmt::Debug for SecurityChecker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SecurityChecker")
            .field("user_checker", &self.user_checker.is_some())
            .field("guest_checker", &self.guest_checker.is_some())
            .finish_non_exhaustive()
    }
}

impl SecurityChecker {
    /// A checker that implements `AuthorizationCheckerInterface` only.
    pub fn new(checker: Arc<dyn AuthorizationCheckerInterface>) -> Self {
        Self {
            checker,
            user_checker: None,
            guest_checker: None,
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
            guest_checker: None,
        }
    }

    /// A checker that implements both `AuthorizationCheckerInterface` and
    /// `GuestAuthorizationCheckerInterface`.
    pub fn with_guest_checker<T>(checker: Arc<T>) -> Self
    where
        T: AuthorizationCheckerInterface + GuestAuthorizationCheckerInterface + 'static,
    {
        Self {
            checker: Arc::clone(&checker) as Arc<dyn AuthorizationCheckerInterface>,
            user_checker: Some(Arc::clone(&checker) as Arc<dyn UserAuthorizationCheckerInterface>),
            guest_checker: Some(checker),
        }
    }
}

/// `final class SecurityExtension extends AbstractExtension`.
#[derive(Debug, Default)]
pub struct SecurityExtension {
    security_checker: Option<SecurityChecker>,
    impersonate_url_generator: Option<Arc<ImpersonateUrlGenerator>>,
    csrf_field_attr: PhpArray,
}

/// The form without an impersonate URL generator.
fn empty_form() -> UrlForm {
    UrlForm {
        action: PhpString::from(""),
        fields: PhpArray::new(),
        csrf_field: None,
    }
}

impl SecurityExtension {
    /// `Symfony\Bridge\Twig\Extension\SecurityExtension`.
    pub const CLASS: &str = definition::CLASS;

    /// The Rust functions of the callables
    /// ([`Extension::named_functions`]).
    #[must_use]
    pub fn rust_functions() -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_twig_bridge::extension::security_extension",
            crate::extension::security_extension,
            [
                is_granted,
                access_decision,
                is_granted_for_user,
                access_decision_for_user,
                impersonation_exit_url,
                impersonation_exit_path,
                impersonation_url,
                impersonation_path,
                impersonation_form,
                impersonation_exit_form,
                impersonation_button,
                impersonation_exit_button
            ]
        )
    }

    /// What the attributes of the class declare: `new
    /// AttributeExtension(SecurityExtension::class)`.
    #[must_use]
    pub fn attributes() -> ClassMetadata {
        class_metadata(
            Self::CLASS,
            &definition::functions(),
            &[
                ("isGranted", Declaration::Function("is_granted")),
                (
                    "getAccessDecision",
                    Declaration::Function("access_decision"),
                ),
                (
                    "isGrantedForUser",
                    Declaration::Function("is_granted_for_user"),
                ),
                (
                    "getAccessDecisionForUser",
                    Declaration::Function("access_decision_for_user"),
                ),
                (
                    "getImpersonateExitUrl",
                    Declaration::Function("impersonation_exit_url"),
                ),
                (
                    "getImpersonateExitPath",
                    Declaration::Function("impersonation_exit_path"),
                ),
                (
                    "getImpersonateUrl",
                    Declaration::Function("impersonation_url"),
                ),
                (
                    "getImpersonatePath",
                    Declaration::Function("impersonation_path"),
                ),
                (
                    "getImpersonateForm",
                    Declaration::Function("impersonation_form"),
                ),
                (
                    "getImpersonateExitForm",
                    Declaration::Function("impersonation_exit_form"),
                ),
                (
                    "renderImpersonateButton",
                    Declaration::HtmlFunction("impersonation_button"),
                ),
                (
                    "renderImpersonateExitButton",
                    Declaration::HtmlFunction("impersonation_exit_button"),
                ),
            ],
        )
    }

    /// `new SecurityExtension($securityChecker, $impersonateUrlGenerator)`.
    #[must_use]
    pub fn new(
        security_checker: Option<SecurityChecker>,
        impersonate_url_generator: Option<Arc<ImpersonateUrlGenerator>>,
    ) -> Self {
        Self {
            security_checker,
            impersonate_url_generator,
            csrf_field_attr: PhpArray::new(),
        }
    }

    /// The constructor's `$csrfFieldAttr`: the HTML attributes of the
    /// hidden field that contains the CSRF token.
    #[must_use]
    pub fn with_csrf_field_attr(mut self, csrf_field_attr: PhpArray) -> Self {
        self.csrf_field_attr = csrf_field_attr;
        self
    }

    const fn composer_command(&self) -> &'static str {
        if self.security_checker.is_some() {
            "update"
        } else {
            "require"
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
                self.composer_command()
            )));
        }

        let mut access_decision = AccessDecision::default();
        self.is_granted(role, object, field, Some(&mut access_decision))?;

        Ok(access_decision)
    }

    /// `isGrantedForUser($user, $attribute, $subject, $field,
    /// $accessDecision)`: no user is a guest.
    ///
    /// # Errors
    ///
    /// A `\LogicException` when the checker is no user authorization
    /// checker, for no user when it is no guest authorization checker or
    /// for a field without `FieldVote`, and what the checker throws but
    /// `AuthenticationCredentialsNotFoundException`.
    pub fn is_granted_for_user(
        &self,
        user: Option<&UserRef>,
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

        if user.is_none() && security_checker.guest_checker.is_none() {
            return Err(logic(format!(
                "You cannot use \"{}::isGrantedForUser()\" with a null user if the authorization checker doesn't implement \"{GUEST_AUTHORIZATION_CHECKER_INTERFACE}\".",
                Self::CLASS
            )));
        }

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

        let is_granted = match (user, &security_checker.guest_checker) {
            (user, Some(guest_checker)) => guest_checker.is_granted_for_user_or_guest(
                user,
                attribute,
                &subject,
                access_decision,
            ),
            (Some(user), None) => {
                user_checker.is_granted_for_user(user, attribute, &subject, access_decision)
            }
            (None, None) => Ok(false),
        };
        match is_granted {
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
        user: Option<&UserRef>,
        attribute: &Value,
        subject: Value,
        field: Option<&str>,
    ) -> Result<AccessDecision, SecurityError> {
        if !class_exists(ACCESS_DECISION) {
            return Err(logic(format!(
                "Using the \"access_decision_for_user()\" function requires symfony/security-core >= 7.3. Try running \"composer {} symfony/security-core\".",
                self.composer_command()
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

    /// `getImpersonateUrl($identifier, $targetUri)`.
    ///
    /// # Errors
    ///
    /// What the generator throws.
    pub fn get_impersonate_url(
        &self,
        identifier: &str,
        target_uri: Option<&[u8]>,
    ) -> Result<PhpString, Throwable> {
        self.impersonate_url_generator.as_ref().map_or_else(
            || Ok(PhpString::from("")),
            |g| g.generate_impersonation_url(identifier, target_uri),
        )
    }

    /// `getImpersonatePath($identifier, $targetUri)`.
    ///
    /// # Errors
    ///
    /// What the generator throws.
    pub fn get_impersonate_path(
        &self,
        identifier: &str,
        target_uri: Option<&[u8]>,
    ) -> Result<PhpString, Throwable> {
        self.impersonate_url_generator.as_ref().map_or_else(
            || Ok(PhpString::from("")),
            |g| g.generate_impersonation_path(identifier, target_uri),
        )
    }

    /// `getImpersonateForm($identifier, $targetUri)`: the action and the
    /// hidden fields of a form triggering the impersonation.
    ///
    /// # Errors
    ///
    /// What the generator throws.
    pub fn get_impersonate_form(
        &self,
        identifier: &str,
        target_uri: Option<&[u8]>,
    ) -> Result<UrlForm, Throwable> {
        self.impersonate_url_generator.as_ref().map_or_else(
            || Ok(empty_form()),
            |g| g.generate_impersonation_form(identifier, target_uri),
        )
    }

    /// `getImpersonateExitForm($targetUri)`: the action and the hidden
    /// fields of a form exiting the impersonation, the action being empty
    /// when the user is not impersonating anyone.
    ///
    /// # Errors
    ///
    /// What the generator throws.
    pub fn get_impersonate_exit_form(
        &self,
        target_uri: Option<&[u8]>,
    ) -> Result<UrlForm, Throwable> {
        self.impersonate_url_generator
            .as_ref()
            .map_or_else(|| Ok(empty_form()), |g| g.generate_exit_form(target_uri))
    }

    /// `renderImpersonateButton($env, $label, $identifier, $targetUri,
    /// $attr, $formAttr)`: a form that triggers the impersonation with a
    /// POST, or nothing when no form can be built. The label is escaped
    /// unless it is a Twig `Markup`.
    ///
    /// # Errors
    ///
    /// What the generator and the escaper throw.
    pub fn render_impersonate_button(
        &self,
        env: &Environment,
        label: &Value,
        identifier: &str,
        target_uri: Option<&[u8]>,
        attr: &PhpArray,
        form_attr: &PhpArray,
    ) -> Result<PhpString, Error> {
        let form = self
            .get_impersonate_form(identifier, target_uri)
            .map_err(|e| thrown(&e))?;
        PostFormRenderer::render(env, &form, label, attr, form_attr, &self.csrf_field_attr)
    }

    /// `renderImpersonateExitButton($env, $label, $targetUri, $attr,
    /// $formAttr)`: a form that exits the impersonation with a POST, or
    /// nothing when the user is not impersonating anyone.
    ///
    /// # Errors
    ///
    /// What the generator and the escaper throw.
    pub fn render_impersonate_exit_button(
        &self,
        env: &Environment,
        label: &Value,
        target_uri: Option<&[u8]>,
        attr: &PhpArray,
        form_attr: &PhpArray,
    ) -> Result<PhpString, Error> {
        let form = self
            .get_impersonate_exit_form(target_uri)
            .map_err(|e| thrown(&e))?;
        PostFormRenderer::render(env, &form, label, attr, form_attr, &self.csrf_field_attr)
    }
}

impl Extension for SecurityExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        Self::rust_functions()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        let mut functions = definition::functions();
        if self
            .security_checker
            .as_ref()
            .is_none_or(|checker| checker.user_checker.is_none())
        {
            functions.retain(|function| !function.name().ends_with(b"_for_user"));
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

fn with_extension<T>(
    call: &Call<'_>,
    f: impl FnOnce(&SecurityExtension) -> Result<T, Error>,
) -> Result<T, Error> {
    let extension =
        crate::service::extension_of::<SecurityExtension>(call.env, SecurityExtension::CLASS)?;
    f(&extension)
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
    nullable_string(arguments.get(index), method, index + 1, name)
}

/// The `?string` parameter at `position` of the PHP method.
fn nullable_string(
    value: Option<&Value>,
    method: &str,
    position: usize,
    name: &str,
) -> Result<Option<PhpString>, Error> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(value) => php::string(value, method, position, name).map(Some),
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

/// A `?UserInterface` parameter.
fn user(arguments: &[Value], method: &str) -> Result<Option<UserRef>, Error> {
    let value = argument(arguments, 0);
    if value.is_null() {
        return Ok(None);
    }
    user_of(&value).map(Some).ok_or_else(|| {
        php::type_error(
            method,
            1,
            "user",
            "?Symfony\\Component\\Security\\Core\\User\\UserInterface",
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
                user.as_ref(),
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
                user.as_ref(),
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

/// The `impersonation_url(identifier, target_uri)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn impersonation_url(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\SecurityExtension::getImpersonateUrl";
    let identifier = php::string(&argument(&arguments, 0), METHOD, 1, "identifier")?;
    let target_uri = optional_string(&arguments, 1, METHOD, "targetUri")?;
    with_extension(call, |extension| {
        extension
            .get_impersonate_url(
                &text(&identifier),
                target_uri.as_ref().map(PhpString::as_bytes),
            )
            .map(Value::String)
            .map_err(|e| thrown(&e))
    })
}

/// The `impersonation_path(identifier, target_uri)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn impersonation_path(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\SecurityExtension::getImpersonatePath";
    let identifier = php::string(&argument(&arguments, 0), METHOD, 1, "identifier")?;
    let target_uri = optional_string(&arguments, 1, METHOD, "targetUri")?;
    with_extension(call, |extension| {
        extension
            .get_impersonate_path(
                &text(&identifier),
                target_uri.as_ref().map(PhpString::as_bytes),
            )
            .map(Value::String)
            .map_err(|e| thrown(&e))
    })
}

/// The `impersonation_form(identifier, target_uri)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn impersonation_form(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\SecurityExtension::getImpersonateForm";
    let identifier = php::string(&argument(&arguments, 0), METHOD, 1, "identifier")?;
    let target_uri = optional_string(&arguments, 1, METHOD, "targetUri")?;
    with_extension(call, |extension| {
        extension
            .get_impersonate_form(
                &text(&identifier),
                target_uri.as_ref().map(PhpString::as_bytes),
            )
            .map(|form| Value::Array(form.to_array()))
            .map_err(|e| thrown(&e))
    })
}

/// The `impersonation_exit_form(target_uri)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn impersonation_exit_form(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str =
        "Symfony\\Bridge\\Twig\\Extension\\SecurityExtension::getImpersonateExitForm";
    let target_uri = optional_string(&arguments, 0, METHOD, "targetUri")?;
    with_extension(call, |extension| {
        extension
            .get_impersonate_exit_form(target_uri.as_ref().map(PhpString::as_bytes))
            .map(|form| Value::Array(form.to_array()))
            .map_err(|e| thrown(&e))
    })
}

/// The `impersonation_button(label, identifier, target_uri, attr,
/// form_attr)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn impersonation_button(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str =
        "Symfony\\Bridge\\Twig\\Extension\\SecurityExtension::renderImpersonateButton";
    let label = argument(&arguments, 0);
    let label = post_form_renderer::label(Some(&label), "", METHOD, 2)?;
    let identifier = php::string(&argument(&arguments, 1), METHOD, 3, "identifier")?;
    let target_uri = nullable_string(arguments.get(2), METHOD, 4, "targetUri")?;
    let attr = post_form_renderer::attributes(arguments.get(3), METHOD, 5, "attr")?;
    let form_attr = post_form_renderer::attributes(arguments.get(4), METHOD, 6, "formAttr")?;
    with_extension(call, |extension| {
        extension
            .render_impersonate_button(
                call.env,
                &label,
                &text(&identifier),
                target_uri.as_ref().map(PhpString::as_bytes),
                &attr,
                &form_attr,
            )
            .map(Value::String)
    })
}

/// The `impersonation_exit_button(label, target_uri, attr, form_attr)`
/// function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn impersonation_exit_button(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str =
        "Symfony\\Bridge\\Twig\\Extension\\SecurityExtension::renderImpersonateExitButton";
    let label = post_form_renderer::label(arguments.first(), "Exit impersonation", METHOD, 2)?;
    let target_uri = nullable_string(arguments.get(1), METHOD, 3, "targetUri")?;
    let attr = post_form_renderer::attributes(arguments.get(2), METHOD, 4, "attr")?;
    let form_attr = post_form_renderer::attributes(arguments.get(3), METHOD, 5, "formAttr")?;
    with_extension(call, |extension| {
        extension
            .render_impersonate_exit_button(
                call.env,
                &label,
                target_uri.as_ref().map(PhpString::as_bytes),
                &attr,
                &form_attr,
            )
            .map(Value::String)
    })
}
