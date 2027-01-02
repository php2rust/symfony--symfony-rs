//! The security events, the passport and its badges as PHP objects, checked
//! against `tests/data/event_object.json`, recorded by
//! `oracle/recorders/security_event_object.php`
//! (`scripts/record.sh security-events`). The record has the calls of each
//! case, which a listener makes here by name.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{
    Handle, PhpArray, PhpObject, Thrown, Value, json, php_array,
};
use php2rs_rustfony_security_http::authentication::AuthenticatorInterface;
use php2rs_rustfony_security_http::authenticator::passport::badge::{
    CsrfTokenBadge, PasswordUpgradeBadge, RememberMeBadge, UserBadge,
};
use php2rs_rustfony_security_http::authenticator::passport::credentials::PasswordCredentials;
use php2rs_rustfony_security_http::authenticator::passport::{Passport, passport_object};
use php2rs_rustfony_security_http::event::event_object::{with_event, with_value};
use php2rs_rustfony_security_http::event::{
    AuthenticationTokenCreatedEvent, CheckPassportEvent, CheckRefreshedUserEvent,
    InteractiveLoginEvent, LoginFailureEvent, LoginSuccessEvent, LogoutEvent,
    OidcAuthorizationRequestEvent, SwitchUserEvent, TokenDeauthenticatedEvent,
};
use rstest::rstest;
use serde_json::{Value as Json, json};
use symfony_event_dispatcher::EventObject;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::redirect_response;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::response_object::ResponseObject;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::token_interface::{token_of, token_value};
use symfony_security_core::authentication::token::{TokenRef, UsernamePasswordToken};
use symfony_security_core::event::{AuthenticationEvent, AuthenticationSuccessEvent};
use symfony_security_core::exception::Class;
use symfony_security_core::exception_object::ExceptionObject;
use symfony_security_core::user::user_interface::user_of;
use symfony_security_core::user::{InMemoryUser, UserRef};

/// An authenticator that the events only hold.
struct HeldAuthenticator;

impl AuthenticatorInterface for HeldAuthenticator {
    fn class(&self) -> &'static str {
        "HeldAuthenticator"
    }

    fn supports(&self, _: &RequestHandle) -> Result<Option<bool>, Throwable> {
        Ok(None)
    }

    fn authenticate(&self, _: &RequestHandle) -> Result<Passport, Throwable> {
        unreachable!("no case signs in")
    }

    fn create_token(&self, _: &mut Passport, _: &str) -> Result<TokenRef, Throwable> {
        unreachable!("no case makes a token")
    }

    fn on_authentication_success(
        &self,
        _: &RequestHandle,
        _: &TokenRef,
        _: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        Ok(None)
    }

    fn on_authentication_failure(
        &self,
        _: &RequestHandle,
        _: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        Ok(None)
    }
}

fn request() -> RequestHandle {
    Handle::new(Request::create("/page").unwrap())
}

fn user(name: &str) -> UserRef {
    let roles = vec!["ROLE_USER".to_owned()];
    Arc::new(InMemoryUser::new(Some(name), Some("hash"), roles, true).unwrap())
}

fn token(name: &str) -> TokenRef {
    let roles = vec!["ROLE_USER".to_owned()];
    Arc::new(UsernamePasswordToken::new(user(name), "main", roles).unwrap())
}

fn exception(class: Class, message: &str) -> Error {
    Error::new(class, message)
}

fn passport() -> Passport {
    let loader = Arc::new(|name: &str, _: Option<&PhpArray>| Ok(Some(user(name))));
    let attributes = php_array!["a" => 1];
    let badge = UserBadge::new("anna", Some(loader), Some(attributes), None).unwrap();
    Passport::new(
        badge,
        PasswordCredentials::new("secret"),
        vec![
            Arc::new(RememberMeBadge::new(php_array!["p" => 1])),
            Arc::new(CsrfTokenBadge::new("login", Some("value".to_owned()))),
            Arc::new(PasswordUpgradeBadge::new("secret", None)),
        ],
    )
}

fn login_failure(
    response: Option<ResponseHandle>,
    passport: Option<Passport>,
) -> LoginFailureEvent {
    LoginFailureEvent::new(
        exception(Class::BadCredentials, "first"),
        Arc::new(HeldAuthenticator),
        request(),
        response,
        "main",
        passport,
    )
}

