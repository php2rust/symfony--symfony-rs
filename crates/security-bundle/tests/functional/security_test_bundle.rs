//! The classes of `SecurityTest`'s test cases: `SecuredPageBundle`'s
//! `AdminController` and `ArrayUserProvider` (`AbstractTokenCompareRoles`),
//! and the classes at the end of `SecurityTest.php`: `UserWithoutEquatable`
//! and the `ForceLoginController`, `LogoutController` and
//! `LoggedInController` controller services (`SecurityHelper`).
//!
//! Upstream: symfony/security-bundle Tests/Functional/SecurityTest.php Tests/Functional/Bundle/SecuredPageBundle/SecuredPageBundle.php Tests/Functional/Bundle/SecuredPageBundle/Controller/AdminController.php Tests/Functional/Bundle/SecuredPageBundle/Security/Core/User/ArrayUserProvider.php

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Once, PoisonError};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::Classes;
use php2rs_compatibility_tools::value::{
    Handle, Key, Object, PhpArray, PhpObject, PhpString, Thrown, Value, php_array,
};
use php2rs_rustfony_security_bundle::Security;
use php2rs_rustfony_security_bundle::services::object::ServiceObject;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as Classes2};
use symfony_dependency_injection::{Error as DiError, ErrorKind};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::json_response::JsonResponse;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::program::Program;
use symfony_security_core::exception::{Class as SecurityClass, Error as SecurityError};
use symfony_security_core::user::in_memory_user::{IN_MEMORY_USER, InMemoryUser};
use symfony_security_core::user::user_interface::{
    PASSWORD_AUTHENTICATED_USER_INTERFACE, PasswordAuthenticatedUserInterface, USER_INTERFACE,
    UserInterface, UserRef, register_user_class, user_of,
};
use symfony_security_core::user::user_provider_interface::UserProviderInterface;

/// The bundle's class, under the test bundles' namespace.
pub const BUNDLE: &str = "SecuredPageBundle\\SecuredPageBundle";

/// `AdminController::class`.
const ADMIN_CONTROLLER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\SecuredPageBundle\\Controller\\AdminController";

/// `ArrayUserProvider::class`.
const ARRAY_USER_PROVIDER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\SecuredPageBundle\\Security\\Core\\User\\ArrayUserProvider";

/// `UserWithoutEquatable::class`.
pub const USER_WITHOUT_EQUATABLE: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\UserWithoutEquatable";

/// `ForceLoginController::class`.
pub const FORCE_LOGIN_CONTROLLER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\ForceLoginController";

/// `LogoutController::class`.
pub const LOGOUT_CONTROLLER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\LogoutController";

/// `LoggedInController::class`.
const LOGGED_IN_CONTROLLER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\LoggedInController";

/// `UserProviderInterface::class`.
const USER_PROVIDER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\UserProviderInterface";

/// `final class UserWithoutEquatable implements UserInterface,
/// PasswordAuthenticatedUserInterface`.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's four account flags"
)]
pub struct UserWithoutEquatable {
    username: String,
    password: Option<String>,
    enabled: bool,
    account_non_expired: bool,
    credentials_non_expired: bool,
    account_non_locked: bool,
    roles: Vec<String>,
}

impl UserWithoutEquatable {
    /// `new UserWithoutEquatable($username, $password, $roles,
    /// $enabled)` (the other flags `true`).
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty username.
    pub fn new(
        username: Option<&str>,
        password: Option<&str>,
        roles: Vec<String>,
        enabled: bool,
    ) -> Result<Self, SecurityError> {
        let Some(username) = username.filter(|u| !u.is_empty()) else {
            return Err(SecurityError::php(
                "InvalidArgumentException",
                "The username cannot be empty.",
            ));
        };
        register();
        Ok(Self {
            username: username.to_owned(),
            password: password.map(str::to_owned),
            enabled,
            account_non_expired: true,
            credentials_non_expired: true,
            account_non_locked: true,
            roles,
        })
    }

