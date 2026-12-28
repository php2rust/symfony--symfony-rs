//! AppVariableTest.php at symfony/twig-bridge 934f61e2. Names and
//! assertions are PHPUnit's. `new Session()` (a native session, run in a
//! separate process upstream) is a session on a `MockArraySessionStorage`
//! here.
//!
//! Upstream: symfony/twig-bridge Tests/AppVariableTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, Value, php_array};
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::session::Session;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authentication::token::{NullToken, UsernamePasswordToken};
use symfony_security_core::user::{InMemoryUser, UserRef};
use symfony_translation::LocaleSwitcher;
use symfony_twig_bridge::AppVariable;
use symfony_twig_bridge::app_variable::Error;

fn set_up() -> AppVariable {
    AppVariable::new()
}

fn request(attributes: PhpArray) -> RequestHandle {
    Handle::new(
        Request::new(Parameters {
            attributes,
            ..Parameters::default()
        })
        .unwrap(),
    )
}

/// `setRequestStack($request)`.
fn set_request_stack(app_variable: &AppVariable, request: Option<RequestHandle>) {
    let request_stack = RequestStack::default();
    if let Some(request) = request {
        request_stack.push(request);
    }
    app_variable.set_request_stack(request_stack);
}

fn assert_runtime(result: Result<impl std::fmt::Debug, Error>, message: Option<&str>) {
    match result {
        Err(Error::Runtime(actual)) => {
            if let Some(message) = message {
                assert_eq!(actual, message);
            }
        }
        other => panic!("expected a RuntimeException, got {other:?}"),
    }
}

fn locales(values: &[Value]) -> PhpArray {
    (0_i64..)
        .map(Key::Int)
        .zip(values.iter().cloned())
        .collect()
}

/// `debugDataProvider()`.
#[test]
fn testDebug() {
    for (case, debug_flag) in [("debug on", true), ("debug off", false)] {
        let app_variable = set_up();
        app_variable.set_debug(debug_flag);
        assert_eq!(app_variable.get_debug().unwrap(), debug_flag, "{case}");
    }
}

#[test]
fn testEnvironment() {
    let app_variable = set_up();
    app_variable.set_environment("dev");
    assert_eq!(app_variable.get_environment().unwrap(), "dev");
}

#[test]
fn testGetSession() {
    let app_variable = set_up();
    let session = Arc::new(
        Session::new(
            Arc::new(MockArraySessionStorage::new("MOCKSESSID", None)),
            None,
            None,
            None,
        )
        .unwrap(),
    );
    let request = request(PhpArray::new());
    request.with_mut(|r| r.set_session(Arc::clone(&session) as Arc<dyn SessionInterface>));
    set_request_stack(&app_variable, Some(request));

    let actual = app_variable.get_session().unwrap().expect("a session");
    assert!(std::ptr::addr_eq(
        Arc::as_ptr(&actual),
        Arc::as_ptr(&session)
    ));
}

#[test]
fn testGetSessionWithNoRequest() {
    let app_variable = set_up();
    set_request_stack(&app_variable, None);
    assert!(app_variable.get_session().unwrap().is_none());
}

#[test]
fn testGetRequest() {
    let app_variable = set_up();
    let request = request(PhpArray::new());
    set_request_stack(&app_variable, Some(request.clone()));
    assert!(
        app_variable
            .get_request()
            .unwrap()
            .expect("a request")
            .same(&request)
    );
}

/// Not upstream's: `app.request` in a template calls `getRequest()` on the
/// PHP object, which gives the request as a PHP object.
#[test]
fn get_request_as_php_object() {
    let app_variable = set_up();
    let request = request(PhpArray::new());
    set_request_stack(&app_variable, Some(request.clone()));
    let value = app_variable
        .call_method("getRequest", &[])
        .expect("a method")
        .unwrap();
    assert!(
        RequestObject::handle(&value)
            .expect("a request object")
            .same(&request)
    );

    set_request_stack(&app_variable, None);
    assert_eq!(
        app_variable
            .call_method("getRequest", &[])
            .expect("a method")
            .unwrap(),
        Value::Null
    );
}

