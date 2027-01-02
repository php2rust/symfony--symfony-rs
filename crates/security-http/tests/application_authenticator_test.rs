//! An authenticator of an application that is a PHP object, and the
//! passports that it makes by class name ([`construct`]). The texts of the
//! errors are those of PHP for the same code.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_security_http::application_objects::ApplicationObject;
use php2rs_rustfony_security_http::authentication::authenticator_manager::AuthenticatorInterface;
use php2rs_rustfony_security_http::authenticator::passport::badge::{
    downcast, remember_me_badge, user_badge,
};
use php2rs_rustfony_security_http::authenticator::passport::credentials::{
    CustomCredentials, custom_credentials, password_credentials,
};
use php2rs_rustfony_security_http::authenticator::passport::passport_object::construct;
use php2rs_rustfony_security_http::entry_point::ENTRY_POINT_INTERFACE;
use rstest::rstest;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::NullToken;
use symfony_security_core::exception::Class;
use symfony_security_core::user::InMemoryUser;
use symfony_security_core::user::user_interface::user_value;

use crate::common::request;

const AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\AuthenticatorInterface";
const INTERACTIVE: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\InteractiveAuthenticatorInterface";
const PASSPORT: &str = "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Passport";
const SELF_VALIDATING: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\SelfValidatingPassport";

type Method = dyn Fn(&str, &[Value]) -> Option<Result<Value, Thrown>> + Send + Sync;

/// An object of a class of an application with the given interfaces, whose
/// methods are one function.
struct Own(&'static [&'static str], Box<Method>);

impl fmt::Debug for Own {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Own")
    }
}

impl PhpObject for Own {
    fn class(&self) -> &'static str {
        "App\\Own"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.0.contains(&class)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        (self.1)(name, arguments)
    }
}

/// `function (...$arguments) { ... }`.
fn closure(body: impl Fn(&[Value]) -> Value + Send + Sync + 'static) -> Value {
    let call =
        move |name: &str, arguments: &[Value]| (name == "__invoke").then(|| Ok(body(arguments)));
    Value::new_object(Own(&[], Box::new(call)))
}

/// `new InMemoryUser($identifier, 'p')`.
fn user(identifier: &str) -> Value {
    let user = InMemoryUser::new(Some(identifier), Some("p"), Vec::new(), true);
    user_value(&user.unwrap().into_ref())
}

fn text(value: &Value) -> String {
    let text = value.to_php_string().unwrap();
    text.to_string_lossy().into_owned()
}

fn make(class: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    construct(class, arguments).unwrap()
}

/// `new UserBadge('a', fn ($i) => new InMemoryUser($i, 'p'))`.
fn a_user() -> Value {
    let loader = closure(|arguments| user(&text(&arguments[0])));
    make(user_badge::CLASS, &["a".into(), loader]).unwrap()
}

fn remember_me() -> Value {
    make(remember_me_badge::CLASS, &[]).unwrap()
}

fn password() -> Value {
    make(password_credentials::CLASS, &["p".into()]).unwrap()
}

fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let object = object.as_object().unwrap();
    object.call_method(method, arguments).unwrap()
}

#[rstest]
#[case::no_user_badge(
    PASSPORT, vec!["x".into(), password()],
    "Passport\\Passport::__construct(): Argument #1 ($userBadge)",
    "Passport\\Badge\\UserBadge, string given"
)]
#[case::no_credentials(
    PASSPORT, vec![a_user(), remember_me()],
    "Passport\\Passport::__construct(): Argument #2 ($credentials)",
    "Passport\\Credentials\\CredentialsInterface, \
     Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Badge\\RememberMeBadge given"
)]
#[case::no_badge(
    SELF_VALIDATING, vec![a_user(), php_array![1].into()],
    "Passport\\Passport::addBadge(): Argument #1 ($badge)",
    "Passport\\Badge\\BadgeInterface, int given"
)]
#[case::another_badge(
    SELF_VALIDATING, vec![remember_me()],
    "Passport\\SelfValidatingPassport::__construct(): Argument #1 ($userBadge)",
    "Passport\\Badge\\UserBadge, \
     Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Badge\\RememberMeBadge given"
)]
fn a_passport_refuses_other_arguments(
    #[case] class: &str,
    #[case] arguments: Vec<Value>,
    #[case] method: &str,
    #[case] expected: &str,
) {
    const NAMESPACE: &str = "Symfony\\Component\\Security\\Http\\Authenticator\\";
    let error = make(class, &arguments).unwrap_err();
    let message = format!("{NAMESPACE}{method} must be of type {NAMESPACE}{expected}");
    assert_eq!(error.to_string(), format!("TypeError: {message}"));
}