    /// The user from its private properties (`unserialize()`).
    fn from_properties(data: &PhpArray) -> Result<Self, SecurityError> {
        let property = |name: &str| {
            data.get(&Key::from(
                format!("\0{USER_WITHOUT_EQUATABLE}\0{name}").as_str(),
            ))
            .cloned()
            .unwrap_or_default()
        };
        let text = |value: &Value| match value {
            Value::String(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        };
        let roles = match property("roles") {
            Value::Array(roles) => roles.values().filter_map(text).collect(),
            _ => Vec::new(),
        };
        let mut user = Self::new(
            text(&property("username")).as_deref(),
            text(&property("password")).as_deref(),
            roles,
            property("enabled").is_truthy(),
        )?;
        user.account_non_expired = property("accountNonExpired").is_truthy();
        user.credentials_non_expired = property("credentialsNonExpired").is_truthy();
        user.account_non_locked = property("accountNonLocked").is_truthy();
        Ok(user)
    }
}

/// `"\0UserWithoutEquatable\0$name"`: a private property's name.
fn private(name: &str) -> String {
    format!("\0{USER_WITHOUT_EQUATABLE}\0{name}")
}

/// A list of roles.
fn roles_value(roles: &[String]) -> Value {
    Value::Array(PhpArray::list(
        roles.iter().map(|r| Value::from(r.as_str())),
    ))
}

impl UserInterface for UserWithoutEquatable {
    fn get_roles(&self) -> Vec<String> {
        self.roles.clone()
    }

    fn get_user_identifier(&self) -> String {
        self.username.clone()
    }

    fn as_password_authenticated(&self) -> Option<&dyn PasswordAuthenticatedUserInterface> {
        Some(self)
    }
}

impl PasswordAuthenticatedUserInterface for UserWithoutEquatable {
    fn get_password(&self) -> Option<String> {
        self.password.clone()
    }
}

impl PhpObject for UserWithoutEquatable {
    fn class(&self) -> &'static str {
        USER_WITHOUT_EQUATABLE
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            private("username").as_str(),
            Value::from(self.username.as_str()),
        );
        properties.insert(
            private("password").as_str(),
            self.password.as_deref().map_or(Value::Null, Value::from),
        );
        properties.insert(private("enabled").as_str(), Value::Bool(self.enabled));
        properties.insert(
            private("accountNonExpired").as_str(),
            Value::Bool(self.account_non_expired),
        );
        properties.insert(
            private("credentialsNonExpired").as_str(),
            Value::Bool(self.credentials_non_expired),
        );
        properties.insert(
            private("accountNonLocked").as_str(),
            Value::Bool(self.account_non_locked),
        );
        properties.insert(private("roles").as_str(), roles_value(&self.roles));
        properties
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(self.username.as_str().into())
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            USER_INTERFACE,
            PASSWORD_AUTHENTICATED_USER_INTERFACE,
            "Stringable",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        [
            "__construct",
            "__toString",
            "getRoles",
            "getPassword",
            "getSalt",
            "getUserIdentifier",
            "isAccountNonExpired",
            "isAccountNonLocked",
            "isCredentialsNonExpired",
            "isEnabled",
            "eraseCredentials",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "__tostring" | "getuseridentifier" => Value::from(self.username.as_str()),
            "getroles" => roles_value(&self.roles),
            "getpassword" => self.password.as_deref().map_or(Value::Null, Value::from),
            "getsalt" => Value::from(""),
            "isaccountnonexpired" => Value::Bool(self.account_non_expired),
            "isaccountnonlocked" => Value::Bool(self.account_non_locked),
            "iscredentialsnonexpired" => Value::Bool(self.credentials_non_expired),
            "isenabled" => Value::Bool(self.enabled),
            "erasecredentials" => Value::Null,
            _ => return None,
        }))
    }
}

/// Lets `user_of()` and `unserialize()` (the session's token) know
/// `UserWithoutEquatable`, as PHP's autoloader does.
fn register() {
    static ONCE: Once = Once::new();
    register_user_class::<UserWithoutEquatable>();
    ONCE.call_once(|| symfony_security_core::php::register_classes(allow_class));
}

/// Adds `UserWithoutEquatable` to an `unserialize()` class table.
fn allow_class(classes: &mut Classes) {
    classes.allow_with_try(
        USER_WITHOUT_EQUATABLE,
        Arc::new(|data: PhpArray| {
            UserWithoutEquatable::from_properties(&data)
                .map(|user| Arc::new(user) as Object)
                .map_err(|e| e.to_thrown())
        }),
    );
}

