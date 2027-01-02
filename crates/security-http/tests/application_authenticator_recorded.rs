//! An authenticator, a token, an exception and a response of an application's
//! own classes, which are PHP objects here, in the `AuthenticatorManager`.
//! Checked against `tests/data/application_authenticator.json`, recorded by
//! `oracle/recorders/security_application_authenticator.php`
//! (`scripts/record.sh security-application-authenticator`).
//!
//! Upstream: none

#![expect(
    clippy::unwrap_used,
    reason = "the helpers of the tests stop a test as a test does"
)]

use std::fmt;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_security_http::authentication::authenticator_manager::{
    AUTHENTICATOR_INTERFACE, AuthenticatorManager, AuthenticatorManagerInterface,
};
use php2rs_rustfony_security_http::authentication::expose_security_level::ExposeSecurityLevel;
use php2rs_rustfony_security_http::authenticator::passport::badge::{
    csrf_token_badge, remember_me_badge, user_badge,
};
use php2rs_rustfony_security_http::authenticator::passport::credentials::{
    custom_credentials, password_credentials,
};
use php2rs_rustfony_security_http::authenticator::passport::passport_object::{
    PASSPORT, SELF_VALIDATING_PASSPORT, construct,
};
use php2rs_rustfony_security_http::event::CheckPassportEvent;
use php2rs_rustfony_security_http::event::event_object::with_value;
use rstest::rstest;
use serde_json::{Value as Json, json};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface, Listener};
use symfony_http_foundation::json_response::{self, JsonResponse};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::response_object::ResponseObject;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::authentication::token::abstract_token::{
    AbstractToken, AbstractTokenSubclass, call_token_method,
};
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authentication::token::token_interface::{
    TOKEN_INTERFACE, token_of, token_value,
};
use symfony_security_core::user::InMemoryUser;
use symfony_security_core::user::user_interface::{user_of, user_value};

use crate::common::create_request;

fn text(value: &Value) -> String {
    let text = value.to_php_string().unwrap();
    text.to_string_lossy().into_owned()
}

/// `$object->$method(...$arguments)`.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let object = object.as_object().unwrap();
    object.call_method(method, arguments).unwrap()
}

/// `AppToken` of the recorder.
#[derive(Debug)]
struct AppToken(AbstractToken, String);

impl AbstractTokenSubclass for AppToken {
    fn abstract_token(&self) -> &AbstractToken {
        &self.0
    }

    fn serialize_data(&self) -> PhpArray {
        self.0.serialize_data()
    }
}

impl PhpObject for AppToken {
    fn class(&self) -> &'static str {
        "AppToken"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == TOKEN_INTERFACE
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name == "getCredentials" {
            return Some(Ok(self.1.as_str().into()));
        }
        call_token_method(self, name, arguments)
    }
}

/// `AppException` of the recorder.
#[derive(Debug)]
struct AppException;

impl AppException {
    const MESSAGE: &str = "The message of the application";

    fn thrown() -> Thrown {
        Thrown {
            object: Some(Arc::new(Self)),
            ..Thrown::new("AppException", Self::MESSAGE, 0)
        }
    }
}

impl PhpObject for AppException {
    fn class(&self) -> &'static str {
        "AppException"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            "Symfony\\Component\\Security\\Core\\Exception\\AuthenticationException",
            "Throwable",
        ]
        .contains(&class)
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name {
            "getMessage" => Self::MESSAGE.into(),
            "getMessageKey" => "The key of the application".into(),
            _ => return None,
        }))
    }
}

/// `new AppResponse($text, $status)` of the recorder.
fn app_response(text: &str, status: i64) -> Value {
    let response =
        JsonResponse::new(Value::Null, status, Vec::<(&str, &str)>::new(), false).unwrap();
    let text = text.to_owned();
    let response = ResponseObject::extended(
        response.into(),
        "AppResponse",
        Arc::new(move |this, name, arguments| match name {
            "getText" => Some(Ok(text.as_str().into())),
            "setData" => {
                let mut data = arguments.first().and_then(Value::as_array).cloned();
                let data = data.get_or_insert_default();
                data.insert("text", text.as_str().into());
                let parent = this.as_object()?.downcast_ref::<ResponseObject>()?;
                parent.call_parent("setData", &[data.clone().into()])
            }
            _ => None,
        }),
    );
    call(&response, "setData", &[]).unwrap();
    response
}

