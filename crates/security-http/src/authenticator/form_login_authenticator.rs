//! Port of Symfony\Component\Security\Http\Authenticator\FormLoginAuthenticator.php:
//! authenticates the username and password a login form posts.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/FormLoginAuthenticator.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value, php_array};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::{HttpArgs, HttpException, Throwable};
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::{TokenRef, UsernamePasswordToken};
use symfony_security_core::exception::Class;
use symfony_security_core::user::user_provider_interface::UserProviderInterface;

use super::abstract_login_form_authenticator as login_form;
use super::debug::UnsupportedReasons;
use super::passport::Passport;
use super::passport::badge::{
    AuthenticationMethodBadge, BadgeRef, CsrfTokenBadge, PasswordUpgradeBadge, RememberMeBadge,
    UserBadge,
};
use super::passport::credentials::PasswordCredentials;
use crate::authentication::authenticator_manager::AuthenticatorInterface;
use crate::authentication::{
    AuthenticationFailureHandlerInterface, AuthenticationSuccessHandlerInterface,
};
use crate::entry_point::{AuthenticationEntryPointInterface, ReAuthenticationEntryPointInterface};
use crate::http_utils::HttpUtils;
use crate::parameter_bag_utils;
use crate::security_request_attributes::SecurityRequestAttributes;

/// `FormLoginAuthenticator::class`.
pub const CLASS: &str = "Symfony\\Component\\Security\\Http\\Authenticator\\FormLoginAuthenticator";

/// A user provider shared with the badges' loaders.
pub type UserProviderRef = Arc<dyn UserProviderInterface>;

/// `FormLoginAuthenticator`.
pub struct FormLoginAuthenticator {
    http_utils: Arc<HttpUtils>,
    user_provider: UserProviderRef,
    success_handler: Arc<dyn AuthenticationSuccessHandlerInterface>,
    failure_handler: Arc<dyn AuthenticationFailureHandlerInterface>,
    options: PhpArray,
    http_kernel: Mutex<Option<Arc<dyn HttpKernelInterface>>>,
}

fn boxed(e: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(e)
}

fn security(e: Error) -> Throwable {
    Arc::new(e)
}

/// `gettype($value)`.
pub(crate) fn gettype(value: &Value) -> &'static str {
    match value {
        Value::Null => "NULL",
        Value::Bool(_) => "boolean",
        Value::Int(_) => "integer",
        Value::Float(_) => "double",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
        Value::Resource(_) => "resource",
    }
}

/// A string, or a `\Stringable` object's string.
fn string_of(value: &Value) -> Option<PhpString> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Object(o) if o.is_stringable() => o.to_php_string(),
        _ => None,
    }
}

/// `trim($s)`.
fn trim(s: &[u8]) -> &[u8] {
    const WHITESPACE: &[u8] = b" \t\n\r\0\x0B";
    let start = s
        .iter()
        .position(|b| !WHITESPACE.contains(b))
        .unwrap_or(s.len());
    let end = s
        .iter()
        .rposition(|b| !WHITESPACE.contains(b))
        .map_or(start, |p| p + 1);
    &s[start..end]
}

/// The reason of a request path that is not the one of an option.
pub(crate) fn path_mismatch(path: &PhpString, option: &str, expected: &str) -> String {
    format!(
        "the request path \"{}\" does not match the \"{option}\" option \"{expected}\"",
        path.to_string_lossy()
    )
}

/// `$request->headers->get('Content-Type')`, when truthy.
pub(crate) fn content_type(request: &Request) -> Option<String> {
    request
        .headers()
        .get("Content-Type", None)
        .map(|content_type| content_type.to_string_lossy().into_owned())
        .filter(|content_type| !content_type.is_empty() && content_type != "0")
}

/// `$request->hasSession() ? $request->getSession() : null`. The caller
/// uses the session after the request is released: the first use makes the
/// session listener read the request.
fn session_of(request: &RequestHandle) -> Result<Option<Arc<dyn SessionInterface>>, Throwable> {
    request.with_mut(|r| {
        r.has_session(false)
            .then(|| r.get_session().map_err(boxed))
            .transpose()
    })
}

/// What `getCredentials()` reads.
struct Credentials {
    username: String,
    password: String,
    csrf_token: Option<String>,
}