thread_local! {
    /// `ArrayUserProvider::$users`: the test's (its kernel runs on the
    /// test's thread, and each test makes one provider).
    static USERS: RefCell<HashMap<String, UserRef>> = RefCell::new(HashMap::new());
}

/// Empties `ArrayUserProvider::$users`, as a new provider starts.
pub fn reset_array_users() {
    USERS.with_borrow_mut(HashMap::clear);
}

/// `class ArrayUserProvider implements UserProviderInterface`.
struct ArrayUserProvider;

impl ArrayUserProvider {
    /// `getUser($username)`; a missing user is `null`.
    fn get_user(username: &str) -> Option<UserRef> {
        USERS.with_borrow(|users| users.get(username).cloned())
    }

    /// The user argument at `position` of a method.
    fn user_argument(
        method: &str,
        arguments: &[Value],
        position: usize,
    ) -> Result<UserRef, Thrown> {
        let given = arguments.get(position).cloned().unwrap_or_default();
        user_of(&given).ok_or_else(|| {
            Thrown::new(
                "TypeError",
                format!(
                    "{ARRAY_USER_PROVIDER}::{method}(): Argument #{} ($user) must be of type {USER_INTERFACE}, {} given",
                    position + 1,
                    given.debug_type()
                ),
                0,
            )
        })
    }

    /// `addUser($user)`.
    fn add_user(_: &dyn UserProviderInterface, arguments: &[Value]) -> Result<Value, Thrown> {
        let user = Self::user_argument("addUser", arguments, 0)?;
        USERS.with_borrow_mut(|users| users.insert(user.get_user_identifier(), user));
        Ok(Value::Null)
    }

    /// `setUser($username, $user)`.
    fn set_user(_: &dyn UserProviderInterface, arguments: &[Value]) -> Result<Value, Thrown> {
        let username = arguments.first().map_or_default(text);
        let user = Self::user_argument("setUser", arguments, 1)?;
        USERS.with_borrow_mut(|users| users.insert(username, user));
        Ok(Value::Null)
    }

    /// The error of a missing user.
    fn not_found(identifier: &str) -> SecurityError {
        SecurityError::new(
            SecurityClass::UserNotFound(Some(identifier.to_owned())),
            format!("User \"{identifier}\" not found."),
        )
    }
}

impl UserProviderInterface for ArrayUserProvider {
    /// `refreshUser($user)`: a new user of the stored user's class, with
    /// its identifier, password, roles and `isEnabled()`.
    fn refresh_user(&self, user: &UserRef) -> Result<UserRef, SecurityError> {
        let identifier = user.get_user_identifier();
        let stored = Self::get_user(&identifier).ok_or_else(|| Self::not_found(&identifier))?;
        let object = &*stored as &dyn PhpObject;
        let password = stored
            .as_password_authenticated()
            .and_then(PasswordAuthenticatedUserInterface::get_password);
        let identifier = stored.get_user_identifier();
        if let Some(stored) = object.downcast_ref::<UserWithoutEquatable>() {
            return Ok(Arc::new(UserWithoutEquatable::new(
                Some(&identifier),
                password.as_deref(),
                stored.get_roles(),
                stored.enabled,
            )?));
        }
        let enabled = object
            .downcast_ref::<InMemoryUser>()
            .is_none_or(InMemoryUser::is_enabled);
        Ok(Arc::new(InMemoryUser::new(
            Some(&identifier),
            password.as_deref(),
            stored.get_roles(),
            enabled,
        )?))
    }

    /// `supportsClass($class)`.
    fn supports_class(&self, class: &str) -> bool {
        class == IN_MEMORY_USER || class == USER_WITHOUT_EQUATABLE
    }

    /// `loadUserByIdentifier($identifier)`.
    fn load_user_by_identifier(&self, identifier: &str) -> Result<UserRef, SecurityError> {
        Self::get_user(identifier).ok_or_else(|| Self::not_found(identifier))
    }

    fn class(&self) -> &'static str {
        ARRAY_USER_PROVIDER
    }
}

