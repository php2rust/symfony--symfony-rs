//! `SecurityBundle`'s functional test bundles (`Tests/Functional/Bundle`):
//! the bundles the test cases' `bundles.php` name, their extensions, and
//! the constructors of their services, as PHP objects with upstream's
//! methods (their class metadata, `getSubscribedEvents()` included, is
//! the recorded one).
//!
//! Upstream: symfony/security-bundle Tests/Functional/Bundle/TestBundle.php Tests/Functional/Bundle/MissingUserProviderBundle/MissingUserProviderBundle.php Tests/Functional/Bundle/AutowiringBundle/AutowiringBundle.php Tests/Functional/Bundle/AutowiringBundle/AutowiredServices.php Tests/Functional/Bundle/EventBundle/EventBundle.php Tests/Functional/Bundle/EventBundle/DependencyInjection/EventExtension.php Tests/Functional/Bundle/EventBundle/EventSubscriber/TestSubscriber.php Tests/Functional/Bundle/FirewallEntryPointBundle/FirewallEntryPointBundle.php Tests/Functional/Bundle/FirewallEntryPointBundle/DependencyInjection/FirewallEntryPointExtension.php Tests/Functional/Bundle/FirewallEntryPointBundle/Security/EntryPointStub.php Tests/Functional/app/RequestContextRunner.php Tests/Functional/FixedCsrfTokenManager.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, Value};
use symfony_config::file_locator::FileLocator;
use symfony_config::loader::LoaderInterface as _;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{CheckTypeDeclarationsPass, Pass, PassType};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::extension_trait::with_shared;
use symfony_dependency_injection::extension::{Extension, ExtensionInterface};
use symfony_dependency_injection::kernel::BundleInterface;
use symfony_dependency_injection::loader::{YamlFileLoader, from_config_error};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_event_dispatcher::{Callable, EventDispatcherInterface, EventObject, Throwable};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};
use symfony_http_kernel::event::RequestEvent;
use symfony_security_core::Error as SecurityError;
use symfony_security_csrf::values::token_manager_value;
use symfony_security_csrf::{CsrfToken, CsrfTokenManagerInterface, Error as CsrfError};
use symfony_security_http::entry_point::{AuthenticationEntryPointInterface, EntryPointObject};

/// The test bundles' namespace.
pub const NAMESPACE: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\";

/// Upstream's `Tests/Functional/Bundle`, where the bundles' files are.
const BUNDLE_DIR: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../upstream/symfony/security-bundle/Tests/Functional/Bundle"
);

/// The constructor of a bundle's extension.
type NewExtension = fn() -> Arc<dyn ExtensionInterface>;

/// A test bundle: its class (under [`NAMESPACE`]), its extension and
/// whether it is `TestBundle` (whose `build()` adds to the container).
pub struct FunctionalBundle {
    /// The class, relative to [`NAMESPACE`].
    class: &'static str,
    extension: Option<NewExtension>,
}

impl BundleSubclass for FunctionalBundle {
    fn file_name(&self) -> String {
        format!("{BUNDLE_DIR}/{}.php", self.class.replace('\\', "/"))
    }

    /// `TestBundle::build()`.
    fn build(bundle: &Bundle<Self>, container: &mut ContainerBuilder) -> Result<()> {
        if bundle.subject().class == super::authenticator_bundle::BUNDLE {
            return super::authenticator_bundle::build(container);
        }
        if bundle.subject().class == super::form_login_bundle::BUNDLE {
            return super::form_login_bundle::build(container);
        }
        if bundle.subject().class != "TestBundle" {
            return Ok(());
        }
        container.set_parameter("container.build_hash", "test_bundle")?;
        container.set_parameter(
            "container.build_time",
            php2rs_compatibility_tools::value::clock::time(),
        )?;
        container.set_parameter("container.build_id", "test_bundle")?;
        container.add_compiler_pass(
            Pass::new(CheckTypeDeclarationsPass::new(true, Vec::new())),
            PassType::AfterRemoving,
            -100,
        )?;
        Ok(())
    }