impl FormLoginAuthenticator {
    /// `new FormLoginAuthenticator($httpUtils, $userProvider,
    /// $successHandler, $failureHandler, $options)`.
    pub fn new(
        http_utils: Arc<HttpUtils>,
        user_provider: UserProviderRef,
        success_handler: Arc<dyn AuthenticationSuccessHandlerInterface>,
        failure_handler: Arc<dyn AuthenticationFailureHandlerInterface>,
        options: &PhpArray,
    ) -> Self {
        let mut merged = php_array![
            "username_parameter" => "_username",
            "password_parameter" => "_password",
            "check_path" => "/login_check",
            "post_only" => true,
            "form_only" => false,
            "enable_csrf" => false,
            "csrf_parameter" => "_csrf_token",
            "csrf_token_id" => "authenticate",
        ];
        for (key, value) in options.iter() {
            merged.insert(key.clone(), value.clone());
        }
        Self {
            http_utils,
            user_provider,
            success_handler,
            failure_handler,
            options: merged,
            http_kernel: Mutex::new(None),
        }
    }

    fn option(&self, key: &str) -> Value {
        self.options
            .get(&php2rs_compatibility_tools::value::Key::from_bytes(
                key.as_bytes(),
            ))
            .cloned()
            .unwrap_or(Value::Null)
    }

    fn string_option(&self, key: &str) -> String {
        let value = self.option(key).to_php_string().unwrap_or_default();
        String::from_utf8_lossy(value.as_bytes()).into_owned()
    }

    /// `getLoginUrl($request)`.
    fn get_login_url(&self, request: &mut Request) -> Result<PhpString, Throwable> {
        self.http_utils
            .generate_uri(request, self.string_option("login_path").as_bytes())
    }

    /// `setHttpKernel($httpKernel)`.
    pub fn set_http_kernel(&self, http_kernel: Arc<dyn HttpKernelInterface>) {
        *self
            .http_kernel
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(http_kernel);
    }

    fn kernel(&self) -> Option<Arc<dyn HttpKernelInterface>> {
        self.http_kernel
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn bad_request(&self, parameter: &str, value: &Value) -> Throwable {
        HttpException::bad_request(HttpArgs::message(format!(
            "The key \"{}\" must be a string, \"{}\" given.",
            self.string_option(parameter),
            gettype(value)
        )))
        .throwable()
    }

    fn non_empty(&self, parameter: &str) -> Throwable {
        security(Error::new(
            Class::BadCredentials,
            format!(
                "The key \"{}\" must be a non-empty string.",
                self.string_option(parameter)
            ),
        ))
    }

    /// The CSRF token, the username and the password of the request.
    fn submitted_values(&self, request: &mut Request) -> Result<[Value; 3], Throwable> {
        let none = PhpArray::new();
        let csrf_token = parameter_bag_utils::get_request_parameter_value(
            request,
            &self.string_option("csrf_parameter"),
            &none,
        )?;
        let username_parameter = self.string_option("username_parameter");
        let password_parameter = self.string_option("password_parameter");
        if self.option("post_only").is_truthy() {
            let post = request.request().all().clone();
            return Ok([
                csrf_token,
                parameter_bag_utils::get_parameter_bag_value(&post, &username_parameter)?,
                parameter_bag_utils::get_parameter_bag_value(&post, &password_parameter)?,
            ]);
        }

        Ok([
            csrf_token,
            parameter_bag_utils::get_request_parameter_value(request, &username_parameter, &none)?,
            parameter_bag_utils::get_request_parameter_value(request, &password_parameter, &none)?,
        ])
    }

    /// `getCredentials($request)`.
    fn get_credentials(&self, request: &RequestHandle) -> Result<Credentials, Throwable> {
        let [csrf_token, username, password] =
            request.with_mut(|request| self.submitted_values(request))?;
        let password = if password.is_null() {
            Value::from("")
        } else {
            password
        };

        let Some(username) = string_of(&username) else {
            return Err(self.bad_request("username_parameter", &username));
        };
        let username = String::from_utf8_lossy(trim(username.as_bytes())).into_owned();
        if username.is_empty() {
            return Err(self.non_empty("username_parameter"));
        }

        // The session is used after the request is released: the first use
        // makes the session listener read the request.
        let session = request.with_mut(Request::get_session).map_err(boxed)?;
        session
            .set(
                SecurityRequestAttributes::LAST_USERNAME,
                Value::from(username.as_str()),
            )
            .map_err(boxed)?;

        let Some(password) = string_of(&password) else {
            return Err(self.bad_request("password_parameter", &password));
        };
        if password.as_bytes().is_empty() {
            return Err(self.non_empty("password_parameter"));
        }

        let csrf_token = match &csrf_token {
            Value::Null => None,
            other => match string_of(other) {
                Some(token) => Some(String::from_utf8_lossy(token.as_bytes()).into_owned()),
                None => return Err(self.bad_request("csrf_parameter", other)),
            },
        };

        Ok(Credentials {
            username,
            password: String::from_utf8_lossy(password.as_bytes()).into_owned(),
            csrf_token,
        })
    }
}

/// `$userProvider->loadUserByIdentifier(...)` as a badge's loader.
pub(crate) fn loader_of(
    user_provider: &UserProviderRef,
) -> super::passport::badge::user_badge::UserLoader {
    super::passport::badge::user_badge::loader_of_provider(Arc::clone(user_provider))
}

/// The provider as a `PasswordUpgraderInterface`, when it is one.
pub(crate) fn password_upgrade_badge(
    user_provider: &UserProviderRef,
    password: &str,
) -> Option<BadgeRef> {
    user_provider.as_password_upgrader()?;
    let upgrader: Arc<
        dyn symfony_security_core::user::password_upgrader_interface::PasswordUpgraderInterface,
    > = Arc::new(ProviderUpgrader(Arc::clone(user_provider)));
    Some(Arc::new(PasswordUpgradeBadge::new(
        password,
        Some(upgrader),
    )))
}

/// A user provider used as its `PasswordUpgraderInterface`.
struct ProviderUpgrader(UserProviderRef);

impl symfony_security_core::user::password_upgrader_interface::PasswordUpgraderInterface
    for ProviderUpgrader
{
    fn upgrade_password(
        &self,
        user: &symfony_security_core::user::UserRef,
        new_hashed_password: &str,
    ) -> Result<(), Error> {
        match self.0.as_password_upgrader() {
            Some(upgrader) => upgrader.upgrade_password(user, new_hashed_password),
            None => Ok(()),
        }
    }
}

impl AuthenticatorInterface for FormLoginAuthenticator {
    fn as_entry_point(&self) -> Option<&dyn AuthenticationEntryPointInterface> {
        Some(self)
    }

