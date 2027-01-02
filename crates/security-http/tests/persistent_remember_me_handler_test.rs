//! Port of `Tests/RememberMe/PersistentRememberMeHandlerTest.php`.
//!
//! Upstream: symfony/security-http Tests/RememberMe/PersistentRememberMeHandlerTest.php

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::datetime::{
    DateTimeImmutable, date_default_timezone_get, date_default_timezone_set,
};
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpObject, Value, base64};
use php2rs_rustfony_security_http::remember_me::persistent_remember_me_handler::PropertyAccessorRef;
use php2rs_rustfony_security_http::remember_me::{
    PersistentRememberMeHandler, RememberMeDetails, RememberMeHandlerInterface, RememberMeOptions,
};
use rstest::{fixture, rstest};
use sha2::{Digest, Sha256};
use symfony_cache::array_adapter::ArrayAdapter;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_property_access::exception::Error as PropertyError;
use symfony_property_access::{PathArg, PropertyAccessorInterface};
use symfony_security_core::Error;
use symfony_security_core::authentication::remember_me::{
    CacheTokenVerifier, InMemoryTokenProvider, PersistentToken, PersistentTokenInterface,
    PersistentTokenRef, TokenProviderInterface, TokenVerifierInterface,
};
use symfony_security_core::exception::Class;
use symfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;
use symfony_security_core::user::user_provider_interface::UserProviderInterface;
use symfony_security_core::user::{InMemoryUser, UserInterface, UserRef};

use crate::common::remember_me_cookie;

/// `setUp()`.
struct Setup {
    token_provider: Arc<InMemoryTokenProvider>,
    user_provider: Arc<InMemoryUserProvider>,
    request_stack: RequestStack,
    request: RequestHandle,
    password: Arc<Mutex<String>>,
    email: Arc<Mutex<String>>,
}

#[fixture]
fn setup() -> Setup {
    let user_provider = Arc::new(InMemoryUserProvider::new(&PhpArray::new()).unwrap());
    user_provider.create_user(&user("wouter", None)).unwrap();
    let request_stack = RequestStack::new([]);
    let request = Handle::new(Request::create("/login").unwrap());
    request_stack.push(request.clone());
    Setup {
        token_provider: Arc::new(InMemoryTokenProvider::new()),
        user_provider,
        request_stack,
        request,
        password: Arc::new(Mutex::new("p4ssw0rd".to_owned())),
        email: Arc::new(Mutex::new("wouter@example.com".to_owned())),
    }
}

fn user(identifier: &str, password: Option<&str>) -> UserRef {
    Arc::new(InMemoryUser::new(Some(identifier), password, Vec::new(), true).unwrap())
}

/// `new \DateTimeImmutable($offset seconds)`.
fn date(offset: i64) -> DateTimeImmutable {
    let now = DateTimeImmutable::now(date_default_timezone_get());
    DateTimeImmutable::from_timestamp(now.timestamp() + offset, 0, date_default_timezone_get())
}

/// `createPersistentToken()`.
fn create_persistent_token(
    user_identifier: &str,
    series: &str,
    token_value: &str,
    last_used: &DateTimeImmutable,
) -> PersistentTokenRef {
    Arc::new(PersistentToken::new(user_identifier, series, token_value, last_used).unwrap())
}

/// `$this->createMock(TokenProviderInterface::class)`: `loadTokenBySeries()`
/// answers from its map; the calls are recorded.
#[derive(Default)]
struct MockTokenProvider {
    tokens: HashMap<String, PersistentTokenRef>,
    loaded: Mutex<Vec<String>>,
    created: Mutex<Vec<PersistentTokenRef>>,
    deleted: Mutex<Vec<String>>,
    updated: Mutex<Vec<String>>,
}

impl MockTokenProvider {
    fn returning(token: PersistentTokenRef) -> Arc<Self> {
        Arc::new(Self {
            tokens: HashMap::from([(token.get_series().to_owned(), token)]),
            ..Self::default()
        })
    }
}

impl TokenProviderInterface for MockTokenProvider {
    fn load_token_by_series(&self, series: &str) -> Result<PersistentTokenRef, Error> {
        self.loaded.lock().unwrap().push(series.to_owned());
        self.tokens
            .get(series)
            .cloned()
            .ok_or_else(|| Error::new(Class::TokenNotFound, "No token found."))
    }

    fn delete_token_by_series(&self, series: &str) -> Result<(), Error> {
        self.deleted.lock().unwrap().push(series.to_owned());
        Ok(())
    }

    fn update_token(
        &self,
        series: &str,
        _token_value: &str,
        _last_used: &DateTimeImmutable,
    ) -> Result<(), Error> {
        self.updated.lock().unwrap().push(series.to_owned());
        Ok(())
    }

    fn create_new_token(&self, token: PersistentTokenRef) -> Result<(), Error> {
        self.created.lock().unwrap().push(token);
        Ok(())
    }
}

/// `$this->createMock(TokenVerifierInterface::class)`: `verifyToken()`
/// answers `true` and records its token value.
#[derive(Default)]
struct MockTokenVerifier {
    verified: Mutex<Vec<(String, String)>>,
}

impl TokenVerifierInterface for MockTokenVerifier {
    fn verify_token(
        &self,
        token: &dyn PersistentTokenInterface,
        token_value: &str,
    ) -> Result<bool, Error> {
        self.verified
            .lock()
            .unwrap()
            .push((token.get_series().to_owned(), token_value.to_owned()));
        Ok(true)
    }

    fn update_existing_token(
        &self,
        _token: &dyn PersistentTokenInterface,
        _token_value: &str,
        _last_used: &DateTimeImmutable,
    ) -> Result<(), Error> {
        Ok(())
    }
}

/// A user provider whose `loadUserByIdentifier()` builds a new user.
struct CallbackUserProvider(Box<dyn Fn(&str) -> UserRef + Send + Sync>);

impl UserProviderInterface for CallbackUserProvider {
    fn refresh_user(&self, user: &UserRef) -> Result<UserRef, Error> {
        Ok(Arc::clone(user))
    }

