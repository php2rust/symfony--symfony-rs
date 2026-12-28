//! `AuthenticatorBundle` (`Tests/Functional/Bundle/AuthenticatorBundle`):
//! the `dummy_form_login` factory its `build()` adds, the `ApiAuthenticator`
//! and `LoginFormAuthenticator` custom authenticators, and the
//! `ProfileController` and `SecurityController` controller services
//! (`AbstractController`s).
//!
//! Upstream: symfony/security-bundle Tests/Functional/Bundle/AuthenticatorBundle/AuthenticatorBundle.php Tests/Functional/Bundle/AuthenticatorBundle/DummyFormLoginFactory.php Tests/Functional/Bundle/AuthenticatorBundle/ApiAuthenticator.php Tests/Functional/Bundle/AuthenticatorBundle/LoginFormAuthenticator.php Tests/Functional/Bundle/AuthenticatorBundle/ProfileController.php Tests/Functional/Bundle/AuthenticatorBundle/SecurityController.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::{
    Handle, Key, PhpArray, PhpObject, PhpString, Thrown, Value, php_array,
};
use php2rs_rustfony_security_bundle::dependency_injection::security::factory::{
    AbstractFactory, AuthenticatorFactoryInterface, Authenticators,
};
use php2rs_rustfony_security_bundle::services::router::Router;
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as Classes};
use symfony_dependency_injection::container_builder::container_of;
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_dependency_injection::{
    ContainerBuilder, Definition, Error as DiError, ErrorKind, Reference, Result as DiResult,
};
use symfony_framework_bundle::controller::{AbstractController, Error as ControllerError};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::json_response::JsonResponse;
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, ResponseHandle};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::program::Program;
use symfony_http_kernel::services::arc_of;
use symfony_routing::url_generator::ReferenceType;
use symfony_security_core::Error as SecurityError;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::exception::Class as SecurityClass;
use symfony_security_core::user::in_memory_user::InMemoryUser;
use symfony_security_core::user::user_interface::UserRef;
use symfony_security_http::authentication::authenticator_manager::{
    AuthenticatorInterface, AuthenticatorObject,
};
use symfony_security_http::authenticator::passport::Passport;
use symfony_security_http::authenticator::passport::badge::user_badge::{UserBadge, UserLoader};
use symfony_security_http::authenticator::passport::credentials::PasswordCredentials;
use symfony_security_http::authenticator::{
    abstract_authenticator, abstract_login_form_authenticator as login_form,
};
use symfony_security_http::entry_point::AuthenticationEntryPointInterface;
use symfony_security_http::http_utils::UrlGenerator;
use symfony_security_http::security_request_attributes::SecurityRequestAttributes;

/// The bundle's class, under the test bundles' namespace.
pub const BUNDLE: &str = "AuthenticatorBundle\\AuthenticatorBundle";

/// The bundle's namespace.
const NAMESPACE: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\AuthenticatorBundle\\";

/// `AbstractController::class`.
const ABSTRACT_CONTROLLER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Controller\\AbstractController";

fn class(name: &str) -> String {
    format!("{NAMESPACE}{name}")
}

/// `AuthenticatorBundle::build()`: adds `DummyFormLoginFactory` to the
/// `security` extension.
///
/// # Errors
///
/// The container has no `security` extension.
pub fn build(container: &mut ContainerBuilder) -> DiResult<()> {
    let extension = container.get_extension("security")?;
    let Some(security) =
        php2rs_rustfony_security_bundle::dependency_injection::SecurityExtension::of(&*extension)
    else {
        return Err(DiError::logic(
            "The \"security\" extension is not SecurityExtension.",
        ));
    };
    security.add_authenticator_factory(Arc::new(DummyFormLoginFactory::new()));
    Ok(())
}

/// `class DummyFormLoginFactory extends FormLoginFactory`.
#[derive(Debug)]
struct DummyFormLoginFactory {
    parent: AbstractFactory,
}