    fn is_interactive(&self) -> bool {
        login_form::is_interactive()
    }

    fn class(&self) -> &str {
        CLASS
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        request.with_mut(|r| {
            if self.option("post_only").is_truthy() && !r.is_method("POST").map_err(boxed)? {
                let method = r.get_method().map_err(boxed)?;
                UnsupportedReasons::add_to(r, || {
                    format!(
                        "the request method is \"{}\", and the \"post_only\" option requires POST",
                        method.to_string_lossy()
                    )
                });
                return Ok(Some(false));
            }
            let check_path = self.string_option("check_path");
            if !self
                .http_utils
                .check_request_path(r, check_path.as_bytes())?
            {
                let path = r.get_path_info().map_err(boxed)?;
                UnsupportedReasons::add_to(r, || path_mismatch(&path, "check_path", &check_path));
                return Ok(Some(false));
            }
            if self.option("form_only").is_truthy()
                && r.get_content_type_format()
                    .is_none_or(|format| format.as_bytes() != b"form")
            {
                UnsupportedReasons::add_to(r, || {
                    let content_type = content_type(r)
                        .map_or_else(|| "missing".to_owned(), |ct| format!("\"{ct}\""));
                    format!(
                        "the \"Content-Type\" header is {content_type}, and the \"form_only\" option requires a form one"
                    )
                });
                return Ok(Some(false));
            }
            Ok(Some(true))
        })
    }

    fn authenticate(&self, request: &RequestHandle) -> Result<Passport, Throwable> {
        let credentials = self.get_credentials(request)?;
        let user_badge = UserBadge::new(
            &credentials.username,
            Some(loader_of(&self.user_provider)),
            None,
            None,
        )
        .map_err(security)?;
        let mut passport = Passport::new(
            user_badge,
            PasswordCredentials::new(credentials.password.as_str()),
            vec![
                Arc::new(RememberMeBadge::default()),
                Arc::new(AuthenticationMethodBadge::password()),
            ],
        );
        if self.option("enable_csrf").is_truthy() {
            passport.add_badge(
                Arc::new(CsrfTokenBadge::new(
                    self.string_option("csrf_token_id"),
                    credentials.csrf_token,
                )),
                None,
            );
        }

        if let Some(badge) = password_upgrade_badge(&self.user_provider, &credentials.password) {
            passport.add_badge(badge, None);
        }

        Ok(passport)
    }

