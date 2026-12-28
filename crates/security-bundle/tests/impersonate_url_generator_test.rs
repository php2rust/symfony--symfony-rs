//! Port of `Tests/Impersonate/ImpersonateUrlGeneratorTest.php`.
//!
//! The stubbed `FirewallMap` is a real one whose only context matches
//! every request.
//!
//! Upstream: symfony/security-bundle Tests/Impersonate/ImpersonateUrlGeneratorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_security_bundle::security::{
    FirewallConfig, FirewallConfigOptions, FirewallContext, FirewallContextInterface,
    FirewallContextLocator, FirewallMap,
};
use rstest::rstest;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_kernel::exception::{Throwable, to_thrown};
use symfony_routing::request_context::RequestContext;
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authentication::token::{SwitchUserToken, UsernamePasswordToken};
use symfony_security_core::user::{InMemoryUser, UserRef};
use symfony_security_http::impersonate::ImpersonateUrlGenerator;
use symfony_security_http::util::UrlForm;

use crate::routes::{self, TokenManager};

/// The context of every request.
struct Contexts(Arc<dyn FirewallContextInterface>);

impl FirewallContextLocator for Contexts {
    fn get(&self, _: &str) -> Result<Arc<dyn FirewallContextInterface>, Throwable> {
        Ok(Arc::clone(&self.0))
    }
}

/// `new InMemoryUser($name, '')`.
fn user(name: &str) -> UserRef {
    Arc::new(InMemoryUser::new(Some(name), Some(""), Vec::new(), true).unwrap())
}

/// `self::CSRF_CONFIG`.
fn csrf_config() -> PhpArray {
    php_array![
        "parameter" => "_switch_user",
        "enable_csrf" => true,
        "csrf_parameter" => "_token",
        "csrf_token_id" => "impersonate",
    ]
}

/// `self::CSRF_CONFIG + ['path' => $path]`.
fn csrf_config_with_path(path: &str) -> PhpArray {
    let mut config = csrf_config();
    config.insert("path", Value::from(path));
    config
}

/// `['parameter' => '_switch_user']`.
fn without_path() -> PhpArray {
    php_array!["parameter" => "_switch_user"]
}

/// `['parameter' => '_switch_user', 'path' => $path]`.
fn with_path(path: &str) -> PhpArray {
    php_array!["parameter" => "_switch_user", "path" => path]
}

/// Who the token storage of a generator holds.
#[derive(Clone, Copy, PartialEq)]
enum User {
    /// The administrator.
    Admin,
    /// The administrator, who impersonates a user.
    Impersonating,
}

/// `createGenerator($switchUser, $impersonating, $csrfTokenManager)`.
fn create_generator(
    switch_user: PhpArray,
    user: User,
    csrf_token_manager: Option<Arc<TokenManager>>,
) -> ImpersonateUrlGenerator {
    let request = Request::create("/profile?page=2").unwrap();
    create_generator_for(request, switch_user, user, csrf_token_manager)
}

/// `createGenerator($switchUser, true, requestUri: $requestUri)`.
fn create_exit_generator(switch_user: PhpArray, request_uri: &str) -> ImpersonateUrlGenerator {
    let request = Request::new(Parameters {
        server: php_array!["HTTP_HOST" => "localhost", "REQUEST_URI" => request_uri],
        ..Parameters::default()
    });
    create_generator_for(request.unwrap(), switch_user, User::Impersonating, None)
}