/// What the recorder writes of a value.
fn shown(value: &Value) -> Json {
    let Some(object) = value.as_object() else {
        return text(value).into();
    };
    let class = object.class();
    if let Some(request) = RequestObject::handle(value) {
        let path = request.with_mut(Request::get_path_info).unwrap();
        return format!("{class} {}", path.to_string_lossy()).into();
    }
    if let Some(token) = token_of(value) {
        let roles = token.get_role_names().join(",");
        return format!("{class} {} {roles}", token.get_user_identifier()).into();
    }
    if object.instance_of("Throwable") {
        let message = text(&call(value, "getMessage", &[]).unwrap());
        return format!("{class} {message}").into();
    }
    let badges = call(value, "getBadges", &[]).unwrap();
    let badges = badges.as_array().unwrap().iter().map(|(class, _)| {
        let class = String::from_utf8(class.bytes().into_owned()).unwrap();
        class.rsplit('\\').next().unwrap().to_owned()
    });
    format!("{class} {}", badges.collect::<Vec<_>>().join(",")).into()
}

/// `AppAuthenticator` of the recorder; its passport is that of a case.
struct AppAuthenticator {
    case: String,
    calls: Mutex<Vec<Json>>,
}

impl fmt::Debug for AppAuthenticator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AppAuthenticator")
    }
}

impl AppAuthenticator {
    fn create_token(passport: &Value) -> Result<Value, Thrown> {
        let user = user_of(&call(passport, "getUser", &[])?).unwrap();
        let credentials = call(passport, "getAttribute", &["token".into(), "none".into()])?;
        let token = AbstractToken::new(user.get_roles());
        token.set_user(user);
        Ok(Value::new_object(AppToken(token, text(&credentials))))
    }
}

impl PhpObject for AppAuthenticator {
    fn class(&self) -> &'static str {
        "AppAuthenticator"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == AUTHENTICATOR_INTERFACE
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let mut recorded = vec![Json::from(name)];
        recorded.extend(arguments.iter().map(shown));
        let result = match name {
            "supports" => Ok(true.into()),
            "authenticate" => passport(&self.case),
            "createToken" => Self::create_token(&arguments[0]),
            "onAuthenticationSuccess" => Ok(if self.case == "signs_in_with_a_response" {
                app_response("welcome", 202)
            } else {
                Value::Null
            }),
            "onAuthenticationFailure" => {
                let key = text(&call(&arguments[1], "getMessageKey", &[]).unwrap());
                recorded.push(key.as_str().into());
                Ok(app_response(&key, 401))
            }
            _ => return None,
        };
        self.calls.lock().unwrap().push(recorded.into());
        Some(result)
    }
}

/// The user loader of the recorder.
fn load_user() -> Value {
    Closure::object(|arguments| {
        let attributes = arguments.get(1).and_then(Value::as_array);
        let roles = attributes.and_then(|attributes| attributes.get(&"roles".into()));
        let roles = roles.and_then(Value::as_array).map_or_else(
            || vec!["ROLE_USER".to_owned()],
            |roles| roles.values().map(text).collect(),
        );
        let user =
            InMemoryUser::new(Some(&text(&arguments[0])), Some("hash"), roles, true).unwrap();
        user_value(&user.into_ref())
    })
}

/// `new $class(...$arguments)`.
fn new(class: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    construct(class, arguments).unwrap()
}

/// The passport of a case, or the exception of the authenticator.
fn passport(case: &str) -> Result<Value, Thrown> {
    let valid = |arguments: &[Value]| {
        let badge = new(user_badge::CLASS, arguments)?;
        new(SELF_VALIDATING_PASSPORT, &[badge])
    };
    let anna = || new(user_badge::CLASS, &["anna".into(), load_user()]);
    let normalizer = |normalize: fn(&str) -> String| {
        let normalize = Closure::object(move |given| normalize(&text(&given[0])).as_str().into());
        valid(&["ANNA".into(), load_user(), Value::Null, normalize])
    };
    let custom = |given: &str| {
        let checker = Closure::object(|given| {
            let user = user_of(&given[1]).unwrap();
            (text(&given[0]) == user.get_user_identifier()).into()
        });
        let credentials = new(custom_credentials::CLASS, &[checker, given.into()])?;
        new(PASSPORT, &[anna()?, credentials])
    };
    match case {
        "attributes" => {
            let roles = PhpArray::list(["ROLE_ADMIN".into(), "ROLE_API".into()]);
            let attributes = php_array! {"roles" => roles};
            valid(&["anna".into(), load_user(), attributes.into()])
        }
        "normalizer" => normalizer(str::to_lowercase),
        "empty_after_the_normalizer" => normalizer(|_| String::new()),
        "set_user_loader" => {
            let badge = new(user_badge::CLASS, &["anna".into()])?;
            call(&badge, "setUserLoader", &[load_user()])?;
            let passport = new(SELF_VALIDATING_PASSPORT, &[badge])?;
            call(
                &passport,
                "setAttribute",
                &["token".into(), "secret".into()],
            )?;
            Ok(passport)
        }
        "no_user" => valid(&["anna".into(), Closure::object(|_| Value::Null)]),
        "another_value" => valid(&["anna".into(), Closure::object(|_| "text".into())]),
        "no_loader" => valid(&["anna".into()]),
        "empty_identifier" => valid(&["".into(), load_user()]),
        "own_exception" => Err(AppException::thrown()),
        "another_exception" => Err(Thrown::new("DomainException", "stop", 0)),
        "right_credentials" => custom("anna"),
        "wrong_credentials" => custom("other"),
        "badges" => {
            let badge = new(remember_me_badge::CLASS, &[php_array! {"p" => 1}.into()])?;
            let badges = PhpArray::list([badge]).into();
            new(SELF_VALIDATING_PASSPORT, &[anna()?, badges])
        }
        "open_badge" => {
            let badge = new(csrf_token_badge::CLASS, &["login".into(), "value".into()])?;
            let badges = PhpArray::list([badge]).into();
            new(SELF_VALIDATING_PASSPORT, &[anna()?, badges])
        }
        "open_password" => {
            let password = new(password_credentials::CLASS, &["secret".into()])?;
            new(PASSPORT, &[anna()?, password])
        }
        "wrong_credentials_class" => {
            let badge = new(remember_me_badge::CLASS, &[])?;
            new(PASSPORT, &[anna()?, badge])
        }
        _ => valid(&["anna".into(), load_user()]),
    }
}