    fn create_token(
        &self,
        passport: &mut Passport,
        firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        let user = passport.get_user().map_err(security)?;
        let roles = user.get_roles();
        let token = UsernamePasswordToken::new(user, firewall_name, roles).map_err(security)?;
        Ok(Arc::new(token))
    }

    fn on_authentication_success(
        &self,
        request: &RequestHandle,
        token: &TokenRef,
        _firewall_name: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        if let Some(session) = session_of(request)? {
            // whether or not a login page read it, the re-authentication
            // this login may have answered is over
            session
                .remove(SecurityRequestAttributes::RE_AUTHENTICATION_ATTRIBUTE)
                .map_err(boxed)?;
        }

        self.success_handler
            .on_authentication_success(request, token)
    }

    fn on_authentication_failure(
        &self,
        request: &RequestHandle,
        exception: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        self.failure_handler
            .on_authentication_failure(request, exception)
            .map(Some)
    }
}

impl AuthenticationEntryPointInterface for FormLoginAuthenticator {
    fn as_re_authentication_entry_point(&self) -> Option<&dyn ReAuthenticationEntryPointInterface> {
        Some(self)
    }

    fn start(
        &self,
        request: &RequestHandle,
        _auth_exception: Option<&Error>,
    ) -> Result<Response, Throwable> {
        if !self.option("use_forward").is_truthy() {
            let login_url = request.with_mut(|r| self.get_login_url(r))?;
            return login_form::start(login_url);
        }

        let login_path = self.string_option("login_path");
        let sub_request =
            request.with_mut(|r| self.http_utils.create_request(r, login_path.as_bytes()))?;
        let Some(kernel) = self.kernel() else {
            return Err(symfony_http_kernel::exception::PhpException::new(
                symfony_http_kernel::exception::PhpClass::Error,
                format!(
                    "Typed property {CLASS}::$httpKernel must not be accessed before initialization"
                ),
            )
            .throwable());
        };
        let response = kernel.handle(
            &Handle::new(sub_request),
            <dyn HttpKernelInterface>::SUB_REQUEST,
            true,
        )?;
        response.with_mut(|r| -> Result<(), Throwable> {
            if r.get_status_code() == 200 {
                r.set_status_code(401, None).map_err(boxed)?;
            }
            Ok(())
        })?;
        Ok(response.with(Clone::clone))
    }
}

impl ReAuthenticationEntryPointInterface for FormLoginAuthenticator {
    fn class(&self) -> &str {
        CLASS
    }

    /// Sends the user back to the login form to type their password again,
    /// with their identifier and the denied attribute kept in the session
    /// for the login page.
    ///
    /// They land back on the resource they were denied as long as the
    /// success handler uses the target path saved before this, which
    /// `always_use_default_target_path` and a `_target_path` of the form
    /// both outrank.
    fn start_re_authentication(
        &self,
        request: &RequestHandle,
        token: &TokenRef,
    ) -> Result<Response, Throwable> {
        if let Some(session) = session_of(request)? {
            session
                .set(
                    SecurityRequestAttributes::LAST_USERNAME,
                    Value::from(token.get_user_identifier()),
                )
                .map_err(boxed)?;
            let attribute = request.with(|r| {
                r.attributes().get(
                    SecurityRequestAttributes::RE_AUTHENTICATION_ATTRIBUTE,
                    Value::Null,
                )
            });
            session
                .set(
                    SecurityRequestAttributes::RE_AUTHENTICATION_ATTRIBUTE,
                    attribute,
                )
                .map_err(boxed)?;
        }

        self.start(request, None)
    }
}

impl FormLoginAuthenticator {
    /// `onAuthenticationFailure()` of `AbstractLoginFormAuthenticator`,
    /// which this class overrides (the failure handler decides).
    ///
    /// # Errors
    ///
    /// What the session or the redirect throws.
    pub fn parent_on_authentication_failure(
        &self,
        request: &RequestHandle,
        exception: &Error,
    ) -> Result<ResponseHandle, Throwable> {
        let login_url = request.with_mut(|r| self.get_login_url(r))?;
        login_form::on_authentication_failure(request, exception, login_url)
    }
}