    fn supports_class(&self, _class: &str) -> bool {
        true
    }

    fn load_user_by_identifier(&self, identifier: &str) -> Result<UserRef, Error> {
        Ok((self.0)(identifier))
    }
}

/// `final class PasswordlessUser implements UserInterface`.
#[derive(Debug)]
struct PasswordlessUser {
    identifier: String,
    email: String,
}

impl PasswordlessUser {
    fn shared(identifier: &str, email: &str) -> UserRef {
        Arc::new(Self {
            identifier: identifier.to_owned(),
            email: email.to_owned(),
        })
    }
}

impl PhpObject for PasswordlessUser {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Security\\Http\\Tests\\Fixtures\\PasswordlessUser"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        [
            "getEmail",
            "getRoles",
            "getUserIdentifier",
            "eraseCredentials",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "getemail" => Some(Ok(Value::from(self.email.as_str()))),
            "getuseridentifier" => Some(Ok(Value::from(self.identifier.as_str()))),
            _ => None,
        }
    }
}

impl UserInterface for PasswordlessUser {
    fn get_roles(&self) -> Vec<String> {
        vec!["ROLE_USER".to_owned()]
    }

    fn get_user_identifier(&self) -> String {
        self.identifier.clone()
    }
}

/// `$this->createStub(PropertyAccessorInterface::class)` of
/// `testConsumeRememberMeCookieRejectsABoundTokenWhenThePropertyBecomesUnreadable`.
struct StubPropertyAccessor {
    is_readable: Arc<AtomicBool>,
    password: Arc<Mutex<String>>,
}

impl PropertyAccessorInterface for StubPropertyAccessor {
    fn set_value(&self, _: &mut Value, _: PathArg<'_>, _: Value) -> Result<(), PropertyError> {
        Ok(())
    }

    fn get_value(&self, _: &Value, _: PathArg<'_>) -> Result<Value, PropertyError> {
        Ok(Value::from(self.password.lock().unwrap().as_str()))
    }

    fn is_writable(&self, _: &Value, _: PathArg<'_>) -> Result<bool, PropertyError> {
        Ok(false)
    }

    fn is_readable(&self, _: &Value, _: PathArg<'_>) -> Result<bool, PropertyError> {
        Ok(self.is_readable.load(Ordering::SeqCst))
    }
}

impl Setup {
    /// `new PersistentRememberMeHandler($tokenProvider, $this->userProvider,
    /// $this->requestStack, [])`.
    fn handler_with(
        &self,
        token_provider: Arc<dyn TokenProviderInterface>,
    ) -> PersistentRememberMeHandler {
        PersistentRememberMeHandler::new(
            token_provider,
            self.user_provider.clone(),
            self.request_stack.clone(),
            RememberMeOptions::default(),
            None,
            None,
            None,
            None,
            None,
        )
    }

    /// `createHandler()`.
    fn create_handler(
        &self,
        signature_properties: Option<&[&str]>,
        user_provider: Arc<dyn UserProviderInterface>,
        token_verifier: Option<Arc<dyn TokenVerifierInterface>>,
        property_accessor: Option<PropertyAccessorRef>,
    ) -> PersistentRememberMeHandler {
        PersistentRememberMeHandler::new(
            self.token_provider.clone(),
            user_provider,
            self.request_stack.clone(),
            RememberMeOptions::default(),
            None,
            token_verifier,
            signature_properties.map(|p| p.iter().map(|&p| p.to_owned()).collect()),
            property_accessor,
            None,
        )
    }

    /// `createHandler(null, $userProvider, $tokenVerifier, null, $realm)`.
    fn create_realm_handler(
        &self,
        user_provider: Arc<dyn UserProviderInterface>,
        token_verifier: Option<Arc<dyn TokenVerifierInterface>>,
        realm: &str,
    ) -> PersistentRememberMeHandler {
        PersistentRememberMeHandler::new(
            self.token_provider.clone(),
            user_provider,
            self.request_stack.clone(),
            RememberMeOptions::default(),
            None,
            token_verifier,
            None,
            None,
            Some(realm.to_owned()),
        )
    }

    /// `createSignedHandler()`.
    fn create_signed_handler(
        &self,
        token_verifier: Option<Arc<dyn TokenVerifierInterface>>,
    ) -> PersistentRememberMeHandler {
        self.create_handler(
            Some(&["password"]),
            self.create_changing_user_provider(),
            token_verifier,
            None,
        )
    }

    /// `createChangingUserProvider()`: users with the current password.
    fn create_changing_user_provider(&self) -> Arc<dyn UserProviderInterface> {
        let password = self.password.clone();
        Arc::new(CallbackUserProvider(Box::new(move |identifier| {
            user(identifier, Some(&password.lock().unwrap()))
        })))
    }

    /// `createPasswordlessUserProvider()`: users with the current email.
    fn create_passwordless_user_provider(&self) -> Arc<dyn UserProviderInterface> {
        let email = self.email.clone();
        Arc::new(CallbackUserProvider(Box::new(move |identifier| {
            PasswordlessUser::shared(identifier, &email.lock().unwrap())
        })))
    }

    fn set_password(&self, password: &str) {
        password.clone_into(&mut self.password.lock().unwrap());
    }

    fn password_user(&self) -> UserRef {
        user("wouter", Some(&self.password.lock().unwrap()))
    }

    /// `readCookieValue()`: the series and the token value.
    fn read_cookie_value(&self) -> (String, String) {
        let cookie = remember_me_cookie(&self.request).expect("the cookie attribute");
        let value = cookie.value().unwrap().to_string_lossy().into_owned();
        let value = value.splitn(4, ':').nth(3).unwrap().to_owned();
        let (series, token_value) = value.split_once(':').unwrap();
        (series.to_owned(), token_value.to_owned())
    }

    fn stored_token_value(&self, series: &str) -> String {
        self.token_provider
            .load_token_by_series(series)
            .unwrap()
            .get_token_value()
            .to_owned()
    }
}