fn create_generator_for(
    request: Request,
    switch_user: PhpArray,
    who: User,
    csrf_token_manager: Option<Arc<TokenManager>>,
) -> ImpersonateUrlGenerator {
    let request_stack = RequestStack::default();
    request_stack.push(Handle::new(request));

    let config = FirewallConfig::new(
        "main",
        "security.user_checker",
        FirewallConfigOptions {
            switch_user: Some(switch_user),
            ..FirewallConfigOptions::default()
        },
    );
    let context = FirewallContext::new(Vec::new(), None, None, Some(Arc::new(config)));
    let firewall_map = Arc::new(FirewallMap::new(
        Arc::new(Contexts(Arc::new(context))),
        vec![("security.firewall.map.context.main".to_owned(), None)],
    ));

    let original_token = UsernamePasswordToken::new(user("admin"), "main", Vec::new())
        .unwrap()
        .into_ref();
    let token = if who == User::Impersonating {
        SwitchUserToken::new(user("kuba"), "main", Vec::new(), original_token, None)
            .unwrap()
            .into_ref()
    } else {
        original_token
    };
    let token_storage = TokenStorage::new();
    token_storage.set_token(Some(token)).unwrap();

    let mut routes = RouteCollection::default();
    for (name, path) in [
        ("app_switch_user", "/switch-user"),
        ("app_switch_user_restful", "/switch-user/{_switch_user}"),
        ("app_switch_user_token", "/switch-user/{_token}"),
    ] {
        routes.add(name, Route::new(path).unwrap(), 0);
    }

    ImpersonateUrlGenerator::new(request_stack, firewall_map, Arc::new(token_storage))
        .with_url_generator(Some(routes::generator(&routes, &RequestContext::default())))
        .with_csrf_token_manager(csrf_token_manager.map(|manager| manager as _))
}

/// `['action' => $action, 'fields' => $fields, 'csrf_field' => $csrfField]`.
fn form(action: &str, fields: PhpArray, csrf_field: Option<&str>) -> UrlForm {
    UrlForm {
        action: PhpString::from(action),
        fields,
        csrf_field: csrf_field.map(PhpString::from),
    }
}

#[test]
fn testExitUrlsEncodeTheLeadingDoubleSlashOfTheCurrentUri() {
    let generator = create_exit_generator(without_path(), "//example.com/profile");

    assert_eq!(
        PhpString::from("/%2Fexample.com/profile?_switch_user=_exit"),
        generator.generate_exit_path(None).unwrap()
    );
    assert_eq!(
        PhpString::from("http://localhost/%2Fexample.com/profile?_switch_user=_exit"),
        generator.generate_exit_url(None).unwrap()
    );
    assert_eq!(
        PhpString::from("//example.com/profile?_switch_user=_exit"),
        generator
            .generate_exit_path(Some(b"//example.com/profile"))
            .unwrap()
    );

    let generator = create_exit_generator(with_path("/switch-user"), "//example.com/profile");

    assert_eq!(
        PhpString::from(
            "/switch-user?_switch_user=_exit&_target_path=%2F%252Fexample.com%2Fprofile"
        ),
        generator.generate_exit_path(None).unwrap()
    );
}

#[rstest]
#[case::backslash("/\\example.com/profile", "/%5Cexample.com/profile?_switch_user=_exit")]
#[case::tab(
    "/\t/example.com/profile",
    "/\t%2Fexample.com/profile?_switch_user=_exit"
)]
#[case::line_break(
    "/\r\n\\example.com/profile",
    "/\r\n%5Cexample.com/profile?_switch_user=_exit"
)]
fn testExitPathsEncodeTheHostThatBrowsersReadInTheCurrentUri(
    #[case] request_uri: &str,
    #[case] exit_path: &str,
) {
    assert_eq!(
        PhpString::from(exit_path),
        create_exit_generator(without_path(), request_uri)
            .generate_exit_path(None)
            .unwrap()
    );
}

#[test]
fn testUrlsAreBuiltFromTheCurrentUriWhenNoPathIsConfigured() {
    let generator = create_generator(without_path(), User::Admin, None);

    assert_eq!(
        PhpString::from("/profile?page=2&_switch_user=kuba"),
        generator.generate_impersonation_path("kuba", None).unwrap()
    );
    assert_eq!(
        PhpString::from("http://localhost/profile?page=2&_switch_user=kuba"),
        generator.generate_impersonation_url("kuba", None).unwrap()
    );
}