#[test]
fn testGetLocale() {
    let app_variable = set_up();
    app_variable.set_locale_switcher(Arc::new(LocaleSwitcher::new("fr", Vec::new(), None)));

    assert_eq!(app_variable.get_locale().unwrap(), "fr");
}

#[test]
fn testGetEnabledLocales() {
    let app_variable = set_up();
    app_variable.set_enabled_locales(&locales(&["en".into(), "fr".into()]));
    assert_eq!(
        app_variable.get_enabled_locales().unwrap(),
        locales(&["en".into(), "fr".into()])
    );
}

#[test]
fn testEnvironmentNotSet() {
    assert_runtime(set_up().get_environment(), None);
}

#[test]
fn testDebugNotSet() {
    assert_runtime(set_up().get_debug(), None);
}

#[test]
fn testGetRequestWithRequestStackNotSet() {
    assert_runtime(set_up().get_request(), None);
}

#[test]
fn testGetSessionWithRequestStackNotSet() {
    assert_runtime(set_up().get_session().map(|s| s.is_some()), None);
}

#[test]
fn testGetLocaleWithLocaleSwitcherNotSet() {
    assert_runtime(
        set_up().get_locale(),
        Some("The \"app.locale\" variable is not available."),
    );
}

#[test]
fn testGetEnabledLocalesWithEnabledLocalesNotSet() {
    assert_runtime(
        set_up().get_enabled_locales(),
        Some("The \"app.enabled_locales\" variable is not available."),
    );
}

#[test]
fn testGetFlashesWithNoRequest() {
    let app_variable = set_up();
    set_request_stack(&app_variable, None);
    assert_eq!(
        app_variable.get_flashes(&Value::Null).unwrap(),
        PhpArray::new()
    );
}

/// `new Request()` with this session factory.
fn request_with_session(request: Request, storage: MockArraySessionStorage) -> RequestHandle {
    let session: Arc<dyn SessionInterface> =
        Arc::new(Session::new(Arc::new(storage), None, None, None).unwrap());
    let request = Handle::new(request);
    request.with_mut(|r| {
        r.set_session_factory(Arc::new(move |_| Ok(Some(Arc::clone(&session)))));
    });
    request
}

fn notice() -> PhpArray {
    php_array! { "notice" => php_array!["Notice #1 message"] }
}

fn add_notice(session: &dyn SessionInterface) {
    session
        .as_flash_bag_aware()
        .unwrap()
        .get_flash_bag()
        .unwrap()
        .add("notice", Value::from("Notice #1 message"))
        .unwrap();
}

#[test]
fn testGetFlashesDoesNotStartANewSession() {
    let app_variable = set_up();
    let session = Arc::new(
        Session::new(
            Arc::new(MockArraySessionStorage::new("MOCKSESSID", None)),
            None,
            None,
            None,
        )
        .unwrap(),
    );
    let request = request(PhpArray::new());
    request.with_mut(|r| r.set_session(session.clone()));
    set_request_stack(&app_variable, Some(request));

    assert_eq!(
        PhpArray::new(),
        app_variable.get_flashes(&Value::Null).unwrap()
    );
    assert!(!session.is_started());
}

#[test]
fn testGetFlashesOfAPreviousSessionNotCreatedYet() {
    let app_variable = set_up();
    let storage = MockArraySessionStorage::new("MOCKSESSID", None);
    storage.set_session_data(&php_array! { "_symfony_flashes" => notice() });
    let request = Request::new(Parameters {
        cookies: php_array! { "MOCKSESSID" => "session-id" },
        ..Parameters::default()
    })
    .unwrap();
    set_request_stack(&app_variable, Some(request_with_session(request, storage)));

    assert_eq!(notice(), app_variable.get_flashes(&Value::Null).unwrap());
}