fn assert_authentication_error(e: &Error, message: &str) {
    assert!(e.is_a("AuthenticationException"), "{e:?}");
    assert_eq!(message, e.message);
}

#[rstest]
fn testCreateRememberMeCookie(setup: Setup) {
    let token_provider = Arc::new(MockTokenProvider::default());

    setup
        .handler_with(token_provider.clone())
        .create_remember_me_cookie(&user("wouter", None))
        .unwrap();

    let created = token_provider.created.lock().unwrap();
    assert_eq!(1, created.len());
    assert_eq!("wouter", created[0].get_user_identifier());
}

#[rstest]
fn testClearRememberMeCookie(setup: Setup) {
    let token_provider = Arc::new(MockTokenProvider::default());

    setup.request.with_mut(|r| {
        r.cookies_mut()
            .set(
                "REMEMBERME",
                Value::from(RememberMeDetails::new("wouter", 0, "series1:tokenvalue").to_string()),
            )
            .unwrap();
    });

    setup
        .handler_with(token_provider.clone())
        .clear_remember_me_cookie()
        .unwrap();

    assert_eq!(
        vec!["series1".to_owned()],
        *token_provider.deleted.lock().unwrap()
    );

    let cookie = remember_me_cookie(&setup.request).expect("the cookie attribute");
    assert_eq!(None, cookie.value());
}

#[rstest]
fn testClearRememberMeCookieMalformedCookie(setup: Setup) {
    let token_provider = Arc::new(MockTokenProvider::default());

    setup.request.with_mut(|r| {
        r.cookies_mut()
            .set("REMEMBERME", Value::from("malformed"))
            .unwrap();
    });

    setup
        .handler_with(token_provider.clone())
        .clear_remember_me_cookie()
        .unwrap();

    assert_eq!(0, token_provider.deleted.lock().unwrap().len());

    let cookie = remember_me_cookie(&setup.request).expect("the cookie attribute");
    assert_eq!(None, cookie.value());
}

#[rstest]
fn testConsumeRememberMeCookieValid(setup: Setup) {
    let last_used = date(-600);
    let persistent_token = create_persistent_token("wouter", "series1", "tokenvalue", &last_used);

    let token_provider = MockTokenProvider::returning(persistent_token);

    let remember_me_details = RememberMeDetails::new("wouter", 360, "series1:tokenvalue");
    setup
        .handler_with(token_provider.clone())
        .consume_remember_me_cookie(&remember_me_details)
        .unwrap();

    assert_eq!(
        vec!["series1".to_owned()],
        *token_provider.updated.lock().unwrap()
    );

    // assert that the cookie has been updated with a new base64 encoded
    // token value
    let cookie = remember_me_cookie(&setup.request).expect("the cookie attribute");
    let remember = remember_me_details.to_string();
    let remember_parts: Vec<&str> = remember.splitn(4, ':').collect();
    let value = cookie.value().unwrap().to_string_lossy().into_owned();
    let cookie_parts: Vec<&str> = value.splitn(4, ':').collect();

    assert_eq!("", cookie_parts[0]); // class
    assert_eq!(remember_parts[1], cookie_parts[1]); // identifier
    let expire: i64 = cookie_parts[2].parse().unwrap();
    assert!((last_used.timestamp() + 31_536_000 - expire).abs() <= 2); // expire
    assert_ne!(remember_parts[3], cookie_parts[3]); // value
    assert_eq!(
        remember_parts[3].split(':').next(),
        cookie_parts[3].split(':').next()
    ); // series
}

#[rstest]
fn testConsumeRememberMeCookieInvalidOwner(setup: Setup) {
    let persistent_token = create_persistent_token("wouter", "series1", "tokenvalue", &date(-600));

    let token_provider = MockTokenProvider::returning(persistent_token);

    let remember_me_details = RememberMeDetails::new("jeremy", 360, "series1:tokenvalue");

    let e = setup
        .handler_with(token_provider.clone())
        .consume_remember_me_cookie(&remember_me_details)
        .unwrap_err();
    assert_eq!(
        vec!["series1".to_owned()],
        *token_provider.loaded.lock().unwrap()
    );
    assert_authentication_error(&e, "The cookie's hash is invalid.");
}

#[rstest]
fn testConsumeRememberMeCookieInvalidValue(setup: Setup) {
    let persistent_token = create_persistent_token("wouter", "series1", "tokenvalue", &date(-600));

    setup
        .token_provider
        .create_new_token(persistent_token)
        .unwrap();

    let remember_me_details =
        RememberMeDetails::new("wouter", 360, "series1:tokenvalue:somethingelse");

    let e = setup
        .handler_with(setup.token_provider.clone())
        .consume_remember_me_cookie(&remember_me_details)
        .unwrap_err();
    assert_authentication_error(
        &e,
        "This token was already used. The account is possibly compromised.",
    );
}

#[rstest]
fn testConsumeRememberMeCookieValidByValidatorWithoutUpdate(setup: Setup) {
    let verifier = Arc::new(MockTokenVerifier::default());
    let handler = PersistentRememberMeHandler::new(
        setup.token_provider.clone(),
        setup.user_provider.clone(),
        setup.request_stack.clone(),
        RememberMeOptions::default(),
        None,
        Some(verifier.clone()),
        None,
        None,
        None,
    );

    let persistent_token = create_persistent_token("wouter", "series1", "tokenvalue", &date(30));

    setup
        .token_provider
        .create_new_token(persistent_token)
        .unwrap();

    let remember_me_details = RememberMeDetails::new("wouter", 360, "series1:oldTokenValue");
    handler
        .consume_remember_me_cookie(&remember_me_details)
        .unwrap();

    assert_eq!(
        vec![("series1".to_owned(), "oldTokenValue".to_owned())],
        *verifier.verified.lock().unwrap()
    );
    assert!(remember_me_cookie(&setup.request).is_none());
}