#[rstest]
#[case::with_credentials(
    PASSPORT, vec![a_user(), password(), php_array![remember_me()].into()],
    &[user_badge::CLASS, password_credentials::CLASS, remember_me_badge::CLASS]
)]
#[case::self_validating(
    SELF_VALIDATING, vec![a_user(), php_array![remember_me()].into()],
    &[user_badge::CLASS, remember_me_badge::CLASS]
)]
fn a_passport_has_its_badges(
    #[case] class: &str,
    #[case] arguments: Vec<Value>,
    #[case] expected: &[&str],
) {
    let passport = make(class, &arguments).unwrap();
    let badges = call(&passport, "getBadges", &[]).unwrap();
    let names = badges
        .as_array()
        .unwrap()
        .keys()
        .cloned()
        .map(|name| text(&name.into()));
    assert_eq!(names.collect::<Vec<_>>(), expected);
}

#[test]
fn an_empty_identifier_is_refused() {
    let error = make(user_badge::CLASS, &["".into()]).unwrap_err();
    assert_eq!(
        error.to_string(),
        "Symfony\\Component\\Security\\Core\\Exception\\BadCredentialsException: \
         Empty user identifier."
    );
}

#[rstest]
#[case::loaded(vec!["a".into(), closure(|given| user(&text(&given[0])))], "a")]
#[case::normalized(
    vec![
        "B".into(),
        closure(|given| user(&text(&given[0]))),
        Value::Null,
        closure(|given| text(&given[0]).to_lowercase().into()),
    ],
    "b"
)]
#[case::attributes(
    vec![
        "B".into(),
        closure(|given| {
            let more = given[1].as_array().unwrap().get(&"x".into()).unwrap();
            user(&(text(&given[0]) + &text(more)))
        }),
        php_array!["x" => "y"].into(),
    ],
    "By"
)]
fn a_user_badge_loads_its_user(#[case] arguments: Vec<Value>, #[case] expected: &str) {
    let badge = make(user_badge::CLASS, &arguments).unwrap();
    let user = call(&badge, "getUser", &[]).unwrap();
    let identifier = call(&user, "getUserIdentifier", &[]).unwrap();
    assert_eq!(identifier, expected.into());
}

#[rstest]
#[case::another_object(
    Value::new_object(StdClass::from_array(PhpArray::new())),
    "AuthenticationServiceException",
    "The user provider must return a UserInterface object, \"stdClass\" given."
)]
#[case::nothing(Value::Null, "UserNotFoundException", "")]
fn a_loader_must_give_a_user(#[case] gives: Value, #[case] class: &str, #[case] message: &str) {
    let loader = closure(move |_| gives.clone());
    let badge = make(user_badge::CLASS, &["b".into(), loader]).unwrap();
    let error = call(&badge, "getUser", &[]).unwrap_err();
    let expected = format!("Symfony\\Component\\Security\\Core\\Exception\\{class}: {message}");
    assert_eq!(error.to_string(), expected);
}