/// The event that the recorder makes for the case.
fn event(case: &str) -> Box<dyn EventObject> {
    match case {
        "logout" => Box::new(LogoutEvent::new(request(), Some(token("anna")))),
        "logout_without_a_token" => Box::new(LogoutEvent::new(request(), None)),
        "interactive_login" => Box::new(InteractiveLoginEvent::new(request(), token("anna"))),
        "switch_user" => {
            let token = Some(token("anna"));
            Box::new(SwitchUserEvent::new(request(), user("other"), token))
        }
        "login_failure" => Box::new(login_failure(None, None)),
        "login_failure_with_a_passport" => {
            let first = Response::new(Some("first"), 200, ResponseHeaderBag::empty()).unwrap();
            Box::new(login_failure(Some(Handle::new(first)), Some(passport())))
        }
        "check_passport" => {
            let authenticator = Arc::new(HeldAuthenticator);
            Box::new(CheckPassportEvent::new(authenticator, passport()))
        }
        "token_created" => {
            let token = token("anna");
            Box::new(AuthenticationTokenCreatedEvent::new(token, passport()))
        }
        "check_refreshed_user" => Box::new(CheckRefreshedUserEvent::new(
            token("anna"),
            user("before"),
            user("after"),
            false,
        )),
        "token_deauthenticated" => {
            let gone = exception(Class::UserNotFound(None), "gone");
            let event = TokenDeauthenticatedEvent::new(token("anna"), request());
            let providers = vec!["App\\Provider".to_owned()];
            Box::new(event.with_reason(Some("changed".to_owned()), providers, Some(gone)))
        }
        "oidc_request" => {
            let parameters = vec![("scope".to_owned(), "openid".to_owned())];
            Box::new(OidcAuthorizationRequestEvent::new(
                request(),
                "main",
                parameters,
            ))
        }
        "authentication" => Box::new(AuthenticationEvent::new(token("anna"))),
        "authentication_success" => Box::new(AuthenticationSuccessEvent::new(token("anna"))),
        _ => Box::new(LoginSuccessEvent::new(
            Arc::new(HeldAuthenticator),
            passport(),
            token("anna"),
            request(),
            None,
            "main",
            Some(token("old")),
        )),
    }
}

fn made(argument: &Json) -> Value {
    match argument.as_str() {
        Some("@redirect") => {
            ResponseObject::construct(redirect_response::CLASS, &["/other".into()])
                .unwrap()
                .unwrap()
        }
        Some("@exception") => ExceptionObject::value(exception(Class::BadCredentials, "second")),
        Some("@token") => token_value(&token("second")),
        _ => json::decode_assoc(argument.to_string().as_bytes(), 512, false).unwrap(),
    }
}

/// What a method gives, in the form of the record.
fn shown(value: &Value) -> Json {
    if let Some(array) = value.as_array().filter(|array| !array.is_list()) {
        let name = |key: Vec<u8>| String::from_utf8(key).unwrap();
        let entries = array.iter();
        return entries
            .map(|(key, value)| (name(key.bytes().into_owned()), shown(value)))
            .collect::<serde_json::Map<_, _>>()
            .into();
    }
    let Some(object) = value.as_object() else {
        let text = json::encode(value, 0, 512).unwrap().json.unwrap();
        return serde_json::from_str(&text).unwrap();
    };
    let class = object.class();
    if let Some(response) = ResponseObject::handle(value) {
        let status = response.with(Response::get_status_code);
        return format!("{class} {status}").into();
    }
    if let Some(request) = RequestObject::handle(value) {
        let path = request.with_mut(Request::get_path_info).unwrap();
        return format!("{class} {}", path.to_string_lossy()).into();
    }
    if let Some(token) = token_of(value) {
        return format!("{class} {}", token.get_user_identifier()).into();
    }
    if let Some(user) = user_of(value) {
        return format!("{class} {}", user.get_user_identifier()).into();
    }
    if object.instance_of("Throwable") {
        let message = object.call_method("getMessage", &[]).unwrap().unwrap();
        let message = message.to_php_string().unwrap();
        return format!("{class} {}", message.to_string_lossy()).into();
    }
    class.into()
}

/// `$object->$method(...$arguments)` of the record.
fn call(object: &Value, method: &Json, arguments: &[Json]) -> Result<Value, Thrown> {
    let arguments: Vec<Value> = arguments.iter().map(made).collect();
    let object = object.as_object().unwrap();
    object
        .call_method(method.as_str().unwrap(), &arguments)
        .unwrap()
}