#[rstest]
fn testConsumeRememberMeCookieInvalidToken(setup: Setup) {
    let persistent_token = create_persistent_token("wouter", "series1", "tokenvalue1", &date(-600));

    let token_provider = MockTokenProvider::returning(persistent_token);

    let e = setup
        .handler_with(token_provider.clone())
        .consume_remember_me_cookie(&RememberMeDetails::new("wouter", 360, "series1:tokenvalue"))
        .unwrap_err();

    assert_eq!(0, token_provider.updated.lock().unwrap().len());
    assert!(e.is_a("CookieTheftException"));
}

#[rstest]
fn testConsumeRememberMeCookieExpired(setup: Setup) {
    let persistent_token = create_persistent_token(
        "wouter",
        "series1",
        "tokenvalue",
        &DateTimeImmutable::from_timestamp(
            php2rs_compatibility_tools::value::clock::time() - (31_536_000 + 1),
            0,
            php2rs_compatibility_tools::value::datetime::TimeZone::Utc,
        ),
    );

    let token_provider = MockTokenProvider::returning(persistent_token);

    let e = setup
        .handler_with(token_provider.clone())
        .consume_remember_me_cookie(&RememberMeDetails::new("wouter", 360, "series1:tokenvalue"))
        .unwrap_err();

    assert_eq!(0, token_provider.updated.lock().unwrap().len());
    assert_authentication_error(&e, "The cookie has expired.");
}

#[rstest]
fn testBase64EncodedTokens(setup: Setup) {
    let persistent_token = create_persistent_token("wouter", "series1", "tokenvalue", &date(-600));

    let token_provider = MockTokenProvider::returning(persistent_token);

    let remember_me_details = RememberMeDetails::new("wouter", 360, "series1:tokenvalue");
    let cookie = remember_me_details.to_string();
    let mut cookie_data: Vec<&str> = cookie.split(':').collect();
    cookie_data[0] = "";
    let remember_me_details = RememberMeDetails::from_raw_cookie(
        &php2rs_compatibility_tools::value::base64::encode(cookie_data.join(":").as_bytes()),
    )
    .unwrap();
    setup
        .handler_with(token_provider.clone())
        .consume_remember_me_cookie(&remember_me_details)
        .unwrap();

    assert_eq!(
        vec!["series1".to_owned()],
        *token_provider.updated.lock().unwrap()
    );
}

#[rstest]
fn testBase64EncodedTokensLegacyFormat(setup: Setup) {
    let persistent_token = create_persistent_token("wouter", "series1", "tokenvalue", &date(-600));

    let token_provider = MockTokenProvider::returning(persistent_token);

    let remember_me_details = RememberMeDetails::new("wouter", 360, "series1:tokenvalue");
    let class = "Symfony\\Component\\Security\\Core\\User\\InMemoryUser".replace('\\', ".");
    let remember_me_details =
        RememberMeDetails::from_raw_cookie(&php2rs_compatibility_tools::value::base64::encode(
            format!("{class}{remember_me_details}").as_bytes(),
        ))
        .unwrap();
    setup
        .handler_with(token_provider.clone())
        .consume_remember_me_cookie(&remember_me_details)
        .unwrap();

    assert_eq!(
        vec!["series1".to_owned()],
        *token_provider.updated.lock().unwrap()
    );
}

#[rstest]
fn testCreateRememberMeCookieBindsThePasswordByDefault(setup: Setup) {
    let handler = setup.create_handler(None, setup.create_changing_user_provider(), None, None);
    handler
        .create_remember_me_cookie(&setup.password_user())
        .unwrap();

    let (series, token_value) = setup.read_cookie_value();

    // the cookie carries the stored value, so that a version that does
    // not bind properties accepts it
    assert!(token_value.contains('.'));
    assert_eq!(token_value, setup.stored_token_value(&series));

    setup.set_password("n3wp4ssw0rd");

    let e = handler
        .consume_remember_me_cookie(&RememberMeDetails::new(
            "wouter",
            360,
            &format!("{series}:{token_value}"),
        ))
        .unwrap_err();
    assert_authentication_error(&e, "The cookie's hash is invalid.");
}

#[rstest]
fn testConsumeRememberMeCookieSkipsThePasswordTheUserDoesNotExpose(setup: Setup) {
    let handler = setup.create_handler(None, setup.create_passwordless_user_provider(), None, None);
    handler
        .create_remember_me_cookie(&PasswordlessUser::shared(
            "wouter",
            &setup.email.lock().unwrap(),
        ))
        .unwrap();

    let (series, token_value) = setup.read_cookie_value();

    assert!(!token_value.contains('.'));
    assert_eq!(token_value, setup.stored_token_value(&series));

    "wouter@example.org".clone_into(&mut setup.email.lock().unwrap());

    let user = handler
        .consume_remember_me_cookie(&RememberMeDetails::new(
            "wouter",
            360,
            &format!("{series}:{token_value}"),
        ))
        .unwrap();

    assert_eq!("wouter", user.get_user_identifier());
}

#[rstest]
fn testConsumeRememberMeCookieBindsThePasswordByDefaultToAnUnboundToken(setup: Setup) {
    let handler = setup.create_handler(None, setup.create_changing_user_provider(), None, None);
    setup
        .token_provider
        .create_new_token(create_persistent_token(
            "wouter",
            "series1",
            "tokenvalue",
            &date(-600),
        ))
        .unwrap();

    handler
        .consume_remember_me_cookie(&RememberMeDetails::new("wouter", 360, "series1:tokenvalue"))
        .unwrap();

    // the token is bound when it is regenerated
    let (series, token_value) = setup.read_cookie_value();
    assert_eq!("series1", series);
    assert!(token_value.contains('.'));
    assert_eq!(token_value, setup.stored_token_value("series1"));

    setup.set_password("n3wp4ssw0rd");

    let e = handler
        .consume_remember_me_cookie(&RememberMeDetails::new(
            "wouter",
            360,
            &format!("{series}:{token_value}"),
        ))
        .unwrap_err();
    assert_authentication_error(&e, "The cookie's hash is invalid.");
}