/// `new JsonResponse($data)`.
fn json(data: PhpArray) -> Result<ControllerResult, Throwable> {
    let response = JsonResponse::new(Value::Array(data), 200, Vec::<(&str, &str)>::new(), false)
        .map(Response::from)
        .map_err(|e| Arc::new(e) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// A string property's value.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `class ForceLoginController`.
#[derive(Debug)]
struct ForceLoginController {
    security: Arc<Security>,
    /// `$authenticator` and `$firewallName`.
    state: Mutex<(String, Option<String>)>,
}

impl PhpObject for ForceLoginController {
    fn class(&self) -> &'static str {
        FORCE_LOGIN_CONTROLLER
    }

    fn properties(&self) -> PhpArray {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        php_array![
            "authenticator" => state.0.as_str(),
            "firewallName" => state.1.as_deref().map_or(Value::Null, Value::from),
        ]
    }

    fn set_property(&self, name: &[u8], value: Value) -> Option<Result<(), Thrown>> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        match name {
            b"authenticator" => state.0 = text(&value),
            b"firewallName" => state.1 = (!value.is_null()).then(|| text(&value)),
            _ => return None,
        }
        Some(Ok(()))
    }
}

/// `class LogoutController`.
#[derive(Debug)]
struct LogoutController {
    security: Arc<Security>,
    /// `$checkCsrf`.
    check_csrf: Mutex<bool>,
}

impl PhpObject for LogoutController {
    fn class(&self) -> &'static str {
        LOGOUT_CONTROLLER
    }

    fn properties(&self) -> PhpArray {
        php_array!["checkCsrf" => *self.check_csrf.lock().unwrap_or_else(PoisonError::into_inner)]
    }

    fn set_property(&self, name: &[u8], value: Value) -> Option<Result<(), Thrown>> {
        if name != b"checkCsrf" {
            return None;
        }
        *self
            .check_csrf
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = value.is_truthy();
        Some(Ok(()))
    }
}

/// `class LoggedInController`.
#[derive(Debug)]
struct LoggedInController;