#[test]
fn testUrlsAreBuiltFromTheGivenTargetWhenNoPathIsConfigured() {
    let generator = create_generator(without_path(), User::Admin, None);

    assert_eq!(
        PhpString::from("/dashboard?_switch_user=kuba"),
        generator
            .generate_impersonation_path("kuba", Some(b"/dashboard"))
            .unwrap()
    );
    assert_eq!(
        PhpString::from("http://localhost/dashboard?_switch_user=kuba"),
        generator
            .generate_impersonation_url("kuba", Some(b"/dashboard"))
            .unwrap()
    );
}

#[test]
fn testExitUrlsAreBuiltFromTheGivenTargetWhenNoPathIsConfigured() {
    let generator = create_generator(without_path(), User::Impersonating, None);

    assert_eq!(
        PhpString::from("/dashboard?_switch_user=_exit"),
        generator.generate_exit_path(Some(b"/dashboard")).unwrap()
    );
    assert_eq!(
        PhpString::from("http://localhost/dashboard?_switch_user=_exit"),
        generator.generate_exit_url(Some(b"/dashboard")).unwrap()
    );
    assert_eq!(
        PhpString::from("/profile?page=2&_switch_user=_exit"),
        generator.generate_exit_path(None).unwrap()
    );
}

#[test]
fn testUrlsAreBuiltFromTheConfiguredPath() {
    let generator = create_generator(with_path("/switch-user"), User::Admin, None);

    assert_eq!(
        PhpString::from("/switch-user?_switch_user=kuba&_target_path=%2Fprofile%3Fpage%3D2"),
        generator.generate_impersonation_path("kuba", None).unwrap()
    );
    assert_eq!(
        PhpString::from(
            "http://localhost/switch-user?_switch_user=kuba&_target_path=%2Fprofile%3Fpage%3D2"
        ),
        generator.generate_impersonation_url("kuba", None).unwrap()
    );
}

#[test]
fn testUrlsAreBuiltFromTheGivenTargetWhenAPathIsConfigured() {
    let generator = create_generator(with_path("/switch-user"), User::Admin, None);

    assert_eq!(
        PhpString::from("/switch-user?_switch_user=kuba&_target_path=%2Fdashboard"),
        generator
            .generate_impersonation_path("kuba", Some(b"/dashboard"))
            .unwrap()
    );
    assert_eq!(
        PhpString::from("http://localhost/switch-user?_switch_user=kuba&_target_path=%2Fdashboard"),
        generator
            .generate_impersonation_url("kuba", Some(b"/dashboard"))
            .unwrap()
    );
}

#[test]
fn testUrlsAreBuiltFromTheConfiguredRoute() {
    let generator = create_generator(with_path("app_switch_user"), User::Admin, None);

    assert_eq!(
        PhpString::from("/switch-user?_switch_user=kuba&_target_path=%2Fprofile%3Fpage%3D2"),
        generator.generate_impersonation_path("kuba", None).unwrap()
    );
    assert_eq!(
        PhpString::from(
            "http://localhost/switch-user?_switch_user=kuba&_target_path=%2Fprofile%3Fpage%3D2"
        ),
        generator.generate_impersonation_url("kuba", None).unwrap()
    );
}

#[test]
fn testUrlsLeaveTheRedirectToTheTargetRouteWhenAPathIsConfigured() {
    let generator = create_generator(
        php_array!["parameter" => "_switch_user", "path" => "/switch-user", "target_route" => "app_dashboard"],
        User::Admin,
        None,
    );

    assert_eq!(
        PhpString::from("/switch-user?_switch_user=kuba"),
        generator.generate_impersonation_path("kuba", None).unwrap()
    );
    assert_eq!(
        PhpString::from("/switch-user?_switch_user=kuba&_target_path=%2Fprofile"),
        generator
            .generate_impersonation_path("kuba", Some(b"/profile"))
            .unwrap()
    );
    assert_eq!(
        form("/switch-user", php_array!["_switch_user" => "kuba"], None),
        generator.generate_impersonation_form("kuba", None).unwrap()
    );
}

