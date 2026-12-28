//! `RememberMeBundle` (`Tests/Functional/Bundle/RememberMeBundle`): the
//! `ProfileController` and `StatelessController` the `RememberMe` test
//! case routes to, the
//! `StaticTokenProvider` of its persistent configs and the
//! `UserChangingUserProvider` of its `clear_on_change` configs.
//!
//! Upstream: symfony/security-bundle Tests/Functional/Bundle/RememberMeBundle/RememberMeBundle.php Tests/Functional/Bundle/RememberMeBundle/Controller/ProfileController.php Tests/Functional/Bundle/RememberMeBundle/Controller/StatelessController.php Tests/Functional/Bundle/RememberMeBundle/Security/StaticTokenProvider.php Tests/Functional/Bundle/RememberMeBundle/Security/UserChangingUserProvider.php

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::datetime::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Handle, Key, PhpObject, Value};
use php2rs_rustfony_security_bundle::services::object::ServiceObject;
use php2rs_rustfony_security_bundle::services::user_provider_of;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as Classes};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::program::Program;
use symfony_security_core::authentication::remember_me::{
    PersistentToken, PersistentTokenRef, TokenProviderInterface,
};
use symfony_security_core::exception::{Class as SecurityClass, Error as SecurityError};
use symfony_security_core::user::in_memory_user::InMemoryUser;
use symfony_security_core::user::user_interface::{UserInterface as _, UserRef, user_of};
use symfony_security_core::user::user_provider_interface::UserProviderInterface;

/// The bundle's class, under the test bundles' namespace.
pub const BUNDLE: &str = "RememberMeBundle\\RememberMeBundle";

/// `ProfileController::class`.
const PROFILE_CONTROLLER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\RememberMeBundle\\Controller\\ProfileController";

/// `StatelessController::class`.
const STATELESS_CONTROLLER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\RememberMeBundle\\Controller\\StatelessController";

/// `StaticTokenProvider::class`.
const STATIC_TOKEN_PROVIDER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\RememberMeBundle\\Security\\StaticTokenProvider";

/// `UserChangingUserProvider::class`.
const USER_CHANGING_USER_PROVIDER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\Bundle\\RememberMeBundle\\Security\\UserChangingUserProvider";

/// `UserInterface::class`.
const USER_INTERFACE: &str = "Symfony\\Component\\Security\\Core\\User\\UserInterface";

thread_local! {
    /// `UserChangingUserProvider::$changePassword`: the test's (its
    /// kernel runs on the test's thread).
    static CHANGE_PASSWORD: Cell<bool> = const { Cell::new(false) };
}

/// `UserChangingUserProvider::$changePassword = $change`.
pub fn set_change_password(change: bool) {
    CHANGE_PASSWORD.set(change);
}

