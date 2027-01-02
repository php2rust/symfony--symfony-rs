//! A user provider, a user checker and a request matcher that an
//! application writes as PHP classes, in the services of the bundle,
//! checked against the cases of the same name in
//! `tests/data/objects_by_name.json` (see `objects_by_name.rs`).
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_security_bundle::services::authentication_listeners::user_checker_of;
use php2rs_rustfony_security_bundle::services::user_provider_of;
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_matcher_object::REQUEST_MATCHER_INTERFACE;
use symfony_http_foundation::request_object::RequestObject;
use symfony_security_core::authentication::token::{TokenRef, UsernamePasswordToken};
use symfony_security_core::exception::{Class, Error};
use symfony_security_core::user::ObjectUser;
use symfony_security_core::user::php_objects::{
    PASSWORD_UPGRADER_INTERFACE, USER_CHECKER_INTERFACE, USER_PROVIDER_INTERFACE,
};
use symfony_security_http::authentication::authenticator_manager::AuthenticatorObject;

use crate::objects_by_name::{AppUser, Case, call, construct, list, recorded, told, user};

const EXCEPTIONS: &str = "Symfony\\Component\\Security\\Core\\Exception\\";

/// What an object was asked.
type Log = Mutex<Vec<Value>>;

fn shown(log: &Log) -> Value {
    PhpArray::list(log.lock().unwrap().clone()).into()
}

/// `AppUsers` of the recorder.
#[derive(Debug, Default)]
struct AppUsers(Log);

impl PhpObject for AppUsers {
    fn class(&self) -> &'static str {
        "AppUsers"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [USER_PROVIDER_INTERFACE, PASSWORD_UPGRADER_INTERFACE].contains(&class)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Case> {
        let given = match name {
            "refreshUser" => call(&arguments[0], "getUserIdentifier", &[]).unwrap(),
            "upgradePassword" => arguments[1].clone(),
            _ => arguments[0].clone(),
        };
        let mut log = self.0.lock().unwrap();
        log.push(php_array![name, given.clone()].into());
        Some(match name {
            "refreshUser" => Ok(arguments[0].clone()),
            "supportsClass" => Ok((given == "AppUser".into()).into()),
            "upgradePassword" => Ok(Value::Null),
            "loadUserByIdentifier" if given == "app".into() => Ok(Value::new_object(AppUser)),
            "loadUserByIdentifier" => Err(AppError::user_not_found(given).thrown()),
            _ => return None,
        })
    }
}

/// An exception of the recorder, with its getters.
#[derive(Debug)]
struct AppError {
    class: String,
    parents: &'static [&'static str],
    message: &'static str,
    getters: Vec<(&'static str, Value)>,
}

impl AppError {
    fn user_not_found(identifier: Value) -> Self {
        let data = php_array![
            "{{ username }}" => identifier.clone(),
            "{{ user_identifier }}" => identifier.clone()
        ];
        Self {
            class: format!("{EXCEPTIONS}UserNotFoundException"),
            parents: &["AuthenticationException"],
            message: "No user.",
            getters: vec![
                ("getUserIdentifier", identifier),
                ("getMessageKey", "Username could not be found.".into()),
                ("getMessageData", data.into()),
            ],
        }
    }

    fn suspended() -> Self {
        let message = "Suspended for {{ days }} days.";
        Self {
            class: "SuspendedException".to_owned(),
            parents: &[
                "CustomUserMessageAccountStatusException",
                "AccountStatusException",
                "AuthenticationException",
            ],
            message,
            getters: vec![
                ("getMessageKey", message.into()),
                ("getMessageData", php_array!["{{ days }}" => 3].into()),
            ],
        }
    }

    fn thrown(self) -> Thrown {
        Thrown::from_object(Arc::new(self))
    }
}

impl PhpObject for AppError {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let short = class.strip_prefix(EXCEPTIONS).unwrap_or(class);
        class == self.class || self.parents.contains(&short)
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Case> {
        if name == "getMessage" {
            return Some(Ok(self.message.into()));
        }
        let (_, value) = self.getters.iter().find(|(getter, _)| *getter == name)?;
        Some(Ok(value.clone()))
    }
}