impl DummyFormLoginFactory {
    /// `FormLoginFactory::__construct()`'s options.
    fn new() -> Self {
        let mut parent = AbstractFactory::default();
        parent.add_option("username_parameter", "_username");
        parent.add_option("password_parameter", "_password");
        parent.add_option("csrf_parameter", "_csrf_token");
        parent.add_option("csrf_token_id", "authenticate");
        parent.add_option("enable_csrf", false);
        parent.add_option("post_only", true);
        parent.add_option("form_only", false);
        Self { parent }
    }
}

impl AuthenticatorFactoryInterface for DummyFormLoginFactory {
    fn get_priority(&self) -> i64 {
        -30
    }

    fn get_key(&self) -> &'static str {
        "dummy_form_login"
    }

    fn add_configuration(&self, builder: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        self.parent.add_configuration(builder)
    }

    fn create_authenticator(
        &self,
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
        user_provider_id: Option<&str>,
    ) -> DiResult<Authenticators> {
        let key = self.get_key();
        let authenticator_id = format!("security.authenticator.dummy_form_login.{firewall_name}");
        let mut options = PhpArray::new();
        for (name, value) in config.iter() {
            if self.parent.options().contains_key(name) {
                options.insert(name.clone(), value.clone());
            }
        }
        let success = self.parent.create_authentication_success_handler(
            key,
            container,
            firewall_name,
            config,
        )?;
        let failure = self.parent.create_authentication_failure_handler(
            key,
            container,
            firewall_name,
            config,
        )?;
        let use_forward = options
            .get(&Key::from("use_forward"))
            .is_some_and(Value::is_truthy);
        let authenticator = container.set_definition(
            &authenticator_id,
            Definition::child("security.authenticator.form_login"),
        )?;
        authenticator.replace_argument(
            1,
            Value::from(Reference::new(user_provider_id.unwrap_or_default())),
        )?;
        authenticator.replace_argument(2, Value::from(Reference::new(&success)))?;
        authenticator.replace_argument(3, Value::from(Reference::new(&failure)))?;
        authenticator.replace_argument(4, Value::Array(options))?;
        if use_forward {
            authenticator.add_method_call(
                "setHttpKernel",
                php_array![Value::from(Reference::new("http_kernel"))],
                false,
            )?;
        }
        Ok(Authenticators::One(authenticator_id))
    }

    fn is_abstract_factory(&self) -> bool {
        true
    }
}

/// A security error as what an authenticator throws.
fn security(e: SecurityError) -> Throwable {
    Arc::new(e)
}

/// `class ApiAuthenticator extends AbstractAuthenticator`.
struct ApiAuthenticator {
    self_loading_user: bool,
}

impl AuthenticatorInterface for ApiAuthenticator {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\AuthenticatorBundle\\ApiAuthenticator"
    }

    /// `$request->headers->has('X-USER-EMAIL')`.
    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        Ok(Some(request.with(|r| r.headers().has("X-USER-EMAIL"))))
    }

    fn authenticate(&self, request: &RequestHandle) -> Result<Passport, Throwable> {
        let email = request
            .with(|r| r.headers().get("X-USER-EMAIL", None))
            .map_or_default(|e| e.to_string_lossy().into_owned());
        if !email.contains('@') {
            return Err(security(SecurityError::new(
                SecurityClass::BadCredentials,
                "Email is not a valid email address.",
            )));
        }
        let loader: Option<UserLoader> = self.self_loading_user.then(|| {
            let loader: UserLoader = Arc::new(|username: &str, _: Option<&PhpArray>| {
                let user: UserRef = Arc::new(InMemoryUser::new(
                    Some(username),
                    Some("test"),
                    vec!["ROLE_USER".to_owned()],
                    true,
                )?);
                Ok(Some(user))
            });
            loader
        });
        let badge = UserBadge::new(&email, loader, None, None).map_err(security)?;
        Ok(Passport::self_validating(badge, Vec::new()))
    }

    fn create_token(
        &self,
        passport: &mut Passport,
        firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        abstract_authenticator::create_token(passport, firewall_name)
    }

    fn on_authentication_success(
        &self,
        _request: &RequestHandle,
        _token: &TokenRef,
        _firewall_name: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        Ok(None)
    }

    /// `new JsonResponse(['error' => $exception->getMessageKey()], 403)`.
    fn on_authentication_failure(
        &self,
        _request: &RequestHandle,
        exception: &SecurityError,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        let response = JsonResponse::new(
            Value::Array(php_array!["error" => exception.message_key()]),
            403,
            Vec::<(&str, &str)>::new(),
            false,
        )
        .map_err(|e| Arc::new(e) as Throwable)?;
        Ok(Some(Handle::new(Response::from(response))))
    }
}