impl PhpObject for LoggedInController {
    fn class(&self) -> &'static str {
        LOGGED_IN_CONTROLLER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The controller `$this` is.
fn this<T: PhpObject>(this: &Value) -> Result<&T, Throwable> {
    this.as_object()
        .and_then(|o| o.downcast_ref::<T>())
        .ok_or_else(|| PhpException::new(PhpClass::Error, "Not the controller.").throwable())
}

/// A public method of a controller class, with its parameters.
fn method(
    class: &str,
    name: &str,
    parameters: Vec<Parameter>,
    body: impl Fn(&Value, &[Value]) -> Result<ControllerResult, Throwable> + Send + Sync + 'static,
) -> Method {
    let full = format!("{class}::{name}");
    let message = format!("Non-static method {full}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&full)
    .with_parameters(parameters);
    Method::new(name, unbound).with_this(move |this, arguments| body(this, arguments))
}

/// `UserInterface $user`.
fn user_parameter() -> Vec<Parameter> {
    vec![Parameter::new("user").typed(USER_INTERFACE)]
}

/// The program the controllers are.
pub fn program() -> Program {
    // `welcome()`: logs `chalasr` in with the controller's authenticator
    // and firewall.
    let welcome = method(FORCE_LOGIN_CONTROLLER, "welcome", Vec::new(), |value, _| {
        let controller = this::<ForceLoginController>(value)?;
        let (authenticator, firewall) = controller
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let user: UserRef = Arc::new(
            InMemoryUser::new(
                Some("chalasr"),
                Some("the-password"),
                vec!["ROLE_FOO".to_owned()],
                true,
            )
            .map_err(|e| Arc::new(e) as Throwable)?,
        );
        controller.security.login(
            &user,
            Some(&authenticator),
            firewall.as_deref(),
            Vec::new(),
            PhpArray::new(),
        )?;
        let identifier = controller.security.get_user()?.map_or_else(
            || {
                Err(PhpException::new(
                    PhpClass::Error,
                    "Call to a member function getUserIdentifier() on null",
                )
                .throwable())
            },
            |user| Ok(user.get_user_identifier()),
        )?;
        json(php_array!["message" => format!("Welcome @{identifier}!")])
    });
    // `logout(UserInterface $user)`.
    let logout = method(LOGOUT_CONTROLLER, "logout", user_parameter(), |value, _| {
        let controller = this::<LogoutController>(value)?;
        let check_csrf = *controller
            .check_csrf
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        controller.security.logout(check_csrf)?;
        json(php_array!["message" => "Logout successful"])
    });
    // `__invoke(UserInterface $user)`.
    let invoke = method(
        LOGGED_IN_CONTROLLER,
        "__invoke",
        user_parameter(),
        |_, arguments| {
            let user = arguments
                .first()
                .and_then(user_of)
                .map_or_default(|user| user.get_user_identifier());
            json(php_array!["message" => format!("Welcome back @{user}")])
        },
    );
    // `indexAction()`: `new Response('admin')`.
    let index = method(ADMIN_CONTROLLER, "indexAction", Vec::new(), |_, _| {
        let response = Response::new(Some("admin"), 200, ResponseHeaderBag::empty())
            .map_err(|e| Arc::new(e) as Throwable)?;
        Ok(ControllerResult::Response(Handle::new(response)))
    });
    let mut classes = ClassRegistry::new();
    for declared in [
        Class::new(FORCE_LOGIN_CONTROLLER).with_method(welcome),
        Class::new(LOGOUT_CONTROLLER).with_method(logout),
        Class::new(LOGGED_IN_CONTROLLER).with_method(invoke),
        Class::new(ADMIN_CONTROLLER).with_method(index),
    ] {
        if let Err(error) = classes.declare_class(declared) {
            panic!("SecurityTest: {error:?}");
        }
    }
    Program::new(classes, Registry::default())
}

/// The `Security` helper argument of a controller's constructor.
fn security_argument(class: &str, arguments: &PhpArray) -> Result<Arc<Security>, DiError> {
    let given = arguments
        .get(&Key::Int(0))
        .or_else(|| arguments.get(&Key::from("security")))
        .cloned()
        .unwrap_or(Value::Null);
    ServiceObject::<Security>::of(&given).ok_or_else(|| {
        DiError::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{class}::__construct(): Argument #1 ($security) must be of type Symfony\\Bundle\\SecurityBundle\\Security, {} given",
                given.debug_type()
            ),
        )
    })
}

/// The methods of `ArrayUserProvider` that the test calls.
const ARRAY_USER_PROVIDER_METHODS: &[php2rs_rustfony_security_bundle::services::object::Method<
    dyn UserProviderInterface,
>] = &[
    ("addUser", ArrayUserProvider::add_user),
    ("setUser", ArrayUserProvider::set_user),
];

/// Declares the constructors of the classes' services.
pub fn register_services(registry: &mut Classes2) {
    registry.add_implementation(
        ClassMetadata::class(FORCE_LOGIN_CONTROLLER).with_constructor(|arguments| {
            let security = security_argument(FORCE_LOGIN_CONTROLLER, arguments)?;
            Ok(Value::Object(Arc::new(ForceLoginController {
                security,
                state: Mutex::new(("form_login".to_owned(), None)),
            })))
        }),
    );
    registry.add_implementation(ClassMetadata::class(LOGOUT_CONTROLLER).with_constructor(
        |arguments| {
            let security = security_argument(LOGOUT_CONTROLLER, arguments)?;
            Ok(Value::Object(Arc::new(LogoutController {
                security,
                check_csrf: Mutex::new(false),
            })))
        },
    ));
    registry.add_implementation(ClassMetadata::class(LOGGED_IN_CONTROLLER).with_constructor(
        // No constructor: PHP drops the `@security.helper` argument.
        |_| Ok(Value::Object(Arc::new(LoggedInController))),
    ));
    registry.add_implementation(
        ClassMetadata::class(ARRAY_USER_PROVIDER).with_constructor(|_| {
            register();
            let provider: Arc<dyn UserProviderInterface> = Arc::new(ArrayUserProvider);
            Ok(ServiceObject::with_methods(
                ARRAY_USER_PROVIDER,
                &[USER_PROVIDER_INTERFACE],
                provider,
                ARRAY_USER_PROVIDER_METHODS,
            ))
        }),
    );
}
