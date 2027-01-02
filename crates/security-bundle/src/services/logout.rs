//! The constructors of the logout services: the firewall's
//! `LogoutListener` (`security.logout_listener`) and the `LogoutEvent`
//! listeners (`security.logout.listener.*` and the CSRF token clearing
//! listener of `RegisterCsrfFeaturesPass`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_http_kernel::services::argument;
use symfony_security_csrf::token_storage::{ClearableTokenStorageInterface, TokenStorageInterface};
use symfony_security_csrf::values::{token_manager_of, token_storage_of as csrf_storage_of};
use symfony_security_http::event_listener::{
    ClearSiteDataLogoutListener, CookieClearingLogoutListener, CookieData,
    CsrfTokenClearingLogoutListener, DefaultLogoutListener, SessionLogoutListener,
    clear_site_data_logout_listener, cookie_clearing_logout_listener,
    csrf_token_clearing_logout_listener, default_logout_listener, session_logout_listener,
};
use symfony_security_http::firewall::logout_listener::{LogoutListener, LogoutOptions};
use symfony_security_http::http_utils::HttpUtils;

use super::object::ServiceObject;
use super::{
    add, dispatcher, listener, optional, required, string, subscriber, token_storage_argument,
};

/// `LogoutListener::class`.
const LOGOUT_LISTENER: &str = "Symfony\\Component\\Security\\Http\\Firewall\\LogoutListener";

/// The `ClearableTokenStorageInterface` of a CSRF token storage service
/// that is one.
#[derive(Debug)]
struct Clearable(Arc<dyn TokenStorageInterface>);

impl TokenStorageInterface for Clearable {
    fn get_token(&self, token_id: &str) -> Result<String, symfony_security_csrf::Error> {
        self.0.get_token(token_id)
    }

    fn set_token(&self, token_id: &str, token: &str) -> Result<(), symfony_security_csrf::Error> {
        self.0.set_token(token_id, token)
    }

    fn remove_token(&self, token_id: &str) -> Result<Option<String>, symfony_security_csrf::Error> {
        self.0.remove_token(token_id)
    }

    fn has_token(&self, token_id: &str) -> Result<bool, symfony_security_csrf::Error> {
        self.0.has_token(token_id)
    }

    fn as_clearable(&self) -> Option<&dyn ClearableTokenStorageInterface> {
        Some(self)
    }
}

impl ClearableTokenStorageInterface for Clearable {
    fn clear(&self) -> Result<(), symfony_security_csrf::Error> {
        self.0
            .as_clearable()
            .map_or(Ok(()), ClearableTokenStorageInterface::clear)
    }
}

/// The clearable CSRF token storage a value holds.
pub(super) fn clearable_storage_of(
    value: &Value,
) -> Option<Arc<dyn ClearableTokenStorageInterface>> {
    let storage = csrf_storage_of(value)?;
    storage.as_clearable()?;
    Some(Arc::new(Clearable(storage)))
}

/// A string option of an options array: `None` when it is missing or
/// `null`.
fn option(options: &PhpArray, name: &str) -> Option<String> {
    options
        .get(&Key::from(name))
        .and_then(Value::to_php_string)
        .map(|s| s.to_string_lossy().into_owned())
}

/// A boolean option of a cookie's data, `None` for a missing or `null`
/// one.
fn flag(data: &PhpArray, name: &str) -> Option<bool> {
    data.get(&Key::from(name))
        .filter(|value| !value.is_null())
        .map(Value::is_truthy)
}

/// `$options` of `LogoutListener`: upstream's defaults merged with the
/// given keys.
fn logout_options(value: &Value) -> LogoutOptions {
    let mut options = LogoutOptions::default();
    let Some(given) = value.as_array() else {
        return options;
    };
    if let Some(parameter) = option(given, "csrf_parameter") {
        options.csrf_parameter = parameter;
    }
    if let Some(token_id) = option(given, "csrf_token_id") {
        options.csrf_token_id = token_id;
    }
    if given.contains_key(&Key::from("logout_path")) {
        options.logout_path = option(given, "logout_path");
    }
    options
}