#[test]
fn testGetFlashesAddedToANewSession() {
    let app_variable = set_up();
    let request = request_with_session(
        Request::new(Parameters::default()).unwrap(),
        MockArraySessionStorage::new("MOCKSESSID", None),
    );
    set_request_stack(&app_variable, Some(request.clone()));

    let session = request.with_mut(Request::get_session).unwrap();
    add_notice(&*session);

    assert_eq!(notice(), app_variable.get_flashes(&Value::Null).unwrap());
}

#[test]
fn testGetFlashesAddedToANewSessionThatWasSaved() {
    let app_variable = set_up();
    let session: Arc<dyn SessionInterface> = Arc::new(
        Session::new(
            Arc::new(MockArraySessionStorage::new("MOCKSESSID", None)),
            None,
            None,
            None,
        )
        .unwrap(),
    );
    let request = request(PhpArray::new());
    request.with_mut(|r| r.set_session(Arc::clone(&session)));
    set_request_stack(&app_variable, Some(request));

    add_notice(&*session);
    session.save().unwrap();

    assert_eq!(notice(), app_variable.get_flashes(&Value::Null).unwrap());
}

/// The flash messages `setFlashMessages()` stores.
fn flash_messages() -> PhpArray {
    php_array! {
        "notice" => Value::Array(locales(&["Notice #1 message".into()])),
        "warning" => Value::Array(locales(&["Warning #1 message".into()])),
        "error" => Value::Array(locales(&["Error #1 message".into(), "Error #2 message".into()])),
    }
}

/// `setFlashMessages($sessionHasStarted)`.
fn set_flash_messages(app_variable: &AppVariable, session_has_started: bool) -> PhpArray {
    let flash_messages = flash_messages();
    let storage = MockArraySessionStorage::new("MOCKSESSID", None);
    storage.set_session_data(
        &php_array! { "_symfony_flashes" => Value::Array(flash_messages.clone()) },
    );
    let session = Session::new(Arc::new(storage), None, None, None).unwrap();
    if session_has_started {
        session.start().unwrap();
    }

    let request = Handle::new(
        Request::new(Parameters {
            cookies: php_array! { session.get_name() => "session-id" },
            ..Parameters::default()
        })
        .unwrap(),
    );
    request.with_mut(|r| r.set_session(Arc::new(session)));
    set_request_stack(app_variable, Some(request));

    flash_messages
}

fn of(messages: &PhpArray, kind: &str) -> Value {
    messages
        .get(&Key::from(kind))
        .cloned()
        .unwrap_or(Value::Null)
}

fn types(names: &[&str]) -> Value {
    Value::Array(locales(
        &names.iter().map(|&n| Value::from(n)).collect::<Vec<_>>(),
    ))
}

#[test]
fn testGetFlashesWithNoSessionStarted() {
    let app_variable = set_up();
    let flash_messages = set_flash_messages(&app_variable, false);
    assert_eq!(
        app_variable.get_flashes(&Value::Null).unwrap(),
        flash_messages
    );
}

