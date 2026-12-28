//! Port of Symfony\Bundle\SecurityBundle\Tests\DependencyInjection\Compiler\AddSessionDomainConstraintPassTest.php.
//!
//! `createContainer()` loads `ServicesBundle`'s, `FrameworkExtension`'s and
//! `SecurityExtension`'s services into a container builder whose class
//! registry, installed packages and PHP extensions are the ones PHP saw
//! (`scripts/record.sh security-bundle-session-domain` ->
//! `tests/data/session_domain.json`), with the run-time constructors of
//! `FrameworkBundle` and `SecurityBundle`, and gets `security.http_utils`
//! from it, as PHP does, without compiling it. Besides upstream's
//! assertions, `testRecordedRedirects` compares each redirect PHP
//! recorded.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Compiler/AddSessionDomainConstraintPassTest.php

use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::dependency_injection::SecurityExtension;
use php2rs_rustfony_security_bundle::dependency_injection::compiler::AddSessionDomainConstraintPass;
use php2rs_rustfony_security_bundle::services::object::ServiceObject;
use rstest::rstest;
use serde_json::Value as Json;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::kernel::bundle_interface::BundleInterface;
use symfony_dependency_injection::kernel::services_bundle::ServicesBundle;
use symfony_dependency_injection::{
    Alias, ContainerBuilder, Definition, InvalidBehavior, recorded_classes,
};
use symfony_framework_bundle::dependency_injection::{FrameworkExtension, Platform};
use symfony_http_foundation::request::Request;
use symfony_routing::bundle::RouterBundle;
use symfony_security_http::http_utils::HttpUtils;

use crate::functional::app::vendor_root;

const HTTP_UTILS: &str = "Symfony\\Component\\Security\\Http\\HttpUtils";

static DATA: LazyLock<Json> = LazyLock::new(|| {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/session_domain.json"
    ))
    .expect("tests/data/session_domain.json");
    serde_json::from_str(&text).expect("JSON")
});

/// The classes PHP declared (their files under the functional tests'
/// `ROOT/vendor`, which holds the package files `FrameworkExtension`
/// reads), with the run-time constructors of `FrameworkBundle` and
/// `SecurityBundle`; `None` when `upstream/` is not fetched.
static CLASSES: LazyLock<Option<Arc<ClassRegistry>>> = LazyLock::new(|| {
    let root = vendor_root(&DATA)?;
    let mut classes = recorded_classes::registry(&DATA["classes"], root);
    classes.adopt_implementations(&symfony_framework_bundle::run_time_classes());
    classes.adopt_implementations(&php2rs_rustfony_security_bundle::run_time_classes());
    Some(Arc::new(classes))
});

/// The recorded PHP's loaded extensions.
fn platform() -> Platform {
    Platform {
        extensions: DATA["extensions"]
            .as_array()
            .expect("extensions")
            .iter()
            .filter_map(|e| e.as_str().map(str::to_owned))
            .collect(),
    }
}

/// `createContainer($sessionStorageOptions)`; `None` (the test skips)
/// when `upstream/` is not fetched.
fn create_container(session_storage_options: Option<PhpArray>) -> Option<Shared> {
    let classes = CLASSES.as_ref()?;
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    symfony_config::composer::set_installed_versions(
        versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())),
    );
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::clone(classes));

    let dir = "/work/upstream/symfony/security-bundle/Tests/DependencyInjection/Compiler";
    container
        .set_parameter("kernel.bundles_metadata", PhpArray::new())
        .unwrap();
    container.set_parameter("kernel.cache_dir", dir).unwrap();
    container.set_parameter("kernel.build_dir", dir).unwrap();
    container.set_parameter("kernel.charset", "UTF-8").unwrap();
    container
        .set_parameter("kernel.container_class", "cc")
        .unwrap();
    container.set_parameter("kernel.debug", true).unwrap();
    container.set_parameter("kernel.project_dir", dir).unwrap();
    container.set_parameter("kernel.secret", dir).unwrap();
    if let Some(options) = session_storage_options {
        container
            .set_parameter("session.storage.options", options)
            .unwrap();
    }
    container
        .set_parameter("request_listener.http_port", 80)
        .unwrap();
    container
        .set_parameter("request_listener.https_port", 443)
        .unwrap();

    ServicesBundle::bundle()
        .get_container_extension()
        .unwrap()
        .unwrap()
        .load(&[], &mut container)
        .unwrap();

    // The router lives in its own bundle since 8.2, and loading
    // FrameworkExtension by hand does not forward to it.
    RouterBundle::bundle()
        .get_container_extension()
        .unwrap()
        .unwrap()
        .load(&[php_array!["resource" => "dummy"].into()], &mut container)
        .unwrap();
    let config = php_array!["csrf_protection" => false];
    FrameworkExtension::new(platform())
        .load(&[config.into()], &mut container)
        .unwrap();

    let config = php_array![
        "providers" => php_array!["some_provider" => php_array!["id" => "foo"]],
        "firewalls" => php_array!["some_firewall" => php_array!["security" => false]],
    ];
    SecurityExtension::new()
        .load(&[config.into()], &mut container)
        .unwrap();

    AddSessionDomainConstraintPass::new()
        .process(&mut container)
        .unwrap();

    container
        .set_definition(
            ".service_subscriber.fallback_container",
            Definition::new(
                Some("Symfony\\Component\\DependencyInjection\\Container"),
                PhpArray::new(),
            ),
        )
        .unwrap();
    container
        .set_alias(
            "Psr\\Container\\ContainerInterface",
            Alias::new(".service_subscriber.fallback_container", false),
        )
        .unwrap();

    // Shared, for the service locators and closures `get()` resolves.
    let shared = Arc::new(Mutex::new(container));
    shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .set_shared(Arc::downgrade(&shared));
    Some(shared)
}