/// Declares to `registry` the constructors of the logout services.
#[expect(
    clippy::too_many_lines,
    reason = "one constructor per class, as the service files list them"
)]
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    add(registry, LOGOUT_LISTENER, |arguments| {
        let token_storage = token_storage_argument(arguments, LOGOUT_LISTENER, 0)?;
        let http_utils = required(
            arguments,
            LOGOUT_LISTENER,
            1,
            "httpUtils",
            "Symfony\\Component\\Security\\Http\\HttpUtils",
            ServiceObject::<HttpUtils>::of,
        )?;
        let dispatcher = dispatcher(arguments, LOGOUT_LISTENER, 2, "eventDispatcher")?;
        let options = logout_options(&argument(arguments, 3, "options"));
        let csrf_token_manager = optional(
            arguments,
            LOGOUT_LISTENER,
            4,
            "csrfTokenManager",
            "Symfony\\Component\\Security\\Csrf\\CsrfTokenManagerInterface",
            token_manager_of,
        )?;
        Ok(listener(
            LOGOUT_LISTENER,
            Arc::new(LogoutListener::new(
                token_storage,
                http_utils,
                dispatcher,
                options,
                csrf_token_manager,
            )),
        ))
    });
    add(registry, default_logout_listener::CLASS, |arguments| {
        let http_utils = required(
            arguments,
            default_logout_listener::CLASS,
            0,
            "httpUtils",
            "Symfony\\Component\\Security\\Http\\HttpUtils",
            ServiceObject::<HttpUtils>::of,
        )?;
        let target_url = string(arguments, 1, "targetUrl");
        Ok(subscriber(
            Arc::new(DefaultLogoutListener::new(
                http_utils,
                target_url.as_deref(),
            )),
            &[],
        ))
    });
    add(registry, session_logout_listener::CLASS, |arguments| {
        let invalidate = match argument(arguments, 0, "invalidate") {
            Value::Null => true,
            invalidate => invalidate.is_truthy(),
        };
        Ok(subscriber(
            Arc::new(SessionLogoutListener::new(invalidate)),
            &[],
        ))
    });
    add(
        registry,
        clear_site_data_logout_listener::CLASS,
        |arguments| {
            let values = argument(arguments, 0, "cookieValue")
                .as_array()
                .map_or_default(|values| {
                    values
                        .values()
                        .filter_map(Value::to_php_string)
                        .map(|s| s.to_string_lossy().into_owned())
                        .collect()
                });
            Ok(subscriber(
                Arc::new(ClearSiteDataLogoutListener::new(values)),
                &[],
            ))
        },
    );
    add(
        registry,
        cookie_clearing_logout_listener::CLASS,
        |arguments| {
            let cookies = argument(arguments, 0, "cookies")
                .as_array()
                .map_or_default(|cookies| {
                    cookies
                        .iter()
                        .map(|(name, data)| {
                            let data = data.as_array().cloned().unwrap_or_default();
                            let text = |key: &str| option(&data, key);
                            (
                                String::from_utf8_lossy(&name.bytes()).into_owned(),
                                CookieData {
                                    path: text("path"),
                                    domain: text("domain"),
                                    secure: flag(&data, "secure"),
                                    samesite: text("samesite"),
                                    partitioned: flag(&data, "partitioned"),
                                },
                            )
                        })
                        .collect()
                });
            Ok(subscriber(
                Arc::new(CookieClearingLogoutListener::new(cookies)),
                &[],
            ))
        },
    );
    add(
        registry,
        csrf_token_clearing_logout_listener::CLASS,
        |arguments| {
            let storage = required(
                arguments,
                csrf_token_clearing_logout_listener::CLASS,
                0,
                "csrfTokenStorage",
                "Symfony\\Component\\Security\\Csrf\\TokenStorage\\ClearableTokenStorageInterface",
                clearable_storage_of,
            )?;
            Ok(subscriber(
                Arc::new(CsrfTokenClearingLogoutListener::new(storage)),
                &[],
            ))
        },
    );
}