    fn create_container_extension(
        bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(bundle.subject().extension.map(|extension| extension()))
    }
}

/// `new <name>()` of a test bundle, if it is ported.
pub fn named(name: &str) -> Option<Arc<dyn BundleInterface>> {
    let (class, extension): (&'static str, Option<NewExtension>) = match name {
        "TestBundle" => ("TestBundle", None),
        "MissingUserProviderBundle" => {
            ("MissingUserProviderBundle\\MissingUserProviderBundle", None)
        }
        "AutowiringBundle" => ("AutowiringBundle\\AutowiringBundle", None),
        "EventBundle" => (
            "EventBundle\\EventBundle",
            Some(|| Arc::new(EventExtension::new())),
        ),
        "JsonLoginBundle" => (super::json_login_bundle::BUNDLE, None),
        "RememberMeBundle" => (super::remember_me_bundle::BUNDLE, None),
        "AuthenticatorBundle" => (super::authenticator_bundle::BUNDLE, None),
        "AccessTokenBundle" => (super::access_token_bundle::BUNDLE, None),
        "CsrfFormLoginBundle" => (super::csrf_form_login_bundle::BUNDLE, None),
        "SecuredPageBundle" => (super::security_test_bundle::BUNDLE, None),
        "FormLoginBundle" => (
            super::form_login_bundle::BUNDLE,
            Some(|| Arc::new(super::form_login_bundle::FormLoginExtension::new())),
        ),
        "RequestTrackerBundle" => (
            super::form_login_bundle::TRACKER_BUNDLE,
            Some(|| Arc::new(super::form_login_bundle::RequestTrackerExtension::new())),
        ),
        "FirewallEntryPointBundle" => (
            "FirewallEntryPointBundle\\FirewallEntryPointBundle",
            Some(|| Arc::new(FirewallEntryPointExtension::new())),
        ),
        _ => return None,
    };
    Some(Arc::new(Bundle::new(
        format!("{NAMESPACE}{class}"),
        FunctionalBundle { class, extension },
    )))
}

/// `final class EventExtension extends Extension`.
struct EventExtension {
    base: Extension,
}

impl EventExtension {
    fn new() -> Self {
        Self {
            base: Extension::new(format!(
                "{NAMESPACE}EventBundle\\DependencyInjection\\EventExtension"
            )),
        }
    }
}

impl ExtensionInterface for EventExtension {
    fn class(&self) -> &str {
        self.base.class()
    }

    /// `load()`: registers `test_subscriber`, public, as an event
    /// subscriber.
    fn load(&self, _configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        container
            .register("test_subscriber", Some(TEST_SUBSCRIBER))?
            .set_public(true)
            .add_tag("kernel.event_subscriber", PhpArray::new());
        Ok(())
    }

    fn get_alias(&self) -> String {
        self.base.get_alias().unwrap_or_default()
    }

    fn is_extension(&self) -> bool {
        true
    }
}

/// `class FirewallEntryPointExtension extends Extension`.
struct FirewallEntryPointExtension {
    base: Extension,
}

impl FirewallEntryPointExtension {
    fn new() -> Self {
        Self {
            base: Extension::new(format!(
                "{NAMESPACE}FirewallEntryPointBundle\\DependencyInjection\\FirewallEntryPointExtension"
            )),
        }
    }
}

impl ExtensionInterface for FirewallEntryPointExtension {
    fn class(&self) -> &str {
        self.base.class()
    }

    /// `load()`: `services.yml` of the bundle's `Resources/config`.
    fn load(&self, _configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        with_shared(container, |shared| {
            let loader = YamlFileLoader::new(
                shared.clone(),
                Arc::new(FileLocator::new([format!(
                    "{BUNDLE_DIR}/FirewallEntryPointBundle/DependencyInjection/../Resources/config"
                )])),
                None,
                false,
            );
            loader
                .load(&Value::from("services.yml"), None)
                .map_err(|e| from_config_error(&e))?;
            Ok(())
        })
    }