/// The container builder, shared.
type Shared = Arc<Mutex<ContainerBuilder>>;

/// `$container->get('security.http_utils')`.
fn http_utils(container: &Shared) -> Arc<HttpUtils> {
    let utils = container
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get("security.http_utils", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    ServiceObject::<HttpUtils>::of(&utils).expect(HTTP_UTILS)
}

/// `$utils->createRedirectResponse(Request::create('/', 'get'), $path)
/// ->isRedirect($location)`.
fn redirects(utils: &HttpUtils, path: &str, location: &str) -> bool {
    let mut request = Request::create("/").unwrap();
    utils
        .create_redirect_response(&mut request, path.as_bytes(), 302)
        .unwrap()
        .is_redirect(Some(location.as_bytes()))
}

/// The session storage options `cookie_secure` and `cookie_domain`
/// (`cookie_samesite` = `lax`).
fn options(secure: Option<Value>, domain: Option<&str>) -> PhpArray {
    let mut options = PhpArray::new();
    if let Some(domain) = domain {
        options.insert("cookie_domain", Value::from(domain));
    }
    if let Some(secure) = secure {
        options.insert("cookie_secure", secure);
    }
    options.insert("cookie_samesite", Value::from("lax"));
    options
}

#[rstest]
#[case::symfony_blog("https://symfony.com/blog", "https://symfony.com/blog")]
#[case::www_symfony_blog("https://www.symfony.com/blog", "https://www.symfony.com/blog")]
#[case::https_localhost("https://localhost/foo", "https://localhost/foo")]
#[case::www_localhost("https://www.localhost/foo", "http://localhost/")]
#[case::http_symfony("http://symfony.com/blog", "http://localhost/")]
#[case::pirate("http://pirate.com/foo", "http://localhost/")]
fn testSessionCookie(#[case] path: &str, #[case] location: &str) {
    let Some(container) = create_container(Some(options(
        Some(Value::Bool(true)),
        Some(".symfony.com."),
    ))) else {
        return;
    };
    assert!(redirects(&http_utils(&container), path, location));
}

#[rstest]
#[case::symfony_blog("https://symfony.com/blog", "http://localhost/")]
#[case::www_symfony_blog("https://www.symfony.com/blog", "http://localhost/")]
#[case::https_localhost("https://localhost/foo", "https://localhost/foo")]
#[case::www_localhost("https://www.localhost/foo", "http://localhost/")]
#[case::http_symfony("http://symfony.com/blog", "http://localhost/")]
#[case::pirate("http://pirate.com/foo", "http://localhost/")]
fn testSessionNoDomain(#[case] path: &str, #[case] location: &str) {
    let Some(container) = create_container(Some(options(Some(Value::Bool(true)), None))) else {
        return;
    };
    assert!(redirects(&http_utils(&container), path, location));
}

#[rstest]
#[case::symfony_blog("https://symfony.com/blog", "https://symfony.com/blog")]
#[case::www_symfony_blog("https://www.symfony.com/blog", "https://www.symfony.com/blog")]
#[case::https_localhost("https://localhost/foo", "https://localhost/foo")]
#[case::www_localhost("https://www.localhost/foo", "http://localhost/")]
#[case::http_symfony("http://symfony.com/blog", "http://symfony.com/blog")]
#[case::pirate("http://pirate.com/foo", "http://localhost/")]
fn testSessionNoSecure(#[case] path: &str, #[case] location: &str) {
    let Some(container) = create_container(Some(options(None, Some(".symfony.com.")))) else {
        return;
    };
    assert!(redirects(&http_utils(&container), path, location));
}

#[rstest]
#[case::symfony_blog("https://symfony.com/blog", "http://localhost/")]
#[case::www_symfony_blog("https://www.symfony.com/blog", "http://localhost/")]
#[case::https_localhost("https://localhost/foo", "https://localhost/foo")]
#[case::http_localhost("http://localhost/foo", "http://localhost/foo")]
#[case::www_localhost("https://www.localhost/foo", "http://localhost/")]
#[case::http_symfony("http://symfony.com/blog", "http://localhost/")]
#[case::pirate("http://pirate.com/foo", "http://localhost/")]
fn testSessionNoSecureAndNoDomain(#[case] path: &str, #[case] location: &str) {
    let Some(container) = create_container(Some(PhpArray::new())) else {
        return;
    };
    assert!(redirects(&http_utils(&container), path, location));
}

#[rstest]
#[case::symfony_blog("https://symfony.com/blog", "http://localhost/")]
#[case::www_symfony_blog("https://www.symfony.com/blog", "http://localhost/")]
#[case::https_localhost("https://localhost/foo", "https://localhost/foo")]
#[case::http_localhost("http://localhost/foo", "http://localhost/foo")]
#[case::www_localhost("https://www.localhost/foo", "http://localhost/")]
#[case::http_symfony("http://symfony.com/blog", "http://localhost/")]
#[case::pirate("http://pirate.com/foo", "http://localhost/")]
fn testNoSession(#[case] path: &str, #[case] location: &str) {
    let Some(container) = create_container(None) else {
        return;
    };
    assert!(redirects(&http_utils(&container), path, location));
}

#[test]
fn testNoSessionInjectsCurrentHostConstraint() {
    let mut container = ContainerBuilder::new();
    container
        .register("security.http_utils", Some(HTTP_UTILS))
        .unwrap();

    AddSessionDomainConstraintPass::new()
        .process(&mut container)
        .unwrap();

    let arguments = container
        .get_definition("security.http_utils")
        .unwrap()
        .arguments();
    assert!(
        Value::Array(arguments)
            .identical(&Value::Array(php_array!["{^https?://%%s$}i", Value::Null]))
    );
}

/// The redirects of `testSessionAutoSecure`: before and after the
/// request context's scheme becomes `https`.
#[rstest]
#[case::symfony_blog(false, "https://symfony.com/blog", "https://symfony.com/blog")]
#[case::www_symfony_blog(false, "https://www.symfony.com/blog", "https://www.symfony.com/blog")]
#[case::http_symfony(false, "http://symfony.com/blog", "http://symfony.com/blog")]
#[case::pirate(false, "http://pirate.com/foo", "http://localhost/")]
#[case::https_symfony_blog(true, "https://symfony.com/blog", "https://symfony.com/blog")]
#[case::https_www_symfony_blog(
    true,
    "https://www.symfony.com/blog",
    "https://www.symfony.com/blog"
)]
#[case::https_http_symfony(true, "http://symfony.com/blog", "http://localhost/")]
#[case::https_pirate(true, "http://pirate.com/foo", "http://localhost/")]
fn testSessionAutoSecure(#[case] https: bool, #[case] path: &str, #[case] location: &str) {
    let Some(container) = create_container(Some(options(
        Some(Value::from("auto")),
        Some(".symfony.com."),
    ))) else {
        return;
    };
    let utils = http_utils(&container);
    if https {
        set_https(&container);
    }
    assert!(redirects(&utils, path, location));
}