#[rstest]
fn testCreateRememberMeCookieWithAnExplicitPropertyTheUserDoesNotExpose(setup: Setup) {
    let handler = setup.create_handler(
        Some(&["ipAddress"]),
        setup.create_changing_user_provider(),
        None,
        None,
    );

    let e = handler
        .create_remember_me_cookie(&setup.password_user())
        .unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\PropertyAccess\\Exception\\NoSuchPropertyException"),
        "{e:?}"
    );
}

#[rstest]
fn testConsumeRememberMeCookieWithAnExplicitPropertyTheUserDoesNotExpose(setup: Setup) {
    let handler = setup.create_handler(
        Some(&["ipAddress"]),
        setup.create_changing_user_provider(),
        None,
        None,
    );
    setup
        .token_provider
        .create_new_token(create_persistent_token(
            "wouter",
            "series1",
            "tokenvalue",
            &date(0),
        ))
        .unwrap();

    let e = handler
        .consume_remember_me_cookie(&RememberMeDetails::new("wouter", 360, "series1:tokenvalue"))
        .unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\PropertyAccess\\Exception\\NoSuchPropertyException"),
        "{e:?}"
    );
}

#[rstest]
fn testCreateRememberMeCookieWithAnExplicitPasswordTheUserDoesNotExpose(setup: Setup) {
    let handler = setup.create_handler(
        Some(&["password"]),
        setup.create_passwordless_user_provider(),
        None,
        None,
    );

    let e = handler
        .create_remember_me_cookie(&PasswordlessUser::shared("wouter", ""))
        .unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\PropertyAccess\\Exception\\NoSuchPropertyException"),
        "{e:?}"
    );
}

#[rstest]
fn testConsumeRememberMeCookieRejectsABoundTokenWhenThePropertyBecomesUnreadable(setup: Setup) {
    let is_readable = Arc::new(AtomicBool::new(true));
    let property_accessor = Arc::new(StubPropertyAccessor {
        is_readable: is_readable.clone(),
        password: setup.password.clone(),
    });

    let handler = setup.create_handler(
        None,
        setup.create_changing_user_provider(),
        None,
        Some(property_accessor),
    );
    handler
        .create_remember_me_cookie(&setup.password_user())
        .unwrap();

    let (series, token_value) = setup.read_cookie_value();

    is_readable.store(false, Ordering::SeqCst);

    let e = handler
        .consume_remember_me_cookie(&RememberMeDetails::new(
            "wouter",
            360,
            &format!("{series}:{token_value}"),
        ))
        .unwrap_err();
    assert_authentication_error(&e, "The cookie's hash is invalid.");
}

#[rstest]
fn testConsumeRememberMeCookieWithUnchangedSignatureProperties(setup: Setup) {
    let handler = setup.create_signed_handler(None);
    handler
        .create_remember_me_cookie(&setup.password_user())
        .unwrap();

    let (series, token_value) = setup.read_cookie_value();

    assert!(token_value.contains('.'));
    assert_eq!(token_value, setup.stored_token_value(&series));

    let user = handler
        .consume_remember_me_cookie(&RememberMeDetails::new(
            "wouter",
            360,
            &format!("{series}:{token_value}"),
        ))
        .unwrap();

    assert_eq!("wouter", user.get_user_identifier());
}

#[rstest]
fn testConsumeRememberMeCookieWithChangedSignatureProperties(setup: Setup) {
    let handler = setup.create_signed_handler(None);
    handler
        .create_remember_me_cookie(&setup.password_user())
        .unwrap();

    let (series, token_value) = setup.read_cookie_value();
    let remember_me_details =
        RememberMeDetails::new("wouter", 360, &format!("{series}:{token_value}"));
    setup.request.with_mut(|r| {
        r.cookies_mut()
            .set("REMEMBERME", Value::from(remember_me_details.to_string()))
            .unwrap();
    });

    setup.set_password("n3wp4ssw0rd");

    let e = handler
        .consume_remember_me_cookie(&remember_me_details)
        .expect_err(
            "The remember-me cookie should be rejected after a signature property changed.",
        );
    assert!(e.is_a("AuthenticationException"));
    assert_eq!("The cookie's hash is invalid.", e.message);

    // the failed login clears the cookie, which is what deletes the token
    handler.clear_remember_me_cookie().unwrap();

    let e = setup
        .token_provider
        .load_token_by_series(&series)
        .unwrap_err();
    assert!(e.is_a("TokenNotFoundException"));
}

#[rstest]
fn testConsumeRememberMeCookieRejectsAnotherTokenValueAsTheft(setup: Setup) {
    let handler = setup.create_signed_handler(None);
    handler
        .create_remember_me_cookie(&setup.password_user())
        .unwrap();

    let (series, token_value) = setup.read_cookie_value();
    let (random, digest) = token_value.split_once('.').unwrap();
    let first = if random.starts_with('a') { "b" } else { "a" };
    let random = format!("{first}{}", &random[1..]);

    let e = handler
        .consume_remember_me_cookie(&RememberMeDetails::new(
            "wouter",
            360,
            &format!("{series}:{random}.{digest}"),
        ))
        .unwrap_err();
    assert!(e.is_a("CookieTheftException"));
}

#[rstest]
fn testConsumeRememberMeCookieBindsSignaturePropertiesToUnboundToken(setup: Setup) {
    let handler = setup.create_signed_handler(None);
    setup
        .token_provider
        .create_new_token(create_persistent_token(
            "wouter",
            "series1",
            "tokenvalue",
            &date(-600),
        ))
        .unwrap();

    handler
        .consume_remember_me_cookie(&RememberMeDetails::new("wouter", 360, "series1:tokenvalue"))
        .unwrap();

    let (series, token_value) = setup.read_cookie_value();
    assert_eq!("series1", series);
    assert!(token_value.contains('.'));
    assert_eq!(token_value, setup.stored_token_value("series1"));

    setup.set_password("n3wp4ssw0rd");

    let e = handler
        .consume_remember_me_cookie(&RememberMeDetails::new(
            "wouter",
            360,
            &format!("{series}:{token_value}"),
        ))
        .unwrap_err();
    assert_authentication_error(&e, "The cookie's hash is invalid.");
}

