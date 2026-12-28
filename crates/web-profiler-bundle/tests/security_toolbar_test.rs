//! Port of security-bundle's `Tests/Resources/SecurityToolbarTest.php`,
//! which needs this bundle's Twig extensions and templates.
//!
//! Upstream: symfony/security-bundle Tests/Resources/SecurityToolbarTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, php_array};
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{
    DataCollectorInterface as _, LateDataCollectorInterface,
};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::collector::{
    ProfiledCollector as _, collector as shared_collector,
};
use symfony_routing::request_context::RequestContext;
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;
use symfony_security_bundle::data_collector::SecurityDataCollector;
use symfony_security_bundle::event_listener::firewall_listener::Map;
use symfony_security_bundle::security::{
    FirewallConfig, FirewallConfigOptions, FirewallContext, FirewallContextInterface,
    FirewallContextLocator, FirewallMap,
};
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authentication::token::{SwitchUserToken, UsernamePasswordToken};
use symfony_security_core::user::{InMemoryUser, UserRef};
use symfony_security_http::impersonate::{ImpersonateUrlGenerator, SwitchUserConfigs};
use symfony_security_http::logout::LogoutUrlGenerator;
use symfony_web_profiler_bundle::controller::profiler_controller::collector_value;

use crate::collector_panels_test::environment;
use crate::security_routes::{self, Matcher, TokenManager};

/// The context of every request.
struct Contexts(Arc<dyn FirewallContextInterface>);

impl FirewallContextLocator for Contexts {
    fn get(&self, _: &str) -> Result<Arc<dyn FirewallContextInterface>, Throwable> {
        Ok(Arc::clone(&self.0))
    }
}

fn user(name: &str, role: &str) -> UserRef {
    Arc::new(InMemoryUser::new(Some(name), Some("P4$$w0rD"), vec![role.to_owned()], true).unwrap())
}

/// The storage with the token of the impersonated user.
fn token_storage() -> Arc<dyn TokenStorageInterface> {
    let admin_token = UsernamePasswordToken::new(
        user("yceruto", "ROLE_ADMIN"),
        "main",
        vec!["ROLE_ADMIN".to_owned()],
    )
    .unwrap()
    .into_ref();
    let token = SwitchUserToken::new(
        user("hhamon", "ROLE_USER"),
        "main",
        vec!["ROLE_USER".to_owned()],
        admin_token,
        None,
    )
    .unwrap()
    .into_ref();
    let token_storage = TokenStorage::new();
    token_storage.set_token(Some(token)).unwrap();
    Arc::new(token_storage)
}

/// The firewall map that gives one config for each request.
fn firewall_map() -> Arc<FirewallMap> {
    let config = FirewallConfig::new(
        "main",
        "security.user_checker.main",
        FirewallConfigOptions {
            switch_user: Some(php_array![
                "parameter" => "_switch_user",
                "path" => "app_switch_user",
                "enable_csrf" => true,
                "csrf_parameter" => "_csrf_token",
                "csrf_token_id" => "switch_user",
            ]),
            ..FirewallConfigOptions::default()
        },
    );
    let context = FirewallContext::new(Vec::new(), None, None, Some(Arc::new(config)));
    Arc::new(FirewallMap::new(
        Arc::new(Contexts(Arc::new(context))),
        vec![("security.firewall.map.context.main".to_owned(), None)],
    ))
}