/// An authenticator whose method `authenticate()` gives the passport.
fn authenticator(
    interfaces: &'static [&'static str],
    passport: Value,
) -> Arc<dyn AuthenticatorInterface> {
    let call = move |name: &str, arguments: &[Value]| match name {
        "supports" => Some(Ok(Value::Null)),
        "authenticate" => Some(Ok(passport.clone())),
        "isInteractive" => Some(Ok(true.into())),
        "onAuthenticationSuccess" => {
            assert_eq!(arguments[2], "main".into());
            Some(Ok(Value::Null))
        }
        "onAuthenticationFailure" => Some(Ok("text".into())),
        _ => None,
    };
    let object = Value::new_object(Own(interfaces, Box::new(call)));
    ApplicationObject::of(&object, AUTHENTICATOR).unwrap()
}

#[rstest]
#[case::same("a", true)]
#[case::another("z", false)]
fn custom_credentials_call_the_checker(#[case] given: &str, #[case] is_resolved: bool) {
    let checker = closure(|given| {
        let identifier = call(&given[1], "getUserIdentifier", &[]).unwrap();
        (given[0] == identifier).into()
    });
    let credentials = make(custom_credentials::CLASS, &[checker, given.into()]).unwrap();
    let passport = make(PASSPORT, &[a_user(), credentials]).unwrap();
    let passport = authenticator(&[AUTHENTICATOR], passport).authenticate(&request());
    let mut passport = passport.unwrap();
    let user = passport.get_user().unwrap();
    let credentials = passport.get_badge(custom_credentials::CLASS).unwrap();
    let credentials = downcast::<CustomCredentials>(credentials).unwrap();
    let checked = credentials.execute_custom_checker(&user);
    assert_eq!(checked.is_ok(), is_resolved);
}

#[test]
fn an_authenticator_can_leave_the_token_to_its_parent() {
    let passport = make(SELF_VALIDATING, &[a_user()]).unwrap();
    let authenticator = authenticator(&[AUTHENTICATOR], passport);
    let mut passport = authenticator.authenticate(&request()).unwrap();
    let token = authenticator.create_token(&mut passport, "main").unwrap();
    assert_eq!(token.get_user_identifier(), "a");
}

#[test]
fn an_authenticator_must_give_a_passport() {
    let given = authenticator(&[AUTHENTICATOR], Value::Null).authenticate(&request());
    assert_eq!(
        given.unwrap_err().to_string(),
        "TypeError: App\\Own::authenticate(): Return value must be of type \
         Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Passport, null returned"
    );
}

#[test]
fn success_without_a_response_continues_the_request() {
    let authenticator = authenticator(&[AUTHENTICATOR], Value::Null);
    let given = authenticator.on_authentication_success(&request(), &NullToken::new_ref(), "main");
    assert!(given.unwrap().is_none());
}

#[test]
fn another_answer_to_a_failure_is_an_error() {
    let authenticator = authenticator(&[AUTHENTICATOR], Value::Null);
    let error = Error::new(Class::Authentication, "first");
    let given = authenticator.on_authentication_failure(&request(), &error);
    assert_eq!(
        given.unwrap_err().to_string(),
        "TypeError: App\\Own::onAuthenticationFailure(): Return value must be of type \
         ?Symfony\\Component\\HttpFoundation\\Response, string returned"
    );
}

#[rstest]
#[case::plain(&[AUTHENTICATOR], (false, false))]
#[case::interactive(&[AUTHENTICATOR, INTERACTIVE], (true, false))]
#[case::entry_point(&[AUTHENTICATOR, ENTRY_POINT_INTERFACE], (false, true))]
fn the_interfaces_of_the_class_count(
    #[case] interfaces: &'static [&'static str],
    #[case] expected: (bool, bool),
) {
    let authenticator = authenticator(interfaces, Value::Null);
    let is_entry_point = authenticator.as_entry_point().is_some();
    assert_eq!((authenticator.is_interactive(), is_entry_point), expected);
}

#[test]
fn the_manager_gives_the_object_of_the_application() {
    let authenticator = authenticator(&[AUTHENTICATOR], Value::Null);
    let object: Object = Arc::clone(authenticator.php_object().unwrap());
    assert!(object.downcast_ref::<Own>().is_some());
}