#[test]
fn testGetFlashes() {
    let app_variable = set_up();
    let flashes = |types: &Value| Value::Array(app_variable.get_flashes(types).unwrap());

    let flash_messages = set_flash_messages(&app_variable, true);
    assert_eq!(flashes(&Value::Null), Value::Array(flash_messages));

    let flash_messages = set_flash_messages(&app_variable, true);
    assert_eq!(flashes(&Value::from("")), Value::Array(flash_messages));

    let flash_messages = set_flash_messages(&app_variable, true);
    assert_eq!(flashes(&types(&[])), Value::Array(flash_messages));

    set_flash_messages(&app_variable, true);
    assert_eq!(
        flashes(&Value::from("this-does-not-exist")),
        Value::Array(PhpArray::new())
    );

    set_flash_messages(&app_variable, true);
    assert_eq!(
        flashes(&types(&["this-does-not-exist"])),
        Value::Array(php_array! { "this-does-not-exist" => Value::Array(PhpArray::new()) })
    );

    let flash_messages = set_flash_messages(&app_variable, true);
    assert_eq!(
        flashes(&Value::from("notice")),
        of(&flash_messages, "notice")
    );

    let flash_messages = set_flash_messages(&app_variable, true);
    assert_eq!(
        flashes(&types(&["notice"])),
        Value::Array(php_array! { "notice" => of(&flash_messages, "notice") })
    );

    let flash_messages = set_flash_messages(&app_variable, true);
    assert_eq!(
        flashes(&types(&["notice", "this-does-not-exist"])),
        Value::Array(php_array! {
            "notice" => of(&flash_messages, "notice"),
            "this-does-not-exist" => Value::Array(PhpArray::new()),
        })
    );

    let flash_messages = set_flash_messages(&app_variable, true);
    assert_eq!(
        flashes(&types(&["notice", "error"])),
        Value::Array(php_array! {
            "notice" => of(&flash_messages, "notice"),
            "error" => of(&flash_messages, "error"),
        })
    );

    assert_eq!(
        flashes(&types(&["warning"])),
        Value::Array(php_array! { "warning" => of(&flash_messages, "warning") }),
        "After getting some flash types (e.g. \"notice\" and \"error\"), the rest of flash messages must remain (e.g. \"warning\")."
    );

    assert_eq!(
        flashes(&types(&["this-does-not-exist"])),
        Value::Array(php_array! { "this-does-not-exist" => Value::Array(PhpArray::new()) })
    );
}

#[test]
fn testGetCurrentRoute() {
    let app_variable = set_up();
    set_request_stack(
        &app_variable,
        Some(request(php_array! { "_route" => "some_route" })),
    );
    assert_eq!(
        app_variable.get_current_route().unwrap(),
        Value::from("some_route")
    );
}

#[test]
fn testGetCurrentRouteWithRequestStackNotSet() {
    assert_runtime(set_up().get_current_route(), None);
}

#[test]
fn testGetCurrentRouteParameters() {
    let app_variable = set_up();
    let route_params = php_array! { "some_param" => true };
    set_request_stack(
        &app_variable,
        Some(request(
            php_array! { "_route_params" => Value::Array(route_params.clone()) },
        )),
    );
    assert_eq!(
        app_variable.get_current_route_parameters().unwrap(),
        Value::Array(route_params)
    );
}

#[test]
fn testGetCurrentRouteParametersWithoutAttribute() {
    let app_variable = set_up();
    set_request_stack(&app_variable, Some(request(PhpArray::new())));
    assert_eq!(
        app_variable.get_current_route_parameters().unwrap(),
        Value::Array(PhpArray::new())
    );
}

#[test]
fn testGetCurrentRouteParametersWithRequestStackNotSet() {
    assert_runtime(set_up().get_current_route_parameters(), None);
}

#[test]
fn testSetEnabledLocalesFiltersEmptyValues() {
    let app_variable = set_up();
    app_variable.set_enabled_locales(&locales(&[
        "en".into(),
        "".into(),
        "fr".into(),
        Value::Null,
        "de".into(),
    ]));
    assert_eq!(
        app_variable.get_enabled_locales().unwrap(),
        locales(&["en".into(), "fr".into(), "de".into()])
    );
}

#[test]
fn testSetEnabledLocalesPreservesNonEmptyStringValues() {
    let app_variable = set_up();
    app_variable.set_enabled_locales(&locales(&["en".into(), "0".into(), "fr".into()]));
    assert_eq!(
        app_variable.get_enabled_locales().unwrap(),
        locales(&["en".into(), "0".into(), "fr".into()])
    );
}

/// The getters a template reads through `app`, as a PHP object.
#[test]
fn template_getters() {
    let app_variable = set_up();
    assert!(
        app_variable
            .call_method("getEnvironment", &[])
            .unwrap()
            .is_err_and(|e| e.class == "RuntimeException")
    );
    app_variable
        .call_method("setEnvironment", &["test".into()])
        .unwrap()
        .unwrap();
    app_variable
        .call_method("setDebug", &[true.into()])
        .unwrap()
        .unwrap();
    assert_eq!(
        app_variable
            .call_method("getEnvironment", &[])
            .unwrap()
            .unwrap(),
        Value::from("test")
    );
    assert_eq!(
        app_variable.call_method("getdebug", &[]).unwrap().unwrap(),
        Value::Bool(true)
    );
    assert!(
        app_variable
            .call_method("getRequest", &[])
            .unwrap()
            .is_err_and(|e| e.class == "RuntimeException")
    );
    assert!(
        app_variable
            .call_method("getSession", &[])
            .unwrap()
            .is_err_and(|e| e.class == "RuntimeException")
    );
}