/// `AppChecker` of the recorder.
#[derive(Debug, Default)]
struct AppChecker(Log);

impl PhpObject for AppChecker {
    fn class(&self) -> &'static str {
        "AppChecker"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == USER_CHECKER_INTERFACE
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Case> {
        let identifier = |of: &Value| match of {
            Value::Null => Value::Null,
            of => call(of, "getUserIdentifier", &[]).unwrap(),
        };
        let user = identifier(&arguments[0]);
        let mut entry = vec![name.into(), user.clone()];
        entry.extend(arguments.get(1).map(identifier));
        self.0.lock().unwrap().push(PhpArray::list(entry).into());
        if name == "checkPreAuth" && user == "anna".into() {
            return Some(Err(AppError::suspended().thrown()));
        }
        Some(Ok(Value::Null))
    }
}

/// `AppMatcher` of the recorder.
#[derive(Debug)]
struct AppMatcher;

impl PhpObject for AppMatcher {
    fn class(&self) -> &'static str {
        "AppMatcher"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == REQUEST_MATCHER_INTERFACE
    }

    fn call_method(&self, _: &str, arguments: &[Value]) -> Option<Case> {
        let path = call(&arguments[0], "getPathInfo", &[]).unwrap();
        let attributes = arguments[0].as_object()?.property(b"attributes")?;
        call(&attributes, "set", &["seen".into(), path.clone()]).unwrap();
        let path = path.to_php_string()?;
        Some(Ok(path.as_bytes().starts_with(b"/app").into()))
    }
}

fn an_own_user_provider() -> Result<Value, Error> {
    let users = Arc::new(AppUsers::default());
    let chain = construct(
        "Symfony\\Component\\Security\\Core\\User\\ChainUserProvider",
        &php_array![php_array![Value::Object(Arc::clone(&users) as _)]],
    );
    let chain = user_provider_of(&chain).unwrap();
    let user = chain.load_user_by_identifier("app")?;
    let refreshed = chain.refresh_user(&user)?;
    Ok(list([
        Ok(user.class().into()),
        Ok(refreshed.class().into()),
        Ok(chain.supports_class("AppUser").into()),
        Ok(chain.supports_class("Other").into()),
        Ok(shown(&users.0)),
    ])?)
}

fn is_a<const N: usize>(error: &Error, classes: [&str; N]) -> [Case; N] {
    classes.map(|class| Ok(error.is_a(class).into()))
}

fn a_user_that_the_own_provider_does_not_know() -> Case {
    let users = user_provider_of(&Value::new_object(AppUsers::default())).unwrap();
    let error = users.load_user_by_identifier("eve").unwrap_err();
    let [authentication, account_status] = is_a(
        &error,
        ["AuthenticationException", "AccountStatusException"],
    );
    list([
        Ok(error.class.name().into()),
        Ok(error.message.as_str().into()),
        Ok(error.user_identifier().map_or(Value::Null, Value::from)),
        Ok(error.message_key().into()),
        Ok(error.message_data().into()),
        authentication,
        account_status,
    ])
}

fn chain_checker(checker: &Arc<AppChecker>) -> Value {
    construct(
        "Symfony\\Component\\Security\\Core\\User\\ChainUserChecker",
        &php_array![php_array![Value::Object(Arc::clone(checker) as _)]],
    )
}

fn an_own_user_checker() -> Result<Value, Error> {
    let checker = Arc::new(AppChecker::default());
    let chain = user_checker_of(&chain_checker(&checker)).unwrap();
    let app_user = ObjectUser::user(Arc::new(AppUser));
    let token = UsernamePasswordToken::new(user(), "main", Vec::new())?;
    let token: TokenRef = Arc::new(token);
    chain.check_pre_auth(&app_user)?;
    chain.check_post_auth(&app_user, Some(&token))?;
    chain.check_post_auth(&app_user, None)?;
    Ok(shown(&checker.0))
}