/// `$container->get('router.request_context')->setScheme('https')`.
fn set_https(container: &Shared) {
    let context = container
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get("router.request_context", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    context
        .as_object()
        .and_then(|o| o.call_method("setScheme", &[Value::from("https")]))
        .expect("setScheme()")
        .unwrap();
}

/// The session storage options of the test `name`.
fn recorded_options(name: &str) -> Option<PhpArray> {
    match name {
        "testSessionCookie" => Some(options(Some(Value::Bool(true)), Some(".symfony.com."))),
        "testSessionNoDomain" => Some(options(Some(Value::Bool(true)), None)),
        "testSessionNoSecure" => Some(options(None, Some(".symfony.com."))),
        "testSessionNoSecureAndNoDomain" => Some(PhpArray::new()),
        "testNoSession" => None,
        "testSessionAutoSecure" => Some(options(Some(Value::from("auto")), Some(".symfony.com."))),
        other => panic!("no options for {other}"),
    }
}

/// Each redirect PHP recorded: the `Location` of
/// `createRedirectResponse(Request::create('/', 'get'), $path)`, before
/// and (`testSessionAutoSecure`) after the context's scheme becomes
/// `https`.
#[rstest]
#[case::session_cookie("testSessionCookie")]
#[case::session_no_domain("testSessionNoDomain")]
#[case::session_no_secure("testSessionNoSecure")]
#[case::session_no_secure_and_no_domain("testSessionNoSecureAndNoDomain")]
#[case::no_session("testNoSession")]
#[case::session_auto_secure("testSessionAutoSecure")]
fn testRecordedRedirects(#[case] name: &str) {
    let Some(container) = create_container(recorded_options(name)) else {
        return;
    };
    let utils = http_utils(&container);
    let mut https_set = false;
    let mut actual = Vec::new();
    let mut expected = Vec::new();
    for redirect in DATA["redirects"][name].as_array().expect("redirects") {
        let path = redirect[0].as_str().expect("path");
        let https = redirect[1].as_bool().expect("https");
        if https && !https_set {
            set_https(&container);
            https_set = true;
        }
        let mut request = Request::create("/").unwrap();
        let response = utils
            .create_redirect_response(&mut request, path.as_bytes(), 302)
            .unwrap();
        let location = response.headers().get("Location", None);
        actual.push((
            path,
            https,
            location.map(|l| l.to_string_lossy().into_owned()),
        ));
        expected.push((path, https, redirect[2].as_str().map(str::to_owned)));
    }
    assert_eq!(expected, actual);
}