    fn get_alias(&self) -> String {
        self.base.get_alias().unwrap_or_default()
    }

    fn is_extension(&self) -> bool {
        true
    }
}

/// `AutowiredServices::class`.
const AUTOWIRED_SERVICES: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\AutowiringBundle\\AutowiredServices";

/// `TestSubscriber::class`.
pub const TEST_SUBSCRIBER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\EventBundle\\EventSubscriber\\TestSubscriber";

/// `EntryPointStub::class`.
const ENTRY_POINT_STUB: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\FirewallEntryPointBundle\\Security\\EntryPointStub";

/// `EntryPointStub::RESPONSE_TEXT`.
pub const RESPONSE_TEXT: &str = "2be8e651259189d841a19eecdf37e771e2431741";

/// `final class TestSubscriber implements EventSubscriberInterface`:
/// `__call()` counts the calls of each method in `$calledMethods`.
#[derive(Default)]
pub struct TestSubscriber {
    called_methods: Mutex<PhpArray>,
}

impl TestSubscriber {
    /// `$calledMethods`.
    pub fn called_methods(&self) -> PhpArray {
        self.called_methods
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Callable for TestSubscriber {
    fn class(&self) -> &'static str {
        TEST_SUBSCRIBER
    }

    /// `__call($name, $arguments)`: `$this->calledMethods[$name] =
    /// ($this->calledMethods[$name] ?? 0) + 1`.
    fn call(
        &self,
        method: &str,
        _event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> std::result::Result<(), Throwable> {
        let mut called = self
            .called_methods
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let key = Key::from(method);
        let count = match called.get(&key) {
            Some(Value::Int(count)) => *count,
            _ => 0,
        };
        called.insert(key, Value::Int(count + 1));
        Ok(())
    }
}

/// `RequestContextRunner::class`.
const REQUEST_CONTEXT_RUNNER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\app\\RequestContextRunner";

/// `FixedCsrfTokenManager::class`.
const FIXED_CSRF_TOKEN_MANAGER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\FixedCsrfTokenManager";

/// What [`RequestContextRunner`] runs.
type ContextCallable =
    Box<dyn FnOnce() -> std::result::Result<(), symfony_browser_kit::Error> + Send>;

/// `class RequestContextRunner`: runs a callable in a request, for the
/// services of the request's scope that it needs.
#[derive(Default)]
pub struct RequestContextRunner {
    callable: Mutex<Option<ContextCallable>>,
}

impl RequestContextRunner {
    /// `$runner->callable = $callable`.
    pub fn set_callable(
        &self,
        callable: impl FnOnce() -> std::result::Result<(), symfony_browser_kit::Error> + Send + 'static,
    ) {
        *self.callable.lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(callable));
    }
}

impl Callable for RequestContextRunner {
    fn class(&self) -> &'static str {
        REQUEST_CONTEXT_RUNNER
    }

    /// `__invoke(RequestEvent $event)`: the callable runs one time, and an
    /// empty response ends the request.
    fn call(
        &self,
        _method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> std::result::Result<(), Throwable> {
        let callable = self
            .callable
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let Some(callable) = callable else {
            return Ok(());
        };
        callable().map_err(|e| Box::new(e) as Throwable)?;
        if let Some(event) = event.downcast_mut::<RequestEvent>() {
            let response = Response::new(Some(""), 200, ResponseHeaderBag::empty())
                .map_err(|e| Box::new(e) as Throwable)?;
            event.set_response(Handle::new(response));
        }
        Ok(())
    }
}

/// `class FixedCsrfTokenManager implements CsrfTokenManagerInterface`.
#[derive(Debug)]
pub struct FixedCsrfTokenManager;

impl FixedCsrfTokenManager {
    /// `FixedCsrfTokenManager::VALUE`.
    pub const VALUE: &str = "a-token-no-other-manager-mints";
}

impl CsrfTokenManagerInterface for FixedCsrfTokenManager {
    fn get_token(&self, token_id: &str) -> std::result::Result<CsrfToken, CsrfError> {
        Ok(CsrfToken::new(token_id, Some(Self::VALUE)))
    }