fn an_own_user_checker_that_refuses() -> Case {
    let chain = user_checker_of(&chain_checker(&Arc::default())).unwrap();
    let error = chain.check_pre_auth(&user()).unwrap_err();
    let [authentication, account_status, custom, disabled] = is_a(
        &error,
        [
            "AuthenticationException",
            "AccountStatusException",
            "CustomUserMessageAccountStatusException",
            "DisabledException",
        ],
    );
    list([
        Ok(error.class.name().into()),
        Ok(error.message.as_str().into()),
        Ok(error.message_key().into()),
        Ok(error.message_data().into()),
        authentication,
        account_status,
        custom,
        disabled,
    ])
}

fn path_matcher() -> Value {
    construct(
        "Symfony\\Component\\HttpFoundation\\RequestMatcher\\PathRequestMatcher",
        &php_array!["^/a"],
    )
}

fn request(path: &str) -> Value {
    RequestObject::value(Handle::new(Request::create(path).unwrap()))
}

fn a_request_matcher() -> Case {
    list(["/a/b", "/b"].map(|path| call(&path_matcher(), "matches", &[request(path)])))
}

fn an_own_request_matcher() -> Case {
    let matchers = php_array![path_matcher(), Value::new_object(AppMatcher)];
    let chain = construct(
        "Symfony\\Component\\HttpFoundation\\ChainRequestMatcher",
        &php_array![matchers],
    );
    list(["/app/x", "/a", "/b"].map(|path| {
        let request = request(path);
        let attributes = request.as_object().unwrap().property(b"attributes");
        list([
            call(&chain, "matches", &[request]),
            call(&attributes.unwrap(), "get", &["seen".into()]),
        ])
    }))
}

#[rstest]
#[case::an_own_user_provider(
    "an_own_user_provider",
    an_own_user_provider().map_err(|error| error.to_thrown())
)]
#[case::a_user_that_the_own_provider_does_not_know(
    "a_user_that_the_own_provider_does_not_know",
    a_user_that_the_own_provider_does_not_know()
)]
#[case::an_own_user_checker(
    "an_own_user_checker",
    an_own_user_checker().map_err(|error| error.to_thrown())
)]
#[case::an_own_user_checker_that_refuses(
    "an_own_user_checker_that_refuses",
    an_own_user_checker_that_refuses()
)]
#[case::a_request_matcher("a_request_matcher", a_request_matcher())]
#[case::an_own_request_matcher("an_own_request_matcher", an_own_request_matcher())]
fn the_objects_of_an_application_work_as_in_php(#[case] name: &str, #[case] actual: Case) {
    assert_eq!(told(actual), recorded(name));
}

/// A translator of an application: each message becomes `foo`.
#[derive(Debug)]
struct AppTranslator;

impl PhpObject for AppTranslator {
    fn class(&self) -> &'static str {
        "AppTranslator"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "Symfony\\Contracts\\Translation\\TranslatorInterface"
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Case> {
        (name == "trans").then(|| Ok("foo".into()))
    }
}

/// `testAuthenticationFailureWithTranslator()` of upstream's
/// `JsonLoginAuthenticatorTest`, with the method call of the service
/// `security.authenticator.json_login`.
#[test]
fn the_json_login_service_gets_the_translator() {
    let http_utils = construct(
        "Symfony\\Component\\Security\\Http\\HttpUtils",
        &php_array![],
    );
    let users = Value::new_object(AppUsers::default());
    let authenticator = construct(
        "Symfony\\Component\\Security\\Http\\Authenticator\\JsonLoginAuthenticator",
        &php_array![http_utils, users],
    );
    let translator = Value::new_object(AppTranslator);
    call(&authenticator, "setTranslator", &[translator]).unwrap();
    let request = Handle::new(Request::default());
    let response = AuthenticatorObject::of(&authenticator)
        .unwrap()
        .on_authentication_failure(&request, &Error::new(Class::Authentication, ""))
        .unwrap()
        .unwrap();
    let content = response.with(|r| r.get_content().unwrap().clone());
    assert_eq!(content.to_string_lossy(), r#"{"error":"foo"}"#);
}