/// `class LoginFormAuthenticator extends AbstractLoginFormAuthenticator`.
struct LoginFormAuthenticator {
    url_generator: Router,
}

impl LoginFormAuthenticator {
    /// `$this->urlGenerator->generate($route)`.
    fn generate(&self, route: &str) -> Result<PhpString, Throwable> {
        self.url_generator
            .generate(
                route.as_bytes(),
                PhpArray::new(),
                ReferenceType::AbsolutePath,
            )
            .map_err(|e| Arc::new(e) as Throwable)
    }

    /// `getLoginUrl($request)`: the main firewall's check route when the
    /// URI has `main` (after its first character), the custom one's
    /// otherwise.
    fn get_login_url(&self, request: &RequestHandle) -> Result<PhpString, Throwable> {
        let uri = request
            .with_mut(Request::get_uri)
            .map_err(|e| Arc::new(e) as Throwable)?;
        let main = uri
            .as_bytes()
            .windows(4)
            .position(|w| w == b"main")
            .is_some_and(|position| position > 0);
        self.generate(if main {
            "security_main_login"
        } else {
            "security_custom_login"
        })
    }
}

impl AuthenticatorInterface for LoginFormAuthenticator {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\AuthenticatorBundle\\LoginFormAuthenticator"
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        let login_url = self.get_login_url(request)?;
        request
            .with_mut(|r| login_form::supports(r, login_url.as_bytes()))
            .map(Some)
    }

    fn authenticate(&self, request: &RequestHandle) -> Result<Passport, Throwable> {
        let (username, password) = request.with_mut(|r| -> Result<_, Throwable> {
            let parameter = |name: &str| -> String {
                r.request()
                    .get(name, Value::from(""))
                    .ok()
                    .and_then(|v| v.to_php_string())
                    .map_or_default(|s| s.to_string_lossy().into_owned())
            };
            let username = parameter("_username");
            let password = parameter("_password");
            r.get_session()
                .map_err(|e| Arc::new(e) as Throwable)?
                .set(
                    SecurityRequestAttributes::LAST_USERNAME,
                    Value::from(username.as_str()),
                )
                .map_err(|e| Arc::new(e) as Throwable)?;
            Ok((username, password))
        })?;
        let badge = UserBadge::new(&username, None, None, None).map_err(security)?;
        Ok(Passport::new(
            badge,
            PasswordCredentials::new(password),
            Vec::new(),
        ))
    }

    fn create_token(
        &self,
        passport: &mut Passport,
        firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        abstract_authenticator::create_token(passport, firewall_name)
    }

    /// `new RedirectResponse($this->urlGenerator->generate('security_'.
    /// $firewallName.'_profile'))`.
    fn on_authentication_success(
        &self,
        _request: &RequestHandle,
        _token: &TokenRef,
        firewall_name: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        let url = self.generate(&format!("security_{firewall_name}_profile"))?;
        let response = RedirectResponse::new(url, 302, Vec::<(&str, &str)>::new())
            .map_err(|e| Arc::new(e) as Throwable)?;
        Ok(Some(Handle::new(Response::from(response))))
    }

    fn on_authentication_failure(
        &self,
        request: &RequestHandle,
        exception: &SecurityError,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        let login_url = self.get_login_url(request)?;
        login_form::on_authentication_failure(request, exception, login_url).map(Some)
    }

    fn as_entry_point(&self) -> Option<&dyn AuthenticationEntryPointInterface> {
        Some(self)
    }

    fn is_interactive(&self) -> bool {
        login_form::is_interactive()
    }
}

impl AuthenticationEntryPointInterface for LoginFormAuthenticator {
    fn start(
        &self,
        request: &RequestHandle,
        _auth_exception: Option<&SecurityError>,
    ) -> Result<Response, Throwable> {
        login_form::start(self.get_login_url(request)?)
    }
}