#[rstest]
fn testConsumeRememberMeCookieRejectsUnboundTokenValueAfterRotation(setup: Setup) {
    let handler = setup.create_signed_handler(None);
    setup
        .token_provider
        .create_new_token(create_persistent_token(
            "wouter",
            "series1",
            "tokenvalue",
            &date(-600),
        ))
        .unwrap();

    handler
        .consume_remember_me_cookie(&RememberMeDetails::new("wouter", 360, "series1:tokenvalue"))
        .unwrap();

    let e = handler
        .consume_remember_me_cookie(&RememberMeDetails::new("wouter", 360, "series1:tokenvalue"))
        .unwrap_err();
    assert!(e.is_a("CookieTheftException"));
}

#[rstest]
fn testConsumeRememberMeCookieAcceptsOutdatedTokenValue(setup: Setup) {
    let handler =
        setup.create_signed_handler(Some(Arc::new(CacheTokenVerifier::new(ArrayAdapter::new()))));
    handler
        .create_remember_me_cookie(&setup.password_user())
        .unwrap();

    let (series, token_value) = setup.read_cookie_value();

    let token = setup.token_provider.load_token_by_series(&series).unwrap();
    setup
        .token_provider
        .create_new_token(create_persistent_token(
            token.get_user_identifier(),
            &series,
            token.get_token_value(),
            &date(-600),
        ))
        .unwrap();

    let remember_me_details =
        RememberMeDetails::new("wouter", 360, &format!("{series}:{token_value}"));
    handler
        .consume_remember_me_cookie(&remember_me_details)
        .unwrap();

    // a concurrent request still carries the previous token value
    let user = handler
        .consume_remember_me_cookie(&remember_me_details)
        .unwrap();

    assert_eq!("wouter", user.get_user_identifier());
}

#[rstest]
fn testClearRememberMeCookieSentAsAnArray(setup: Setup) {
    let token_provider = Arc::new(MockTokenProvider::default());

    setup.request.with_mut(|r| {
        r.cookies_mut()
            .set(
                "REMEMBERME",
                Value::Array(PhpArray::list([Value::from("malformed")])),
            )
            .unwrap();
    });

    setup
        .handler_with(token_provider.clone())
        .clear_remember_me_cookie()
        .unwrap();

    assert_eq!(0, token_provider.deleted.lock().unwrap().len());

    let cookie = remember_me_cookie(&setup.request).expect("the cookie attribute");
    assert_eq!(None, cookie.value());
}

/// `new RememberMeDetails('wouter', 360, $series.':'.$tokenValue)`.
fn details(series: &str, token_value: &str) -> RememberMeDetails {
    RememberMeDetails::new("wouter", 360, &format!("{series}:{token_value}"))
}

/// The handler refuses the cookie of the series: "The cookie's hash is
/// invalid."
fn assert_invalid_hash(handler: &PersistentRememberMeHandler, details: &RememberMeDetails) {
    let Err(e) = handler.consume_remember_me_cookie(details) else {
        panic!("AuthenticationException expected");
    };
    assert_authentication_error(&e, "The cookie's hash is invalid.");
}

#[rstest]
fn testConsumeRememberMeCookieOfTheSameRealm(setup: Setup) {
    let handler =
        setup.create_realm_handler(setup.create_passwordless_user_provider(), None, "customers");
    handler
        .create_remember_me_cookie(&PasswordlessUser::shared("wouter", ""))
        .unwrap();

    let (series, token_value) = setup.read_cookie_value();

    assert!(setup.stored_token_value(&series).len() <= 88);
    let user = handler
        .consume_remember_me_cookie(&details(&series, &token_value))
        .unwrap();
    assert_eq!("wouter", user.get_user_identifier());
}

#[rstest]
fn testConsumeRememberMeCookieOfAnotherRealm(setup: Setup) {
    setup
        .create_realm_handler(setup.create_passwordless_user_provider(), None, "customers")
        .create_remember_me_cookie(&PasswordlessUser::shared("wouter", ""))
        .unwrap();

    let (series, token_value) = setup.read_cookie_value();

    assert_invalid_hash(
        &setup.create_realm_handler(setup.create_passwordless_user_provider(), None, "admins"),
        &details(&series, &token_value),
    );
}

#[rstest]
fn testConsumeRememberMeCookieOfAnotherRealmWithTheSameSignatureProperties(setup: Setup) {
    setup
        .create_realm_handler(setup.create_changing_user_provider(), None, "customers")
        .create_remember_me_cookie(&setup.password_user())
        .unwrap();

    let (series, token_value) = setup.read_cookie_value();

    assert_invalid_hash(
        &setup.create_realm_handler(setup.create_changing_user_provider(), None, "admins"),
        &details(&series, &token_value),
    );
}

#[rstest]
fn testConsumeRememberMeCookieWithThePreviousValueOfATokenOfAnotherRealm(setup: Setup) {
    setup
        .create_realm_handler(setup.create_passwordless_user_provider(), None, "customers")
        .create_remember_me_cookie(&PasswordlessUser::shared("wouter", ""))
        .unwrap();

    let (series, _) = setup.read_cookie_value();

    assert_invalid_hash(
        &setup.create_realm_handler(
            setup.create_passwordless_user_provider(),
            Some(Arc::new(MockTokenVerifier::default())),
            "admins",
        ),
        &details(&series, "previousvalue"),
    );
}

#[rstest]
fn testConsumeRememberMeCookieStoredWithoutRealm(setup: Setup) {
    setup
        .token_provider
        .create_new_token(create_persistent_token(
            "wouter",
            "series1",
            "tokenvalue",
            &date(-600),
        ))
        .unwrap();

    assert_invalid_hash(
        &setup.create_realm_handler(setup.create_passwordless_user_provider(), None, "customers"),
        &details("series1", "tokenvalue"),
    );
}