/// The program `ProfileController` and `StatelessController` are:
/// `__invoke(UserInterface $user)` answers the user's identifier, and
/// `__invoke()` answers `stateless`.
pub fn program() -> Program {
    let name = format!("{PROFILE_CONTROLLER}::__invoke");
    let message = format!("Non-static method {name}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&name)
    .with_parameters([Parameter::new("user").typed(USER_INTERFACE)]);
    let invoke = Method::new("__invoke", unbound).with_this(|_, arguments| {
        let user = arguments
            .first()
            .and_then(user_of)
            .map_or_default(|user| user.get_user_identifier());
        let response = Response::new(Some(user.as_str()), 200, ResponseHeaderBag::empty())
            .map_err(|e| Arc::new(e) as Throwable)?;
        Ok(ControllerResult::Response(Handle::new(response)))
    });
    let mut classes = ClassRegistry::new();
    let stateless = Method::new(
        "__invoke",
        Controller::new(|_| {
            let message = format!(
                "Non-static method {STATELESS_CONTROLLER}::__invoke() cannot be called statically"
            );
            Err(PhpException::new(PhpClass::Error, message).throwable())
        })
        .with_name(format!("{STATELESS_CONTROLLER}::__invoke")),
    )
    .with_this(|_, _| {
        let response = Response::new(Some("stateless"), 200, ResponseHeaderBag::empty())
            .map_err(|e| Arc::new(e) as Throwable)?;
        Ok(ControllerResult::Response(Handle::new(response)))
    });
    for (class, method) in [
        (PROFILE_CONTROLLER, invoke),
        (STATELESS_CONTROLLER, stateless),
    ] {
        if let Err(error) = classes.declare_class(Class::new(class).with_method(method)) {
            panic!("{class}: {error:?}");
        }
    }
    Program::new(classes, Registry::default())
}

/// `StaticTokenProvider::$db`: one for the process, as upstream's static
/// property. The tests of one process share it; their series are random.
/// (Upstream empties it when the kernel class changes, which it does not
/// in these tests.)
static DB: LazyLock<Mutex<HashMap<String, PersistentTokenRef>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// `class StaticTokenProvider implements TokenProviderInterface`.
struct StaticTokenProvider;

impl TokenProviderInterface for StaticTokenProvider {
    fn load_token_by_series(&self, series: &str) -> Result<PersistentTokenRef, SecurityError> {
        DB.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(series)
            .cloned()
            .ok_or_else(|| SecurityError::new(SecurityClass::TokenNotFound, ""))
    }

    fn delete_token_by_series(&self, series: &str) -> Result<(), SecurityError> {
        DB.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(series);
        Ok(())
    }

    /// The token's `tokenValue` and `lastUsed`, set by reflection
    /// upstream: a token with the new values here.
    fn update_token(
        &self,
        series: &str,
        token_value: &str,
        last_used: &DateTimeImmutable,
    ) -> Result<(), SecurityError> {
        let token = self.load_token_by_series(series)?;
        let token = PersistentToken::new(
            token.get_user_identifier(),
            token.get_series(),
            token_value,
            last_used,
        )?;
        DB.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(series.to_owned(), Arc::new(token));
        Ok(())
    }

    fn create_new_token(&self, token: PersistentTokenRef) -> Result<(), SecurityError> {
        DB.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(token.get_series().to_owned(), token);
        Ok(())
    }
}

/// `class UserChangingUserProvider implements UserProviderInterface`.
struct UserChangingUserProvider {
    inner: Arc<dyn UserProviderInterface>,
}

impl UserChangingUserProvider {
    /// `changeUser($user)`: with `$changePassword`, the user's password
    /// becomes `changed!` (a new user here: upstream changes the
    /// provider's fresh copy).
    fn change_user(user: UserRef) -> Result<UserRef, SecurityError> {
        if !CHANGE_PASSWORD.get() {
            return Ok(user);
        }
        let Some(in_memory) = (&*user as &dyn PhpObject).downcast_ref::<InMemoryUser>() else {
            return Ok(user);
        };
        Ok(Arc::new(InMemoryUser::new(
            Some(&in_memory.get_user_identifier()),
            Some("changed!"),
            in_memory.get_roles(),
            in_memory.is_enabled(),
        )?))
    }
}

impl UserProviderInterface for UserChangingUserProvider {
    fn refresh_user(&self, user: &UserRef) -> Result<UserRef, SecurityError> {
        Self::change_user(self.inner.refresh_user(user)?)
    }

    fn supports_class(&self, class: &str) -> bool {
        self.inner.supports_class(class)
    }

    fn load_user_by_identifier(&self, identifier: &str) -> Result<UserRef, SecurityError> {
        Self::change_user(self.inner.load_user_by_identifier(identifier)?)
    }
}

/// Declares the constructors of the bundle's services.
pub fn register_services(registry: &mut Classes) {
    registry.add_implementation(ClassMetadata::class(STATIC_TOKEN_PROVIDER).with_constructor(
        |_| {
            let provider: Arc<dyn TokenProviderInterface> = Arc::new(StaticTokenProvider);
            Ok(ServiceObject::value(
                STATIC_TOKEN_PROVIDER,
                &["Symfony\\Component\\Security\\Core\\Authentication\\RememberMe\\TokenProviderInterface"],
                provider,
            ))
        },
    ));
    registry.add_implementation(
        ClassMetadata::class(USER_CHANGING_USER_PROVIDER).with_constructor(|arguments| {
            let inner = arguments
                .get(&Key::Int(0))
                .or_else(|| arguments.get(&Key::from("inner")))
                .cloned()
                .unwrap_or(Value::Null);
            let inner = user_provider_of(&inner).ok_or_else(|| {
                symfony_dependency_injection::exception::Error::new(
                    symfony_dependency_injection::exception::ErrorKind::Other("TypeError".to_owned()),
                    format!(
                        "{USER_CHANGING_USER_PROVIDER}::__construct(): Argument #1 ($inner) must be of type Symfony\\Component\\Security\\Core\\User\\InMemoryUserProvider, {} given",
                        inner.debug_type()
                    ),
                )
            })?;
            let provider: Arc<dyn UserProviderInterface> =
                Arc::new(UserChangingUserProvider { inner });
            Ok(ServiceObject::value(
                USER_CHANGING_USER_PROVIDER,
                &["Symfony\\Component\\Security\\Core\\User\\UserProviderInterface"],
                provider,
            ))
        }),
    );
}
