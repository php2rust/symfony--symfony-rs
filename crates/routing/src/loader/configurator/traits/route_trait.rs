//! Port of Symfony\Component\Routing\Loader\Configurator\Traits\RouteTrait.php:
//! the settings a configurator applies to its route, or to every route of
//! its collection.
//!
//! `host()` is left out: every class that uses the trait declares its
//! own.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/Configurator/Traits/RouteTrait.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::Error as ConfigError;

use crate::exception::Error;
use crate::loader::REDIRECT_CONTROLLER;
use crate::route::Route;

/// What `$this->route` is: a `Route`, or a `RouteCollection` whose
/// routes each get the setting.
pub trait RouteTrait: Sized {
    /// Runs `f` on the route, or on each route of the collection.
    ///
    /// # Errors
    ///
    /// The first error of `f`.
    fn each_route(
        &self,
        f: &mut dyn FnMut(&mut Route) -> Result<(), Error>,
    ) -> Result<(), ConfigError>;

    /// `defaults($defaults)`: adds defaults.
    ///
    /// # Errors
    ///
    /// A default Route refuses.
    fn defaults(&self, defaults: &PhpArray) -> Result<&Self, ConfigError> {
        self.each_route(&mut |r| r.add_defaults(defaults).map(drop))?;
        Ok(self)
    }

    /// `requirements($requirements)`: adds requirements.
    ///
    /// # Errors
    ///
    /// A requirement Route refuses.
    fn requirements(&self, requirements: &PhpArray) -> Result<&Self, ConfigError> {
        self.each_route(&mut |r| r.add_requirements(requirements).map(drop))?;
        Ok(self)
    }

    /// `options($options)`: adds options.
    ///
    /// # Errors
    ///
    /// None from the trait.
    fn options(&self, options: &PhpArray) -> Result<&Self, ConfigError> {
        self.each_route(&mut |r| {
            r.add_options(options);
            Ok(())
        })?;
        Ok(self)
    }

    /// `utf8($utf8)`: whether paths should accept utf8 encoding.
    ///
    /// # Errors
    ///
    /// None from the trait.
    fn utf8(&self, utf8: bool) -> Result<&Self, ConfigError> {
        let mut options = PhpArray::new();
        options.insert("utf8", Value::Bool(utf8));
        self.options(&options)
    }

    /// `condition($condition)`: the condition.
    ///
    /// # Errors
    ///
    /// None from the trait.
    fn condition(&self, condition: &str) -> Result<&Self, ConfigError> {
        self.each_route(&mut |r| {
            r.set_condition(condition);
            Ok(())
        })?;
        Ok(self)
    }

    /// `addCondition($condition)`: adds a condition, combined with the
    /// existing one using "and".
    ///
    /// # Errors
    ///
    /// None from the trait.
    fn add_condition(&self, condition: &str) -> Result<&Self, ConfigError> {
        self.each_route(&mut |r| {
            r.add_condition(condition);
            Ok(())
        })?;
        Ok(self)
    }

    /// `schemes($schemes)`: the schemes (e.g. 'https') the route is
    /// restricted to.
    ///
    /// # Errors
    ///
    /// None from the trait.
    fn schemes(&self, schemes: &[&str]) -> Result<&Self, ConfigError> {
        self.each_route(&mut |r| {
            r.set_schemes(schemes.iter().copied());
            Ok(())
        })?;
        Ok(self)
    }

    /// `methods($methods)`: the HTTP methods (e.g. 'POST') the route is
    /// restricted to.
    ///
    /// # Errors
    ///
    /// None from the trait.
    fn methods(&self, methods: &[&str]) -> Result<&Self, ConfigError> {
        self.each_route(&mut |r| {
            r.set_methods(methods.iter().copied());
            Ok(())
        })?;
        Ok(self)
    }

    /// `controller($controller)`: the controller (`callable|string|array`).
    ///
    /// # Errors
    ///
    /// The value Route refuses as a default.
    fn controller(&self, controller: impl Into<Value>) -> Result<&Self, ConfigError> {
        let mut defaults = PhpArray::new();
        defaults.insert("_controller", controller.into());
        self.defaults(&defaults)
    }

    /// `template($template)`: the template to render with `TwigBundle`.
    ///
    /// # Errors
    ///
    /// None in practice.
    fn template(&self, template: &str) -> Result<&Self, ConfigError> {
        let mut defaults = PhpArray::new();
        defaults.insert("_template", Value::from(template));
        self.defaults(&defaults)
    }

    /// `redirectToRoute($route)`: the route to redirect to.
    ///
    /// # Errors
    ///
    /// The value Route refuses as a default.
    fn redirect_to_route(&self, route: &str) -> Result<&Self, ConfigError> {
        let mut defaults = PhpArray::new();
        defaults.insert(
            "_controller",
            Value::from(format!("{REDIRECT_CONTROLLER}::redirectAction")),
        );
        defaults.insert("route", Value::from(route));
        self.defaults(&defaults)
    }

    /// `redirectTo($path)`: the path or URL to redirect to.
    ///
    /// # Errors
    ///
    /// The value Route refuses as a default.
    fn redirect_to(&self, path: &str) -> Result<&Self, ConfigError> {
        let mut defaults = PhpArray::new();
        defaults.insert(
            "_controller",
            Value::from(format!("{REDIRECT_CONTROLLER}::urlRedirectAction")),
        );
        defaults.insert("path", Value::from(path));
        self.defaults(&defaults)
    }

    /// `locale($locale)`: the locale the route uses.
    ///
    /// # Errors
    ///
    /// None in practice.
    fn locale(&self, locale: &str) -> Result<&Self, ConfigError> {
        let mut defaults = PhpArray::new();
        defaults.insert("_locale", Value::from(locale));
        self.defaults(&defaults)
    }

    /// `format($format)`: the format the route uses.
    ///
    /// # Errors
    ///
    /// None in practice.
    fn format(&self, format: &str) -> Result<&Self, ConfigError> {
        let mut defaults = PhpArray::new();
        defaults.insert("_format", Value::from(format));
        self.defaults(&defaults)
    }

    /// `stateless($stateless)`: whether sessions should not be used by
    /// the route.
    ///
    /// # Errors
    ///
    /// None in practice.
    fn stateless(&self, stateless: bool) -> Result<&Self, ConfigError> {
        let mut defaults = PhpArray::new();
        defaults.insert("_stateless", Value::Bool(stateless));
        self.defaults(&defaults)
    }

    /// `firewall($firewall)`: the firewall of the route.
    ///
    /// # Errors
    ///
    /// None in practice.
    fn firewall(&self, firewall: &str) -> Result<&Self, ConfigError> {
        let mut defaults = PhpArray::new();
        defaults.insert("_firewall", Value::from(firewall));
        self.defaults(&defaults)
    }
}
