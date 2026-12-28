//! Port of Symfony\Component\HttpKernel\Controller\ControllerReference.php:
//! a controller and its attributes and query, for a fragment renderer to
//! render instead of a URI.
//!
//! As a PHP value ([`PhpObject`]), its three public properties; Twig's
//! `controller()` function returns one, and `render()` takes it back
//! ([`ControllerReference::of`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Controller/ControllerReference.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

/// `Symfony\Component\HttpKernel\Controller\ControllerReference`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ControllerReference {
    /// `$controller`.
    pub controller: PhpString,
    /// `$attributes`.
    pub attributes: PhpArray,
    /// `$query`.
    pub query: PhpArray,
}

impl ControllerReference {
    /// `Symfony\Component\HttpKernel\Controller\ControllerReference`.
    pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\Controller\\ControllerReference";

    /// `new ControllerReference($controller, $attributes, $query)`.
    pub fn new(controller: impl Into<PhpString>, attributes: PhpArray, query: PhpArray) -> Self {
        Self {
            controller: controller.into(),
            attributes,
            query,
        }
    }

    /// The reference as a PHP object.
    #[must_use]
    pub fn into_value(self) -> Value {
        Value::Object(Arc::new(ControllerReferenceObject(self)))
    }

    /// The reference a PHP value holds, if it is one.
    pub fn of(value: &Value) -> Option<Self> {
        match value {
            Value::Object(o) => o
                .downcast_ref::<ControllerReferenceObject>()
                .map(|r| r.0.clone()),
            _ => None,
        }
    }
}

/// A `ControllerReference` as a PHP object.
#[derive(Debug)]
pub struct ControllerReferenceObject(ControllerReference);

impl PhpObject for ControllerReferenceObject {
    fn class(&self) -> &'static str {
        ControllerReference::CLASS
    }

    fn properties(&self) -> PhpArray {
        let reference = &self.0;
        let mut properties = PhpArray::new();
        properties.insert("attributes", Value::Array(reference.attributes.clone()));
        properties.insert("query", Value::Array(reference.query.clone()));
        properties.insert("controller", Value::String(reference.controller.clone()));
        properties
    }
}