/// A service locator as the container of an `AbstractController`.
struct LocatorContainer(Arc<ServiceLocator>);

impl ContainerInterface for LocatorContainer {
    fn set(&self, id: &str, _service: Option<Value>) -> DiResult<()> {
        Err(DiError::logic(format!(
            "A service locator cannot set \"{id}\"."
        )))
    }

    fn get(&self, id: &str, invalid_behavior: InvalidBehavior) -> DiResult<Option<Value>> {
        if !self.0.has(id) && invalid_behavior != InvalidBehavior::Exception {
            return Ok(None);
        }
        self.0.get(id).map(Some)
    }

    fn has(&self, id: &str) -> bool {
        self.0.has(id)
    }

    fn initialized(&self, _id: &str) -> bool {
        false
    }

    fn get_parameter(&self, name: &str) -> DiResult<Value> {
        Err(DiError::logic(format!(
            "A service locator has no parameter \"{name}\"."
        )))
    }

    fn has_parameter(&self, _name: &str) -> bool {
        false
    }

    fn set_parameter(&self, name: &str, _value: Value) -> DiResult<()> {
        Err(DiError::logic(format!(
            "A service locator cannot set the parameter \"{name}\"."
        )))
    }
}

/// A controller service: an `AbstractController` of class `class`, and
/// the container value its `setContainer()` was given last.
#[derive(Debug)]
struct ControllerService {
    class: String,
    state: Mutex<(AbstractController, Value)>,
}

impl ControllerService {
    fn value(class: String) -> Value {
        let controller = AbstractController::new(class.clone());
        Value::Object(Arc::new(Self {
            class,
            state: Mutex::new((controller, Value::Null)),
        }))
    }

    /// The controller of a `$this` value.
    fn controller(this: &Value) -> Result<AbstractController, Throwable> {
        this.as_object()
            .and_then(|o| o.downcast_ref::<Self>())
            .map(|service| {
                service
                    .state
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .0
                    .clone()
            })
            .ok_or_else(|| {
                PhpException::new(PhpClass::Error, "Not an AbstractController.").throwable()
            })
    }
}

impl PhpObject for ControllerService {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class) || class.eq_ignore_ascii_case(ABSTRACT_CONTROLLER)
    }

    fn methods(&self) -> Vec<String> {
        vec!["setContainer".to_owned()]
    }

    /// `setContainer($container)`: the previous container.
    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("setContainer") {
            return None;
        }
        let given = arguments.first().cloned().unwrap_or(Value::Null);
        // The subscriber's locator, or the container that the controller
        // resolver checks with (`instantiateController()`).
        let container: Arc<dyn ContainerInterface> = if let Some(locator) =
            arc_of::<ServiceLocator>(&given)
        {
            Arc::new(LocatorContainer(locator))
        } else if let Some(container) = container_of(&given) {
            container
        } else {
            return Some(Err(Thrown::new(
                "TypeError",
                format!(
                    "{ABSTRACT_CONTROLLER}::setContainer(): Argument #1 ($container) must be of type Psr\\Container\\ContainerInterface, {} given",
                    given.debug_type()
                ),
                0,
            )));
        };
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.0.set_container(container);
        Some(Ok(std::mem::replace(&mut state.1, given)))
    }
}

/// What an `AbstractController` method threw.
fn thrown(e: ControllerError) -> Throwable {
    match e {
        ControllerError::Security(e) => Arc::new(e),
        ControllerError::DependencyInjection(e) => Arc::new(e),
        ControllerError::HttpFoundation(e) => Arc::new(e),
        ControllerError::Thrown(e) => e,
        ControllerError::Http(e) => Arc::new(e),
        ControllerError::Logic(message) => {
            PhpException::new(PhpClass::LogicException, message).throwable()
        }
        ControllerError::Runtime(message) => {
            PhpException::new(PhpClass::RuntimeException, message).throwable()
        }
    }
}