/// `app.session` in a template: `app.session.set()`, `app.session.get()`
/// and `app.session.flashBag.get()`.
#[test]
fn the_session_has_its_methods_in_templates() {
    let app_variable = set_up();
    let session = Session::new(
        Arc::new(MockArraySessionStorage::new("MOCKSESSID", None)),
        None,
        None,
        None,
    )
    .unwrap();
    let request = request(PhpArray::new());
    request.with_mut(|r| r.set_session(Arc::new(session) as Arc<dyn SessionInterface>));
    set_request_stack(&app_variable, Some(request));

    let call = |object: &Value, name: &str, arguments: &[Value]| {
        object
            .as_object()
            .unwrap()
            .call_method(name, arguments)
            .unwrap()
            .unwrap()
    };
    let session = app_variable
        .call_method("getSession", &[])
        .unwrap()
        .unwrap();
    call(&session, "set", &["theme".into(), "dark".into()]);
    assert_eq!(
        Value::from("dark"),
        call(&session, "get", &["theme".into()])
    );
    assert_eq!(
        Value::from("large"),
        call(&session, "get", &["size".into(), "large".into()])
    );
    let flash_bag = call(&session, "getFlashBag", &[]);
    call(&flash_bag, "add", &["notice".into(), "Saved".into()]);
    let notices = Value::Array(PhpArray::list([Value::from("Saved")]));
    assert_eq!(notices, call(&flash_bag, "get", &["notice".into()]));
    assert_eq!(
        Value::Bool(false),
        call(&flash_bag, "has", &["notice".into()])
    );
}

/// `setTokenStorage($user)`: a token storage that holds a
/// `UsernamePasswordToken` of `user` on the firewall `main`.
fn set_token_storage(app_variable: &AppVariable, user: UserRef) {
    let token_storage = Arc::new(TokenStorage::new());
    app_variable.set_token_storage(token_storage.clone());

    let token = UsernamePasswordToken::new(user, "main", Vec::new()).unwrap();
    token_storage.set_token(Some(Arc::new(token))).unwrap();
}

#[test]
fn testGetToken() {
    let app_variable = set_up();
    let token_storage = Arc::new(TokenStorage::new());
    app_variable.set_token_storage(token_storage.clone());

    let token = NullToken::new_ref();
    token_storage.set_token(Some(token.clone())).unwrap();

    assert!(Arc::ptr_eq(
        &app_variable.get_token().unwrap().unwrap(),
        &token
    ));
}

#[test]
fn testGetUser() {
    let app_variable = set_up();
    let user: UserRef =
        Arc::new(InMemoryUser::new(Some("john"), Some("password"), Vec::new(), true).unwrap());
    set_token_storage(&app_variable, user.clone());

    assert!(Arc::ptr_eq(
        &app_variable.get_user().unwrap().unwrap(),
        &user
    ));
}

#[test]
fn testGetTokenWithNoToken() {
    let app_variable = set_up();
    app_variable.set_token_storage(Arc::new(TokenStorage::new()));

    assert!(app_variable.get_token().unwrap().is_none());
}

#[test]
fn testGetUserWithNoToken() {
    let app_variable = set_up();
    app_variable.set_token_storage(Arc::new(TokenStorage::new()));

    assert!(app_variable.get_user().unwrap().is_none());
}

#[test]
fn testGetTokenWithTokenStorageNotSet() {
    let app_variable = set_up();
    assert_runtime(app_variable.get_token(), None);
}

#[test]
fn testGetUserWithTokenStorageNotSet() {
    let app_variable = set_up();
    assert_runtime(app_variable.get_user(), None);
}