#[rstest]
fn testConsumeRememberMeCookieBoundToTheSignaturePropertiesOnly(setup: Setup) {
    setup
        .create_handler(None, setup.create_changing_user_provider(), None, None)
        .create_remember_me_cookie(&setup.password_user())
        .unwrap();

    let (series, token_value) = setup.read_cookie_value();
    setup
        .token_provider
        .create_new_token(create_persistent_token(
            "wouter",
            &series,
            &token_value,
            &date(-600),
        ))
        .unwrap();

    assert_invalid_hash(
        &setup.create_realm_handler(setup.create_changing_user_provider(), None, "customers"),
        &details(&series, &token_value),
    );
}

#[rstest]
fn testConsumeRememberMeCookieBoundToTheRealmOnly(setup: Setup) {
    let value = format!("{}.{}", "a".repeat(44), hash_realm("customers"));
    setup
        .token_provider
        .create_new_token(create_persistent_token(
            "wouter",
            "series1",
            &value,
            &date(0),
        ))
        .unwrap();

    let user = setup
        .create_realm_handler(setup.create_changing_user_provider(), None, "customers")
        .consume_remember_me_cookie(&details("series1", &value))
        .unwrap();

    assert_eq!("wouter", user.get_user_identifier());
    assert_ne!(value, setup.stored_token_value("series1"));
}

/// A handler of the realm `customers` that binds the password, and the
/// details of a cookie that was made without signature properties.
fn realm_only_token(setup: &Setup) -> (PersistentRememberMeHandler, RememberMeDetails) {
    let verifier = Arc::new(CacheTokenVerifier::new(ArrayAdapter::default()));
    let handler = |signature_properties: Vec<String>, user_provider| {
        PersistentRememberMeHandler::new(
            setup.token_provider.clone(),
            user_provider,
            setup.request_stack.clone(),
            RememberMeOptions::default(),
            None,
            Some(verifier.clone()),
            Some(signature_properties),
            None,
            Some("customers".to_owned()),
        )
    };
    handler(Vec::new(), setup.user_provider.clone())
        .create_remember_me_cookie(&setup.password_user())
        .unwrap();

    let (series, token_value) = setup.read_cookie_value();
    (
        handler(
            vec!["password".to_owned()],
            setup.create_changing_user_provider(),
        ),
        details(&series, &token_value),
    )
}

#[rstest]
fn testPreviousValueOfARealmOnlyTokenRejectsChangedSignatureProperties(setup: Setup) {
    let (handler, details) = realm_only_token(&setup);
    handler.consume_remember_me_cookie(&details).unwrap();

    setup.set_password("changed");

    assert_invalid_hash(&handler, &details);
}

#[rstest]
fn testPreviousValueOfARealmOnlyTokenIsNotRotatedAgain(setup: Setup) {
    let (handler, details) = realm_only_token(&setup);
    handler.consume_remember_me_cookie(&details).unwrap();

    let (series, token_value) = details.get_value().split_once(':').unwrap();
    let rotated_value = setup.stored_token_value(series);
    assert_ne!(token_value, rotated_value);

    // concurrent requests still carry the previous token value
    for _ in 0..2 {
        let user = handler.consume_remember_me_cookie(&details).unwrap();
        assert_eq!("wouter", user.get_user_identifier());
    }

    assert_eq!(rotated_value, setup.stored_token_value(series));
}

/// `hashRealm($realm)`.
fn hash_realm(realm: &str) -> String {
    let hash = Sha256::digest(format!("realm:{}", base64::encode(realm.as_bytes())));
    base64::encode(&hash[..24])
        .replace('+', "-")
        .replace('/', "_")
}

/// `hash('sha256', $value)`.
fn sha256(value: &str) -> String {
    let hash = Sha256::digest(value);
    String::from_utf8(php2rs_compatibility_tools::value::url::bin2hex(&hash)).unwrap()
}

/// What a [`TransformingStore`] stores for a token value.
type Transform = Box<dyn Fn(&str) -> String + Send + Sync>;

/// A token provider that stores a transformed value, and the verifier of
/// these values.
struct TransformingStore {
    transform: Transform,
    stored: Mutex<Option<PersistentTokenRef>>,
}

impl TransformingStore {
    fn new(transform: impl Fn(&str) -> String + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            transform: Box::new(transform),
            stored: Mutex::new(None),
        })
    }

    /// The hash of the first `$hashedLength` bytes.
    fn hashing(hashed_length: usize) -> Arc<Self> {
        Self::new(move |value| sha256(&value[..value.len().min(hashed_length)]))
    }
}

impl TokenProviderInterface for TransformingStore {
    fn load_token_by_series(&self, _series: &str) -> Result<PersistentTokenRef, Error> {
        Ok(self.stored.lock().unwrap().clone().unwrap())
    }

    fn delete_token_by_series(&self, _series: &str) -> Result<(), Error> {
        Ok(())
    }

    fn update_token(
        &self,
        _series: &str,
        _token_value: &str,
        _last_used: &DateTimeImmutable,
    ) -> Result<(), Error> {
        Ok(())
    }

    fn create_new_token(&self, token: PersistentTokenRef) -> Result<(), Error> {
        *self.stored.lock().unwrap() = Some(create_persistent_token(
            token.get_user_identifier(),
            token.get_series(),
            &(self.transform)(token.get_token_value()),
            &token.get_last_used(),
        ));
        Ok(())
    }
}

impl TokenVerifierInterface for TransformingStore {
    fn verify_token(
        &self,
        token: &dyn PersistentTokenInterface,
        token_value: &str,
    ) -> Result<bool, Error> {
        Ok(token.get_token_value() == (self.transform)(token_value))
    }

    fn update_existing_token(
        &self,
        _token: &dyn PersistentTokenInterface,
        _token_value: &str,
        _last_used: &DateTimeImmutable,
    ) -> Result<(), Error> {
        Ok(())
    }
}

