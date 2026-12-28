//! Port of Symfony\Component\Translation\LocaleSwitcher.php: sets one
//! locale on `\Locale`, the request context and the locale-aware
//! services.
//!
//! The services and the request context are PHP objects: their
//! `setLocale()` and `setParameter()` are called by name.
//! `$localeAwareServices` is an iterable: a list, or a function that gives
//! the services (a container's tagged iterator), which the first
//! `setLocale()` calls once. The `intl` counterpart is always there,
//! so `\Locale::setDefault()` is always called.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation LocaleSwitcher.php

use std::fmt;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use php2rs_compatibility_tools::intl::Locale;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};

/// `Symfony\Component\Translation\LocaleSwitcher`.
pub const CLASS: &str = "Symfony\\Component\\Translation\\LocaleSwitcher";

/// The iterable `$localeAwareServices`.
type Services = dyn Fn() -> Result<Vec<Value>, Thrown> + Send + Sync;

/// `LocaleSwitcher`.
pub struct LocaleSwitcher {
    locale: Mutex<String>,
    default_locale: String,
    locale_aware_services: Box<Services>,
    /// The array of the services, after the first `setLocale()`.
    services: OnceLock<Vec<Value>>,
    request_context: Option<Value>,
}

impl fmt::Debug for LocaleSwitcher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocaleSwitcher")
            .field("locale", &self.get_locale())
            .field("default_locale", &self.default_locale)
            .finish_non_exhaustive()
    }
}

impl LocaleSwitcher {
    /// `new LocaleSwitcher($locale, $localeAwareServices, $requestContext)`.
    #[must_use]
    pub fn new(
        locale: &str,
        locale_aware_services: Vec<Value>,
        request_context: Option<Value>,
    ) -> Self {
        Self::with_iterable(
            locale,
            move || Ok(locale_aware_services.clone()),
            request_context,
        )
    }

    /// `new LocaleSwitcher($locale, $localeAwareServices, $requestContext)`
    /// with an iterable that `services` iterates.
    pub fn with_iterable(
        locale: &str,
        services: impl Fn() -> Result<Vec<Value>, Thrown> + Send + Sync + 'static,
        request_context: Option<Value>,
    ) -> Self {
        Self {
            locale: Mutex::new(locale.to_owned()),
            default_locale: locale.to_owned(),
            locale_aware_services: Box::new(services),
            services: OnceLock::new(),
            request_context,
        }
    }

    /// `setLocale($locale)`.
    ///
    /// # Errors
    ///
    /// What the request context's `setParameter()` or a service's
    /// `setLocale()` throws.
    pub fn set_locale(&self, locale: &str) -> Result<(), Thrown> {
        Locale::set_default(locale);

        locale.clone_into(&mut self.locale.lock().unwrap_or_else(PoisonError::into_inner));
        let argument = Value::String(PhpString::from(locale));
        if let Some(context) = &self.request_context {
            call(
                context,
                "setParameter",
                &[Value::String(PhpString::from("_locale")), argument.clone()],
            )?;
        }

        let services = if let Some(services) = self.services.get() {
            services
        } else {
            let services = (self.locale_aware_services)()?;
            self.services.get_or_init(|| services)
        };
        for service in services {
            call(service, "setLocale", std::slice::from_ref(&argument))?;
        }
        Ok(())
    }

    /// `getLocale()`.
    #[must_use]
    pub fn get_locale(&self) -> String {
        self.locale
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `runWithLocale($locale, $callback)`: switches to `locale`, runs
    /// `callback`, then switches back to the original locale (also when
    /// `callback` gives an error, as PHP's `finally`).
    ///
    /// # Errors
    ///
    /// What `setLocale()` throws.
    pub fn run_with_locale<T>(
        &self,
        locale: &str,
        callback: impl FnOnce(&str) -> T,
    ) -> Result<T, Thrown> {
        let original = self.get_locale();
        self.set_locale(locale)?;

        let result = callback(locale);
        self.set_locale(&original)?;
        Ok(result)
    }

    /// `reset()`: back to the locale given to the constructor.
    ///
    /// # Errors
    ///
    /// What `setLocale()` throws.
    pub fn reset(&self) -> Result<(), Thrown> {
        self.set_locale(&self.default_locale)
    }
}

/// The `LocaleSwitcher` service: `setLocale()`, `getLocale()` and
/// `reset()`, on a switcher that [`LocaleSwitcherObject::of`] gives back.
#[derive(Debug)]
pub struct LocaleSwitcherObject(Arc<LocaleSwitcher>);

impl LocaleSwitcherObject {
    /// The switcher as a PHP value.
    #[must_use]
    pub fn value(switcher: Arc<LocaleSwitcher>) -> Value {
        Value::new_object(Self(switcher))
    }

    /// The switcher a PHP value holds ([`LocaleSwitcherObject::value`]).
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<LocaleSwitcher>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.0))
    }
}

impl PhpObject for LocaleSwitcherObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            CLASS,
            "Symfony\\Contracts\\Translation\\LocaleAwareInterface",
            "Symfony\\Contracts\\Service\\ResetInterface",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        ["setLocale", "getLocale", "reset"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "setlocale" => {
                let locale = arguments
                    .first()
                    .and_then(Value::to_php_string)
                    .unwrap_or_default();
                self.0
                    .set_locale(&locale.to_string_lossy())
                    .map(|()| Value::Null)
            }
            "getlocale" => Ok(Value::String(PhpString::from(self.0.get_locale()))),
            "reset" => self.0.reset().map(|()| Value::Null),
            _ => return None,
        })
    }
}

/// `$object->$method(...$arguments)` on a PHP value.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let Value::Object(object) = object else {
        return Err(Thrown::new(
            "Error",
            format!(
                "Call to a member function {method}() on {}",
                object.debug_type()
            ),
            0,
        ));
    };
    object.call_method(method, arguments).unwrap_or_else(|| {
        Err(Thrown::new(
            "Error",
            format!("Call to undefined method {}::{method}()", object.class()),
            0,
        ))
    })
}