/// `new Response($content)`.
fn response(content: &str) -> Result<ControllerResult, Throwable> {
    let response = Response::new(Some(content), 200, ResponseHeaderBag::empty())
        .map_err(|e| Arc::new(e) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// The user's identifier (`$this->getUser()->getUserIdentifier()`).
fn user_identifier(controller: &AbstractController) -> Result<String, Throwable> {
    let user = controller.get_user().map_err(thrown)?;
    user.map(|user| user.get_user_identifier()).ok_or_else(|| {
        PhpException::new(
            PhpClass::Error,
            "Call to a member function getUserIdentifier() on null",
        )
        .throwable()
    })
}

/// A public method of a controller class.
fn method(
    class: &str,
    name: &str,
    body: fn(&AbstractController) -> Result<ControllerResult, Throwable>,
) -> Method {
    let full = format!("{class}::{name}");
    let message = format!("Non-static method {full}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&full);
    Method::new(name, unbound).with_this(move |this, _| body(&ControllerService::controller(this)?))
}

/// The program the controllers are.
pub fn program() -> Program {
    let profile = class("ProfileController");
    let security = class("SecurityController");
    let mut classes = ClassRegistry::new();
    // `__invoke()`: `denyAccessUnlessGranted('ROLE_USER')`, then
    // `json(['email' => $this->getUser()->getUserIdentifier()])`.
    let invoke = method(&profile, "__invoke", |controller| {
        controller
            .deny_access_unless_granted(&Value::from("ROLE_USER"), &Value::Null, None)
            .map_err(thrown)?;
        let email = user_identifier(controller)?;
        let json = controller
            .json(
                Value::Array(php_array!["email" => email]),
                200,
                Vec::new(),
                &PhpArray::new(),
            )
            .map_err(thrown)?;
        Ok(ControllerResult::Response(Handle::new(Response::from(
            json,
        ))))
    });
    let check = method(&security, "checkAction", |_| response("OK"));
    let welcome = method(&security, "profileAction", |controller| {
        response(&format!("Welcome {}!", user_identifier(controller)?))
    });
    for declared in [
        Class::new(&profile).with_method(invoke),
        Class::new(&security)
            .with_method(check)
            .with_method(welcome),
    ] {
        if let Err(error) = classes.declare_class(declared) {
            panic!("AuthenticatorBundle: {error:?}");
        }
    }
    Program::new(classes, Registry::default())
}

/// An authenticator service.
fn authenticator(authenticator: &Arc<dyn AuthenticatorInterface>) -> Value {
    AuthenticatorObject::value(authenticator)
}

/// Declares the constructors of the bundle's services.
pub fn register_services(registry: &mut Classes) {
    for name in ["ProfileController", "SecurityController"] {
        let class = class(name);
        registry.add_implementation(
            ClassMetadata::class(&class)
                .with_constructor(move |_| Ok(ControllerService::value(class.clone()))),
        );
    }
    registry.add_implementation(
        ClassMetadata::class(&class("ApiAuthenticator")).with_constructor(|arguments| {
            let self_loading_user = arguments
                .get(&Key::Int(0))
                .or_else(|| arguments.get(&Key::from("selfLoadingUser")))
                .is_some_and(Value::is_truthy);
            let api: Arc<dyn AuthenticatorInterface> =
                Arc::new(ApiAuthenticator { self_loading_user });
            Ok(authenticator(&api))
        }),
    );
    registry.add_implementation(
        ClassMetadata::class(&class("LoginFormAuthenticator")).with_constructor(|arguments| {
            let router = arguments
                .get(&Key::Int(0))
                .or_else(|| arguments.get(&Key::from("urlGenerator")))
                .cloned()
                .unwrap_or(Value::Null);
            if router.as_object().is_none() {
                return Err(DiError::new(
                    ErrorKind::Other("TypeError".to_owned()),
                    format!(
                        "{}::__construct(): Argument #1 ($urlGenerator) must be of type Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface, {} given",
                        class("LoginFormAuthenticator"),
                        router.debug_type()
                    ),
                ));
            }
            let login_form: Arc<dyn AuthenticatorInterface> = Arc::new(LoginFormAuthenticator {
                url_generator: Router(router),
            });
            Ok(authenticator(&login_form))
        }),
    );
}