#[test]
fn testExitUrlsIgnoreTheTargetRouteWhenAPathIsConfigured() {
    let generator = create_generator(
        php_array!["parameter" => "_switch_user", "path" => "/switch-user", "target_route" => "app_dashboard"],
        User::Impersonating,
        None,
    );

    assert_eq!(
        PhpString::from("/switch-user?_switch_user=_exit&_target_path=%2Fprofile%3Fpage%3D2"),
        generator.generate_exit_path(None).unwrap()
    );
}

#[test]
fn testExitUrlsAreBuiltFromTheConfiguredPath() {
    let generator = create_generator(with_path("/switch-user"), User::Impersonating, None);

    assert_eq!(
        PhpString::from("/switch-user?_switch_user=_exit&_target_path=%2Fprofile%3Fpage%3D2"),
        generator.generate_exit_path(None).unwrap()
    );
    assert_eq!(
        PhpString::from("/switch-user?_switch_user=_exit&_target_path=%2Fdashboard"),
        generator.generate_exit_path(Some(b"/dashboard")).unwrap()
    );
    assert_eq!(
        PhpString::from(
            "http://localhost/switch-user?_switch_user=_exit&_target_path=%2Fdashboard"
        ),
        generator.generate_exit_url(Some(b"/dashboard")).unwrap()
    );
}

#[test]
fn testCsrfTokenIsAppendedWhenTheFirewallEnablesIt() {
    let csrf_token_manager = Arc::new(TokenManager::default());
    let generator = create_generator(
        csrf_config(),
        User::Impersonating,
        Some(Arc::clone(&csrf_token_manager)),
    );

    assert_eq!(
        PhpString::from("/profile?page=2&_switch_user=kuba&_token=T0K3N"),
        generator.generate_impersonation_path("kuba", None).unwrap()
    );
    assert_eq!(
        PhpString::from("/profile?page=2&_switch_user=_exit&_token=T0K3N"),
        generator.generate_exit_path(None).unwrap()
    );
    let calls = csrf_token_manager.calls.lock().unwrap();
    assert!(!calls.is_empty() && calls.iter().all(|id| id == "impersonate"));
}

#[test]
fn testCsrfTokenIsNotAppendedWhenTheFirewallDoesNotEnableIt() {
    let csrf_token_manager = Arc::new(TokenManager::default());
    let generator = create_generator(
        without_path(),
        User::Admin,
        Some(Arc::clone(&csrf_token_manager)),
    );

    assert_eq!(
        PhpString::from("/profile?page=2&_switch_user=kuba"),
        generator.generate_impersonation_path("kuba", None).unwrap()
    );
    assert!(csrf_token_manager.calls.lock().unwrap().is_empty());
}

#[test]
fn testAnExceptionIsThrownWithoutACsrfTokenManager() {
    let generator = create_generator(csrf_config(), User::Admin, None);

    let error = generator
        .generate_impersonation_path("kuba", None)
        .unwrap_err();
    let thrown = to_thrown(&*error);
    assert_eq!("LogicException", thrown.class);
    assert_eq!(
        "Unable to generate the impersonate URLs without a CSRF token manager.",
        thrown.message.to_string_lossy()
    );
}

#[test]
fn testExitUrlsAreEmptyWhenNotImpersonating() {
    let generator = create_generator(with_path("/switch-user"), User::Admin, None);

    assert_eq!(
        PhpString::from(""),
        generator.generate_exit_path(None).unwrap()
    );
    assert_eq!(
        PhpString::from(""),
        generator.generate_exit_url(None).unwrap()
    );
}

#[test]
fn testFormPartsAreBuiltFromTheCurrentUriWhenNoPathIsConfigured() {
    let generator = create_generator(without_path(), User::Admin, None);

    assert_eq!(
        form(
            "/profile?page=2",
            php_array!["_switch_user" => "kuba"],
            None
        ),
        generator.generate_impersonation_form("kuba", None).unwrap()
    );
}

