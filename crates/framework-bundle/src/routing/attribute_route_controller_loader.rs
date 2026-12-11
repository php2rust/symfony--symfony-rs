//! Port of Symfony\Bundle\FrameworkBundle\Routing\AttributeRouteControllerLoader.php:
//! the `#[Route]` attribute loader that sets each route's `_controller`
//! from the class and method names.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Routing/AttributeRouteControllerLoader.php

use std::sync::Arc;

use php_value::{PhpString, Value};
use symfony_dependency_injection::ClassRegistry;
use symfony_dependency_injection::class_metadata::{ClassMetadata, MethodMetadata};
use symfony_routing::attribute::Route as RouteAttribute;
use symfony_routing::exception::Error;
use symfony_routing::loader::{AttributeClassLoader, AttributeClassLoaderSubclass};
use symfony_routing::route::Route;

/// `AttributeRouteControllerLoader::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Routing\\AttributeRouteControllerLoader";

/// `AttributeRouteControllerLoader`: what it declares over
/// `AttributeClassLoader`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AttributeRouteControllerLoader;

impl AttributeRouteControllerLoader {
    /// `new AttributeRouteControllerLoader($env)`, its classes read from
    /// `classes`.
    pub fn new(env: Option<&str>, classes: Arc<ClassRegistry>) -> Arc<AttributeClassLoader<Self>> {
        AttributeClassLoader::new(Self, env, classes)
    }
}

impl AttributeClassLoaderSubclass for AttributeRouteControllerLoader {
    fn class(&self) -> &str {
        CLASS
    }

    /// `configureRoute()`: `_controller` is the class for `__invoke()`,
    /// `Class::method` otherwise.
    fn configure_route(
        &self,
        route: &mut Route,
        class: &ClassMetadata,
        method: &MethodMetadata,
        _attr: &RouteAttribute,
    ) -> Result<(), Error> {
        let controller = if method.name == "__invoke" {
            class.name.clone()
        } else {
            format!("{}::{}", class.name, method.name)
        };
        route.set_default(b"_controller", Value::string(controller))?;
        Ok(())
    }

    /// `getDefaultRouteName()`: the parent's name without the `bundle_`
    /// and `controller_` keywords, nor the `action` suffix of an action
    /// method.
    fn default_route_name(
        &self,
        name: PhpString,
        _class: &ClassMetadata,
        method: &MethodMetadata,
    ) -> PhpString {
        let mut name = without_keywords(name.as_bytes());
        if method.name.ends_with("Action") || method.name.ends_with("_action") {
            name = without_action_suffix(name);
        }
        // str_replace('__', '_', $name)
        PhpString::from(replace_bytes(&name, b"__", b"_"))
    }
}

/// `preg_replace('/(bundle|controller)_/', '_', $name)`.
fn without_keywords(name: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(name.len());
    let mut rest = name;
    while let Some(&byte) = rest.first() {
        if let Some(after) = rest
            .strip_prefix(b"bundle_".as_slice())
            .or_else(|| rest.strip_prefix(b"controller_".as_slice()))
        {
            out.push(b'_');
            rest = after;
        } else {
            out.push(byte);
            rest = &rest[1..];
        }
    }
    out
}

/// `preg_replace('/action(_\d+)?$/', '\1', $name)`.
fn without_action_suffix(mut name: Vec<u8>) -> Vec<u8> {
    let digits = name.iter().rev().take_while(|b| b.is_ascii_digit()).count();
    let index_len = if digits > 0 && name.len() > digits && name[name.len() - digits - 1] == b'_' {
        digits + 1
    } else {
        0
    };
    let stem = name.len() - index_len;
    if name[..stem].ends_with(b"action") {
        name.drain(stem - b"action".len()..stem);
    } else if name.ends_with(b"action") {
        name.truncate(name.len() - b"action".len());
    }
    name
}

/// `str_replace($search, $replace, $subject)`.
fn replace_bytes(subject: &[u8], search: &[u8], replace: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(subject.len());
    let mut rest = subject;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix(search) {
            out.extend_from_slice(replace);
            rest = after;
        } else {
            out.push(rest[0]);
            rest = &rest[1..];
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{replace_bytes, without_action_suffix, without_keywords};

    #[test]
    fn keywords() {
        assert_eq!(
            b"app_admin_index".to_vec(),
            without_keywords(b"app_admincontroller_index")
        );
        assert_eq!(b"a__b".to_vec(), without_keywords(b"a_bundle_b"));
    }

    #[test]
    fn action_suffix() {
        assert_eq!(
            b"x_index".to_vec(),
            without_action_suffix(b"x_indexaction".to_vec())
        );
        assert_eq!(
            b"x_index_2".to_vec(),
            without_action_suffix(b"x_indexaction_2".to_vec())
        );
        assert_eq!(
            b"x_index_2".to_vec(),
            without_action_suffix(b"x_index_2".to_vec())
        );
    }

    #[test]
    fn double_underscores() {
        assert_eq!(b"a__b".to_vec(), replace_bytes(b"a___b", b"__", b"_"));
    }
}
