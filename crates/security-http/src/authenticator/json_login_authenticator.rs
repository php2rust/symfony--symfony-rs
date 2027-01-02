//! Port of Symfony\Component\Security\Http\Authenticator\JsonLoginAuthenticator.php:
//! authenticates the username and password of a JSON request body.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/JsonLoginAuthenticator.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::json::decode_object;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpString, Value, php_array};
use symfony_http_foundation::json_response::JsonResponse;
use symfony_http_foundation::request::{ContentValue, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::{HttpArgs, HttpException, Throwable};
use symfony_property_access::{PropertyAccess, PropertyAccessorInterface};
use symfony_security_core::Error;
use symfony_security_core::authentication::token::{TokenRef, UsernamePasswordToken};
use symfony_security_core::exception::Class;
use symfony_translation_contracts::{TranslatorInterface, strtr};

use super::debug::UnsupportedReasons;
use super::form_login_authenticator::{
    UserProviderRef, content_type, loader_of, password_upgrade_badge, path_mismatch,
};
use super::passport::Passport;
use super::passport::badge::{AuthenticationMethodBadge, RememberMeBadge, UserBadge};
use super::passport::credentials::PasswordCredentials;
use crate::authentication::authenticator_manager::AuthenticatorInterface;
use crate::authentication::{
    AuthenticationFailureHandlerInterface, AuthenticationSuccessHandlerInterface,
};
use crate::http_utils::HttpUtils;

/// `JsonLoginAuthenticator::class`.
pub const CLASS: &str = "Symfony\\Component\\Security\\Http\\Authenticator\\JsonLoginAuthenticator";

/// The `json_decode()` depth.
const DEPTH: usize = 512;

/// A property accessor shared by the authenticator.
pub type PropertyAccessorRef = Arc<dyn PropertyAccessorInterface + Send + Sync>;

/// `class JsonLoginAuthenticator implements
/// InteractiveAuthenticatorInterface`.
pub struct JsonLoginAuthenticator {
    http_utils: Arc<HttpUtils>,
    user_provider: UserProviderRef,
    success_handler: Option<Arc<dyn AuthenticationSuccessHandlerInterface>>,
    failure_handler: Option<Arc<dyn AuthenticationFailureHandlerInterface>>,
    options: PhpArray,
    property_accessor: PropertyAccessorRef,
    translator: Mutex<Option<Arc<dyn TranslatorInterface>>>,
}

fn boxed(e: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(e)
}

fn security(e: Error) -> Throwable {
    Arc::new(e)
}

fn bad_request(message: String, previous: Option<Throwable>) -> Throwable {
    HttpException::bad_request(HttpArgs {
        message: message.into(),
        previous,
        ..HttpArgs::default()
    })
    .throwable()
}

/// The username and password of the request.
struct Credentials {
    username: String,
    password: String,
}

impl JsonLoginAuthenticator {
    /// `new JsonLoginAuthenticator($httpUtils, $userProvider,
    /// $successHandler, $failureHandler, $options, $propertyAccessor)`.
    pub fn new(
        http_utils: Arc<HttpUtils>,
        user_provider: UserProviderRef,
        success_handler: Option<Arc<dyn AuthenticationSuccessHandlerInterface>>,
        failure_handler: Option<Arc<dyn AuthenticationFailureHandlerInterface>>,
        options: &PhpArray,
        property_accessor: Option<PropertyAccessorRef>,
    ) -> Self {
        let mut merged = php_array!["username_path" => "username", "password_path" => "password"];
        for (key, value) in options.iter() {
            merged.insert(key.clone(), value.clone());
        }
        Self {
            http_utils,
            user_provider,
            success_handler,
            failure_handler,
            options: merged,
            property_accessor: property_accessor
                .unwrap_or_else(|| Arc::new(PropertyAccess::create_property_accessor())),
            translator: Mutex::new(None),
        }
    }

    /// `setTranslator($translator)`.
    pub fn set_translator(&self, translator: Arc<dyn TranslatorInterface>) {
        *self
            .translator
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(translator);
    }

    fn string_option(&self, name: &str) -> String {
        self.options
            .get(&Key::from_bytes(name.as_bytes()))
            .and_then(Value::to_php_string)
            .map_or_default(|s| s.to_string_lossy().into_owned())
    }

    /// `getCredentials($data)`.
    fn get_credentials(&self, data: &mut Value) -> Result<Credentials, Throwable> {
        let username_path = self.string_option("username_path");
        let username = match self
            .property_accessor
            .get_value(data, username_path.as_str().into())
        {
            Ok(Value::String(username)) => username,
            Ok(_) => {
                return Err(bad_request(
                    format!("The key \"{username_path}\" must be a string."),
                    None,
                ));
            }
            Err(e) if is_missing_key(&e) => {
                return Err(bad_request(
                    format!("The key \"{username_path}\" must be provided."),
                    Some(Arc::new(e)),
                ));
            }
            Err(e) => return Err(Arc::new(e)),
        };

        if username.as_bytes().is_empty() {
            return Err(security(Error::new(
                Class::BadCredentials,
                format!("The key \"{username_path}\" must not be empty."),
            )));
        }

        let password_path = self.string_option("password_path");
        let password = match self
            .property_accessor
            .get_value(data, password_path.as_str().into())
            .and_then(|password| {
                self.property_accessor
                    .set_value(data, password_path.as_str().into(), Value::Null)
                    .map(|()| password)
            }) {
            Ok(Value::String(password)) => password,
            Ok(_) => {
                return Err(bad_request(
                    format!("The key \"{password_path}\" must be a string."),
                    None,
                ));
            }
            Err(e) if is_missing_key(&e) => {
                return Err(bad_request(
                    format!("The key \"{password_path}\" must be provided."),
                    Some(Arc::new(e)),
                ));
            }
            Err(e) => return Err(Arc::new(e)),
        };

        if password.as_bytes().is_empty() {
            return Err(security(Error::new(
                Class::BadCredentials,
                format!("The key \"{password_path}\" must not be empty."),
            )));
        }

        Ok(Credentials {
            username: username.to_string_lossy().into_owned(),
            password: password.to_string_lossy().into_owned(),
        })
    }

    /// The decoded body and its credentials; the request format is `json`
    /// after a `BadRequestHttpException`.
    fn decode(request: &mut Request) -> Result<Value, Throwable> {
        let ContentValue::String(content) = request.get_content(false).map_err(boxed)? else {
            unreachable!("get_content(false) gives a string");
        };
        let data = decode_object(content.as_bytes(), DEPTH, false).unwrap_or(Value::Null);
        match &data {
            Value::Object(object) if object.class() == StdClass::CLASS => Ok(data),
            _ => Err(bad_request("Invalid JSON.".to_owned(), None)),
        }
    }
}

impl AuthenticatorInterface for JsonLoginAuthenticator {
    fn is_interactive(&self) -> bool {
        true
    }

    fn class(&self) -> &str {
        CLASS
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        request.with_mut(|r| {
            let request_format = r.get_request_format(Some("html")).map_err(boxed)?;
            let content_type_format = r.get_content_type_format();
            let is_json = |format: Option<&PhpString>| {
                format.is_some_and(|f| f.as_bytes().windows(4).any(|w| w == b"json"))
            };
            if !is_json(request_format.as_ref()) && !is_json(content_type_format.as_ref()) {
                UnsupportedReasons::add_to(r, || {
                    let format = request_format.unwrap_or_default();
                    let format = format.to_string_lossy();
                    match content_type(r) {
                        Some(content_type) => format!(
                            "neither the request format \"{format}\" nor the \"Content-Type\" header \"{content_type}\" is a JSON one"
                        ),
                        None => format!(
                            "the request format \"{format}\" is not a JSON one, and the request has no \"Content-Type\" header"
                        ),
                    }
                });
                return Ok(Some(false));
            }

            if let Some(check_path) = self
                .options
                .get(&Key::from_bytes(b"check_path"))
                .filter(|check_path| !check_path.is_null())
            {
                let check_path = check_path.to_php_string().unwrap_or_default();
                if !self
                    .http_utils
                    .check_request_path(r, check_path.as_bytes())?
                {
                    let path = r.get_path_info().map_err(boxed)?;
                    UnsupportedReasons::add_to(r, || {
                        path_mismatch(&path, "check_path", &check_path.to_string_lossy())
                    });
                    return Ok(Some(false));
                }
            }

            Ok(Some(true))
        })
    }

    fn authenticate(&self, request: &RequestHandle) -> Result<Passport, Throwable> {
        let decoded = request.with_mut(Self::decode).and_then(|mut data| {
            let credentials = self.get_credentials(&mut data)?;
            Ok((data, credentials))
        });
        let (data, credentials) = match decoded {
            Ok(decoded) => decoded,
            Err(e) => {
                if symfony_http_kernel::exception::instance_of(
                    &*e,
                    "Symfony\\Component\\HttpKernel\\Exception\\BadRequestHttpException",
                ) {
                    request.with_mut(|r| r.set_request_format(Some(PhpString::from("json"))));
                }
                return Err(e);
            }
        };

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
                Arc::new(RememberMeBadge::new(
                    php2rs_compatibility_tools::value::object::to_array(&data),
                )),
                Arc::new(AuthenticationMethodBadge::password()),
            ],
        );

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
        match &self.success_handler {
            // let the original request continue
            None => Ok(None),
            Some(handler) => handler.on_authentication_success(request, token),
        }
    }

    fn on_authentication_failure(
        &self,
        request: &RequestHandle,
        exception: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        if let Some(handler) = &self.failure_handler {
            return handler
                .on_authentication_failure(request, exception)
                .map(Some);
        }

        let translator = self
            .translator
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let key = exception.message_key();
        let data = exception.message_data();
        let error_message = match translator {
            Some(translator) => {
                translator.trans(Some(key.as_bytes()), &data, Some("security"), None)
            }
            None => strtr(key.as_bytes(), &data),
        }
        .map_err(|e| security(Error::thrown(e)))?;

        let response = JsonResponse::new(
            Value::Array(php_array!["error" => Value::String(error_message)]),
            Response::HTTP_UNAUTHORIZED,
            Vec::<(&str, &str)>::new(),
            false,
        )
        .map_err(|e| -> Throwable { Arc::new(e) })?;
        Ok(Some(Handle::new(Response::from(response))))
    }
}

/// `catch (AccessException|UnexpectedTypeException $e)`: nothing is at the
/// path, or a scalar is in place of the nested data.
fn is_missing_key(e: &symfony_property_access::exception::Error) -> bool {
    e.is_a("Symfony\\Component\\PropertyAccess\\Exception\\AccessException")
        || e.is_a("Symfony\\Component\\PropertyAccess\\Exception\\UnexpectedTypeException")
}