/// The listener of the recorder, which checks custom credentials.
fn check_credentials(event: &Value) -> Result<(), Thrown> {
    let passport = call(event, "getPassport", &[])?;
    let class: Value = custom_credentials::CLASS.into();
    if call(&passport, "hasBadge", std::slice::from_ref(&class))?.is_truthy() {
        let credentials = call(&passport, "getBadge", &[class])?;
        let user = call(&passport, "getUser", &[])?;
        call(&credentials, "executeCustomChecker", &[user])?;
    }
    Ok(())
}

fn shown_response(response: &ResponseHandle) -> Json {
    let value = ResponseObject::value(response.clone());
    let object = value.as_object().unwrap();
    json!([
        object.class(),
        text(&call(&value, "getText", &[]).unwrap()),
        response.with(Response::get_status_code),
        text(&call(&value, "getContent", &[]).unwrap()),
        object.instance_of(json_response::CLASS),
    ])
}

fn thrown(error: &Throwable) -> String {
    if let Some(error) = error.downcast_ref::<symfony_security_core::Error>() {
        let error = error.to_thrown();
        return format!("{}: {}", error.class, error.message.to_string_lossy());
    }
    error.to_string()
}

/// The result of a case in the form of the record.
fn run(name: &str) -> Json {
    let authenticator = Arc::new(AppAuthenticator {
        case: name.to_owned(),
        calls: Mutex::default(),
    });
    let storage = Arc::new(TokenStorage::new());
    let dispatcher = EventDispatcher::new();
    dispatcher
        .add_listener(
            CheckPassportEvent::CLASS,
            Listener::closure(|event, _, _| {
                with_value(event, &mut |event| Ok(check_credentials(event)?)).unwrap()
            }),
            0,
        )
        .unwrap();
    let manager = AuthenticatorManager::new(
        vec![Value::Object(authenticator.clone())],
        storage.clone(),
        Arc::new(dispatcher),
        "main",
        None,
        ExposeSecurityLevel::None,
        Vec::new(),
    );
    let request = create_request("/page", "GET", PhpArray::new());
    let response = manager
        .supports(&request)
        .and_then(|_| manager.authenticate_request(&request));
    let token = storage.get_token().unwrap().map(|token| {
        let token = token_value(&token);
        let credentials = call(&token, "getCredentials", &[]).unwrap();
        json!([shown(&token), text(&credentials)])
    });
    let calls = authenticator.calls.lock().unwrap().clone();
    match response {
        Ok(response) => {
            let response = response.as_ref().map(shown_response);
            json!({"name": name, "calls": calls, "response": response, "token": token})
        }
        Err(error) => {
            json!({"name": name, "calls": calls, "throws": thrown(&error), "token": token})
        }
    }
}

#[rstest]
#[case::signs_in("signs_in")]
#[case::signs_in_with_a_response("signs_in_with_a_response")]
#[case::attributes("attributes")]
#[case::normalizer("normalizer")]
#[case::empty_after_the_normalizer("empty_after_the_normalizer")]
#[case::set_user_loader("set_user_loader")]
#[case::no_user("no_user")]
#[case::another_value("another_value")]
#[case::no_loader("no_loader")]
#[case::empty_identifier("empty_identifier")]
#[case::own_exception("own_exception")]
#[case::another_exception("another_exception")]
#[case::right_credentials("right_credentials")]
#[case::wrong_credentials("wrong_credentials")]
#[case::badges("badges")]
#[case::open_badge("open_badge")]
#[case::open_password("open_password")]
#[case::wrong_credentials_class("wrong_credentials_class")]
fn the_firewall_uses_the_classes_of_an_application_as_php(#[case] name: &str) {
    let cases: Json =
        serde_json::from_str(include_str!("data/application_authenticator.json")).unwrap();
    let mut cases = cases.as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    assert_eq!(&run(name), case);
}