/// `renderToolbar($methods, $csrfFieldAttr)`.
fn render_toolbar(methods: &[&str], csrf_field_attr: PhpArray) -> String {
    let mut routes = RouteCollection::default();
    for (name, path) in [
        ("app_logout", "/logout"),
        ("app_switch_user", "/switch-user"),
    ] {
        let mut route = Route::new(path).unwrap();
        route.set_methods(methods.iter().copied());
        routes.add(name, route, 0);
    }
    let context = RequestContext::default();

    let token_storage = token_storage();
    let request = Handle::new(Request::create("/profile").unwrap());
    let request_stack = RequestStack::default();
    request_stack.push(request.clone());

    let url_generator = security_routes::generator(&routes, &context);
    let logout_url_generator = LogoutUrlGenerator::new(
        Some(request_stack.clone()),
        Some(Arc::clone(&url_generator)),
        Some(Arc::clone(&token_storage)),
    );
    logout_url_generator.register_listener(
        "main",
        "app_logout",
        Some("logout"),
        Some("_csrf_token"),
        Some(Arc::new(TokenManager::default())),
        None,
    );
    let firewall_map = firewall_map();
    let impersonate_url_generator = ImpersonateUrlGenerator::new(
        request_stack,
        Arc::clone(&firewall_map) as Arc<dyn SwitchUserConfigs>,
        Arc::clone(&token_storage),
    )
    .with_url_generator(Some(url_generator))
    .with_csrf_token_manager(Some(Arc::new(TokenManager::default())));

    let mut collector = SecurityDataCollector::new(
        Some(token_storage),
        None,
        Some(Arc::new(logout_url_generator)),
        None,
        Some(Map::Bundle(firewall_map)),
        None,
    )
    .with_impersonate_url_generator(Some(Arc::new(impersonate_url_generator)))
    .with_url_matcher(Some(Matcher::new(&routes, &context)), csrf_field_attr);
    collector.collect_handle(&request, &mut Response::default(), None);
    LateDataCollectorInterface::late_collect(&mut collector);
    let collector = SecurityDataCollector::unserialized(&collector.serialize());

    let twig = environment();
    let toolbar = twig
        .load(b"@Security/Collector/security.html.twig")
        .unwrap()
        .render_block(
            &twig,
            b"toolbar",
            php_array![
                "collector" => collector_value(shared_collector(Box::new(collector))),
                "profiler_url" => "/_profiler/abc",
                "token" => "abc",
                "name" => "security",
                "profile_type" => "request",
            ],
        )
        .unwrap();
    let toolbar = String::from_utf8(toolbar).unwrap();
    // `preg_replace('/>\s+</', '><', $toolbar)`
    let mut parts = toolbar.split('>');
    let mut result = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        result.push('>');
        let trimmed = part.trim_start();
        result.push_str(if trimmed.starts_with('<') {
            trimmed
        } else {
            part
        });
    }
    result
}

fn default_attributes() -> PhpArray {
    php_array!["data-controller" => "csrf-protection"]
}

#[test]
fn testToolbarRendersFormsWhenTheRoutesOnlyAcceptPost() {
    let toolbar = render_toolbar(&["POST"], default_attributes());

    for form in [
        r#"<form class="sf-toolbar-action-form" method="post" action="/logout"><input type="hidden" name="_csrf_token" value="T0K3N" data-controller="csrf-protection"><button type="submit">Logout</button></form>"#,
        r#"<form class="sf-toolbar-action-form" method="post" action="/switch-user"><input type="hidden" name="_switch_user" value="_exit"><input type="hidden" name="_csrf_token" value="T0K3N" data-controller="csrf-protection"><input type="hidden" name="_target_path" value="/profile"><button type="submit">Exit impersonation</button></form>"#,
    ] {
        assert!(toolbar.contains(form), "{toolbar}");
    }
    assert!(!toolbar.contains("<a href=\"/logout"), "{toolbar}");
    assert!(!toolbar.contains("<a href=\"/switch-user"), "{toolbar}");
}

#[rstest]
#[case::get_only(&["GET"])]
#[case::get_and_post(&["GET", "POST"])]
#[case::any_method(&[])]
fn testToolbarKeepsLinksWhenTheRoutesAcceptGet(#[case] methods: &[&str]) {
    let toolbar = render_toolbar(methods, default_attributes());

    for link in [
        r#"<a href="/logout?_csrf_token=T0K3N">Logout</a>"#,
        r#"<a href="/switch-user?_switch_user=_exit&amp;_csrf_token=T0K3N&amp;_target_path=%2Fprofile">Exit impersonation</a>"#,
    ] {
        assert!(toolbar.contains(link), "{toolbar}");
    }
    assert!(!toolbar.contains("<form"), "{toolbar}");
}

#[test]
fn testToolbarRendersTheCsrfFieldAttributesLikeTheButtonHelpers() {
    let toolbar = render_toolbar(
        &["POST"],
        php_array![
            "data-x" => "\"><b>",
            "type" => "text",
            "name" => "other",
            "value" => "other",
            "disabled" => true,
            "hidden" => false,
        ],
    );

    let input = r#"<input type="hidden" name="_csrf_token" value="T0K3N" data-x="&quot;&gt;&lt;b&gt;" disabled="disabled">"#;
    assert!(toolbar.contains(input), "{toolbar}");
}