#[test]
fn testFormPartsAreBuiltFromTheConfiguredPath() {
    let generator = create_generator(with_path("/switch-user"), User::Admin, None);

    assert_eq!(
        form(
            "/switch-user",
            php_array!["_switch_user" => "kuba", "_target_path" => "/profile?page=2"],
            None
        ),
        generator.generate_impersonation_form("kuba", None).unwrap()
    );
}

#[test]
fn testFormPartsAreBuiltFromTheConfiguredRoute() {
    let generator = create_generator(with_path("app_switch_user"), User::Admin, None);

    assert_eq!(
        form(
            "/switch-user",
            php_array!["_switch_user" => "kuba", "_target_path" => "/profile?page=2"],
            None
        ),
        generator.generate_impersonation_form("kuba", None).unwrap()
    );
}

#[test]
fn testFormFieldsCarryATokenOfTheCsrfTokenManagerOfTheFirewall() {
    let csrf_token_manager = Arc::new(TokenManager::default());
    let generator = create_generator(
        csrf_config_with_path("/switch-user"),
        User::Admin,
        Some(Arc::clone(&csrf_token_manager)),
    );

    assert_eq!(
        form(
            "/switch-user",
            php_array!["_switch_user" => "kuba", "_token" => "T0K3N", "_target_path" => "/profile?page=2"],
            Some("_token")
        ),
        generator.generate_impersonation_form("kuba", None).unwrap()
    );
    assert_eq!(
        vec!["impersonate"],
        *csrf_token_manager.calls.lock().unwrap()
    );
}

#[test]
fn testFormPartsTargetTheGivenUri() {
    let generator = create_generator(with_path("/switch-user"), User::Admin, None);

    assert_eq!(
        form(
            "/switch-user",
            php_array!["_switch_user" => "kuba", "_target_path" => "/dashboard"],
            None
        ),
        generator
            .generate_impersonation_form("kuba", Some(b"/dashboard"))
            .unwrap()
    );
}

#[test]
fn testExitFormPartsTargetTheGivenUri() {
    let generator = create_generator(with_path("/switch-user"), User::Impersonating, None);

    assert_eq!(
        form(
            "/switch-user",
            php_array!["_switch_user" => "_exit", "_target_path" => "/dashboard"],
            None
        ),
        generator.generate_exit_form(Some(b"/dashboard")).unwrap()
    );
}

#[test]
fn testExitFormPartsAreEmptyWhenNotImpersonating() {
    let generator = create_generator(with_path("/switch-user"), User::Admin, None);

    assert_eq!(
        form("", PhpArray::new(), None),
        generator.generate_exit_form(None).unwrap()
    );
}

#[test]
fn testParametersTheRouteTakesAsPlaceholdersStayOutOfTheFormFields() {
    let generator = create_generator(with_path("app_switch_user_restful"), User::Admin, None);

    assert_eq!(
        form(
            "/switch-user/kuba",
            php_array!["_target_path" => "/profile?page=2"],
            None
        ),
        generator.generate_impersonation_form("kuba", None).unwrap()
    );
    assert_eq!(
        PhpString::from("/switch-user/kuba?_target_path=%2Fprofile%3Fpage%3D2"),
        generator.generate_impersonation_path("kuba", None).unwrap()
    );
}

#[test]
fn testFormNamesNoCsrfFieldWhenTheRouteTakesTheTokenAsAPlaceholder() {
    let csrf_token_manager = Arc::new(TokenManager::default());
    let generator = create_generator(
        csrf_config_with_path("app_switch_user_token"),
        User::Admin,
        Some(csrf_token_manager),
    );

    assert_eq!(
        form(
            "/switch-user/T0K3N",
            php_array!["_switch_user" => "kuba", "_target_path" => "/profile?page=2"],
            None
        ),
        generator.generate_impersonation_form("kuba", None).unwrap()
    );
}