impl Setup {
    /// A handler of the realm over the store.
    fn realm_handler_over(
        &self,
        store: &Arc<TransformingStore>,
        realm: &str,
    ) -> PersistentRememberMeHandler {
        PersistentRememberMeHandler::new(
            store.clone(),
            self.user_provider.clone(),
            self.request_stack.clone(),
            RememberMeOptions::default(),
            None,
            Some(store.clone()),
            None,
            None,
            Some(realm.to_owned()),
        )
    }

    /// `createSignedHandlerWithATokenProviderThatStores($hash)`.
    fn signed_handler_over(&self, store: &Arc<TransformingStore>) -> PersistentRememberMeHandler {
        PersistentRememberMeHandler::new(
            store.clone(),
            self.create_changing_user_provider(),
            self.request_stack.clone(),
            RememberMeOptions::default(),
            None,
            Some(store.clone()),
            Some(vec!["password".to_owned()]),
            None,
            None,
        )
    }

    /// `RememberMeDetails::fromRawCookie()` of the cookie of the response.
    fn cookie_details(&self) -> RememberMeDetails {
        let (series, token_value) = self.read_cookie_value();
        details(&series, &token_value)
    }
}

fn assert_consumed(handler: &PersistentRememberMeHandler, details: &RememberMeDetails) {
    let user = handler.consume_remember_me_cookie(details).unwrap();
    assert_eq!("wouter", user.get_user_identifier());
}

#[rstest]
fn testConsumeRememberMeCookieWithATokenProviderThatStoresATransformedValue(setup: Setup) {
    let handler = setup.realm_handler_over(&TransformingStore::hashing(usize::MAX), "users");
    handler
        .create_remember_me_cookie(&user("wouter", None))
        .unwrap();

    assert_consumed(&handler, &setup.cookie_details());
}

#[rstest]
fn testConsumeRememberMeCookieOfAnotherRealmWithATokenProviderThatStoresATransformedValue(
    setup: Setup,
) {
    let store = TransformingStore::hashing(usize::MAX);
    setup
        .realm_handler_over(&store, "users")
        .create_remember_me_cookie(&user("wouter", None))
        .unwrap();

    assert_invalid_hash(
        &setup.realm_handler_over(&store, "admins"),
        &setup.cookie_details(),
    );
}

#[rstest]
fn testConsumeRememberMeCookieWithADigestAppendedToAValueThatIsHashedInPart(setup: Setup) {
    let store = TransformingStore::hashing(72);
    let handler = setup.realm_handler_over(&store, "admins");
    let token_value =
        base64::encode(&php2rs_compatibility_tools::value::random::random_bytes(64).unwrap());
    store
        .create_new_token(create_persistent_token(
            "wouter",
            "series1",
            &token_value,
            &date(-600),
        ))
        .unwrap();

    assert_invalid_hash(
        &handler,
        &details(
            "series1",
            &format!("{token_value}.{}", hash_realm("admins")),
        ),
    );
}

#[rstest]
fn testConsumeRememberMeCookieWithADigestAppendedToAValueStoredWithoutRealm(setup: Setup) {
    let token_value =
        base64::encode(&php2rs_compatibility_tools::value::random::random_bytes(33).unwrap())
            .replace('+', "-")
            .replace('/', "_");
    setup
        .token_provider
        .create_new_token(create_persistent_token(
            "wouter",
            "series1",
            &token_value,
            &date(-600),
        ))
        .unwrap();

    let handler = PersistentRememberMeHandler::new(
        setup.token_provider.clone(),
        setup.user_provider.clone(),
        setup.request_stack,
        RememberMeOptions::default(),
        None,
        Some(Arc::new(MockTokenVerifier::default())),
        None,
        None,
        Some("users".to_owned()),
    );

    assert_invalid_hash(
        &handler,
        &details("series1", &format!("{token_value}.{}", hash_realm("users"))),
    );
}

#[rstest]
fn testConsumeRememberMeCookieWithATokenProviderThatStoresAHashRejectsChangedSignatureProperties(
    setup: Setup,
) {
    let handler = setup.signed_handler_over(&TransformingStore::new(sha256));
    handler
        .create_remember_me_cookie(&setup.password_user())
        .unwrap();
    let details = setup.cookie_details();

    assert_consumed(&handler, &details);

    setup.set_password("changed");

    assert_invalid_hash(&handler, &details);
}

#[rstest]
fn testConsumeRememberMeCookieWithATokenProviderThatStoresAHashThatContainsADot(setup: Setup) {
    let store = TransformingStore::new(|value| format!("sha256.{}", sha256(value)));
    let handler = setup.signed_handler_over(&store);
    handler
        .create_remember_me_cookie(&setup.password_user())
        .unwrap();

    assert_consumed(&handler, &setup.cookie_details());
}

#[rstest]
fn testLastUsedIsNowInTheDefaultTimezone(setup: Setup) {
    let _clock = php2rs_compatibility_tools::value::clock::mock_at(1_234_567_890.5);
    // The default timezone is per thread, so the next test does not see it.
    assert!(date_default_timezone_set("Europe/Paris"));
    let last_used = |series: &str| {
        setup
            .token_provider
            .load_token_by_series(series)
            .unwrap()
            .get_last_used()
            .format("Y-m-d H:i:s.u e")
    };

    let handler = setup.create_handler(None, setup.user_provider.clone(), None, None);
    handler
        .create_remember_me_cookie(&user("wouter", None))
        .unwrap();

    let (series, token_value) = setup.read_cookie_value();
    assert_eq!(
        "2009-02-14 00:31:30.500000 Europe/Paris",
        last_used(&series)
    );

    php2rs_compatibility_tools::value::clock::sleep(3600);
    handler
        .consume_remember_me_cookie(&RememberMeDetails::new(
            "wouter",
            360,
            &format!("{series}:{token_value}"),
        ))
        .unwrap();

    assert_eq!(
        "2009-02-14 01:31:30.500000 Europe/Paris",
        last_used(&series)
    );
}
