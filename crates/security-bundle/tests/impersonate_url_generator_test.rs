//! Port of `Tests/Impersonate/ImpersonateUrlGeneratorTest.php`.
//!
//! The stubbed `FirewallMap` is a real one whose only context matches
//! every request.
//!
//! Upstream: symfony/security-bundle Tests/Impersonate/ImpersonateUrlGeneratorTest.php

use std::sync::Arc;

use php_value::{Handle, PhpString, php_array};
use rstest::rstest;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_kernel::exception::Throwable;
use symfony_security_bundle::security::{
    FirewallConfig, FirewallConfigOptions, FirewallContext, FirewallContextInterface,
    FirewallContextLocator, FirewallMap,
};
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authentication::token::{SwitchUserToken, UsernamePasswordToken};
use symfony_security_core::user::{InMemoryUser, UserRef};
use symfony_security_http::impersonate::ImpersonateUrlGenerator;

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

/// `createGenerator($requestUri)`.
fn create_generator(request_uri: &str) -> ImpersonateUrlGenerator {
    let request_stack = RequestStack::default();
    let request = Request::new(Parameters {
        server: php_array!["HTTP_HOST" => "localhost", "REQUEST_URI" => request_uri],
        ..Parameters::default()
    });
    request_stack.push(Handle::new(request.unwrap()));

    let config = FirewallConfig::new(
        "main",
        "security.user_checker",
        FirewallConfigOptions {
            switch_user: Some(php_array!["parameter" => "_switch_user"]),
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
    let token = SwitchUserToken::new(user("kuba"), "main", Vec::new(), original_token, None);
    let token_storage = TokenStorage::new();
    token_storage
        .set_token(Some(token.unwrap().into_ref()))
        .unwrap();

    ImpersonateUrlGenerator::new(request_stack, firewall_map, Arc::new(token_storage))
}

#[test]
fn testExitUrlsAreBuiltFromTheCurrentUri() {
    let generator = create_generator("/profile?page=2");

    assert_eq!(
        PhpString::from("/profile?page=2&_switch_user=_exit"),
        generator.generate_exit_path(None).unwrap()
    );
    assert_eq!(
        PhpString::from("http://localhost/profile?page=2&_switch_user=_exit"),
        generator.generate_exit_url(None).unwrap()
    );
    assert_eq!(
        PhpString::from("/dashboard?_switch_user=_exit"),
        generator.generate_exit_path(Some(b"/dashboard")).unwrap()
    );
}

#[test]
fn testExitUrlsEncodeTheLeadingDoubleSlashOfTheCurrentUri() {
    let generator = create_generator("//example.com/profile");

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
        create_generator(request_uri)
            .generate_exit_path(None)
            .unwrap()
    );
}