/// The calls of a case by a listener, in the form of the record.
fn replay(case: &Json) -> Json {
    let mut event = event(case["name"].as_str().unwrap());
    let mut replayed = case.clone();
    let mut listener = |value: &Value| {
        let mut value = value.clone();
        for via in case["via"].as_array().unwrap() {
            let via = via.as_array().unwrap();
            value = call(&value, &via[0], &via[1..]).unwrap();
        }
        let object = value.as_object().unwrap();
        replayed["class"] = object.class().into();
        let parents = replayed["parents"].as_array_mut().unwrap();
        parents.retain(|parent| object.instance_of(parent.as_str().unwrap()));
        for recorded in replayed["calls"].as_array_mut().unwrap() {
            let (method, given) = (recorded["method"].clone(), recorded["arguments"].clone());
            *recorded = match call(&value, &method, given.as_array().unwrap()) {
                Ok(value) => json!({"method": method, "arguments": given, "gives": shown(&value)}),
                Err(error) => {
                    let error = format!("{}: {}", error.class, error.message.to_string_lossy());
                    json!({"method": method, "arguments": given, "throws": error})
                }
            };
        }
        Ok(())
    };
    with_value(&mut *event, &mut listener).unwrap().unwrap();
    replayed
}

#[rstest]
#[case::logout("logout")]
#[case::logout_without_a_token("logout_without_a_token")]
#[case::interactive_login("interactive_login")]
#[case::switch_user("switch_user")]
#[case::login_success("login_success")]
#[case::login_failure("login_failure")]
#[case::login_failure_with_a_passport("login_failure_with_a_passport")]
#[case::check_passport("check_passport")]
#[case::token_created("token_created")]
#[case::check_refreshed_user("check_refreshed_user")]
#[case::token_deauthenticated("token_deauthenticated")]
#[case::oidc_request("oidc_request")]
#[case::authentication("authentication")]
#[case::authentication_success("authentication_success")]
#[case::passport("passport")]
#[case::user_badge("user_badge")]
#[case::credentials("credentials")]
#[case::remember_me_badge("remember_me_badge")]
#[case::csrf_badge("csrf_badge")]
#[case::password_upgrade_badge("password_upgrade_badge")]
fn a_listener_uses_the_event_as_in_php(#[case] name: &str) {
    let cases: Json = serde_json::from_str(include_str!("data/event_object.json")).unwrap();
    let mut cases = cases.as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    assert_eq!(&replay(case), case);
}

/// A badge class of an application.
#[derive(Debug)]
struct ApplicationBadge;

impl PhpObject for ApplicationBadge {
    fn class(&self) -> &'static str {
        "App\\Security\\OwnBadge"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [self.class(), passport_object::BADGE_INTERFACE].contains(&class)
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        (name == "isResolved").then_some(Ok(Value::Bool(true)))
    }
}

/// `$event->getPassport()->addBadge(new OwnBadge())` in a listener.
fn add_own_badge(event: &mut CheckPassportEvent) {
    let mut listener = |value: &Value| {
        let badge = Value::new_object(ApplicationBadge);
        let passport = call(value, &json!("getPassport"), &[]).unwrap();
        let passport = passport.as_object().unwrap();
        passport.call_method("addBadge", &[badge]).unwrap().unwrap();
        Ok(())
    };
    with_value(event, &mut listener).unwrap().unwrap();
}

#[test]
fn the_passport_keeps_the_badge_of_an_application() {
    let mut event = CheckPassportEvent::new(Arc::new(HeldAuthenticator), passport());
    add_own_badge(&mut event);
    let badge = event.get_passport().get_badge("App\\Security\\OwnBadge");
    assert!(badge.unwrap().is_resolved());
}

/// `$this->decorated->onLogout($event)`: a listener of the port changes the
/// event of the application's listener.
#[test]
fn a_listener_of_the_port_changes_the_event_of_the_application() {
    let mut event = LogoutEvent::new(request(), None);
    let mut listener = |value: &Value| {
        let mut ported = |event: &mut dyn EventObject| {
            let event = event.downcast_mut::<LogoutEvent>().unwrap();
            event.set_response(Handle::new(Response::default()));
            Ok(())
        };
        with_event(value, &mut ported).unwrap().unwrap();
        Ok(())
    };
    with_value(&mut event, &mut listener).unwrap().unwrap();
    assert!(event.get_response().is_some());
}