    fn refresh_token(&self, token_id: &str) -> std::result::Result<CsrfToken, CsrfError> {
        self.get_token(token_id)
    }

    fn remove_token(&self, _token_id: &str) -> std::result::Result<Option<String>, CsrfError> {
        Ok(None)
    }

    fn is_token_valid(&self, token: &CsrfToken) -> std::result::Result<bool, CsrfError> {
        Ok(token.get_value() == Self::VALUE)
    }

    fn class(&self) -> &'static str {
        FIXED_CSRF_TOKEN_MANAGER
    }
}

/// `class EntryPointStub implements AuthenticationEntryPointInterface`.
struct EntryPointStub;

impl AuthenticationEntryPointInterface for EntryPointStub {
    /// `start()`: `new Response(self::RESPONSE_TEXT)`.
    fn start(
        &self,
        _request: &RequestHandle,
        _auth_exception: Option<&SecurityError>,
    ) -> std::result::Result<Response, symfony_http_kernel::exception::Throwable> {
        Response::new(
            Some(php2rs_compatibility_tools::value::PhpString::from(
                RESPONSE_TEXT,
            )),
            200,
            ResponseHeaderBag::empty(),
        )
        .map_err(|e| Arc::new(e) as symfony_http_kernel::exception::Throwable)
    }
}

/// Declares the constructors of the bundles' services.
pub fn register_services(registry: &mut ClassRegistry) {
    super::json_login_bundle::register_services(registry);
    super::login_link_bundle::register_services(registry);
    super::decorating_handlers::register_services(registry);
    super::remember_me_bundle::register_services(registry);
    super::authenticator_bundle::register_services(registry);
    super::security_test_bundle::register_services(registry);
    super::access_token_bundle::register_services(registry);
    super::form_login_bundle::register_services(registry);
    super::csrf_form_login_bundle::register_services(registry);
    super::json_login_ldap_bundle::register_services(registry);
    super::oidc_bundle::register_services(registry);
    super::is_granted_test::register_services(registry);
    registry.add_implementation(
        ClassMetadata::class(REQUEST_CONTEXT_RUNNER).with_constructor(|_| {
            Ok(CallableObject::new(Arc::new(RequestContextRunner::default())).into_value())
        }),
    );
    registry.add_implementation(
        ClassMetadata::class(FIXED_CSRF_TOKEN_MANAGER)
            .with_constructor(|_| Ok(token_manager_value(Arc::new(FixedCsrfTokenManager)))),
    );
    // `new AutowiredServices($accessDecisionManager)`.
    registry.add_implementation(ClassMetadata::class(AUTOWIRED_SERVICES).with_constructor(
        |arguments: &PhpArray| {
            let manager = arguments
                .get(&Key::Int(0))
                .or_else(|| arguments.get(&Key::from("accessDecisionManager")))
                .cloned()
                .unwrap_or(Value::Null);
            Ok(ServiceObject::new(AUTOWIRED_SERVICES)
                .method("getAccessDecisionManager", move |_, _| Ok(manager.clone()))
                .into_value())
        },
    ));
    registry.add_implementation(ClassMetadata::class(TEST_SUBSCRIBER).with_constructor(|_| {
        Ok(CallableObject::new(Arc::new(TestSubscriber::default())).into_value())
    }));
    registry.add_implementation(
        ClassMetadata::class(ENTRY_POINT_STUB).with_constructor(|_| {
            Ok(EntryPointObject::value(
                ENTRY_POINT_STUB,
                Vec::new(),
                Arc::new(EntryPointStub),
            ))
        }),
    );
}
