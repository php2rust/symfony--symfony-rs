//! Port of Symfony\Component\PropertyInfo\PropertyReadInfo.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info PropertyReadInfo.php

use php_value::reflection::{Binding, Visibility};

/// `PropertyReadInfo::TYPE_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadType {
    /// `TYPE_METHOD`: call the method.
    Method,
    /// `TYPE_PROPERTY`: read the property.
    Property,
}

impl ReadType {
    /// The constant's value (`'method'`, `'property'`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Method => "method",
            Self::Property => "property",
        }
    }
}

/// The way to read a property: by a method or the property itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyReadInfo {
    ty: ReadType,
    name: String,
    visibility: Visibility,
    binding: Binding,
    by_ref: bool,
}

impl PropertyReadInfo {
    pub fn new(
        ty: ReadType,
        name: impl Into<String>,
        visibility: Visibility,
        binding: Binding,
        by_ref: bool,
    ) -> Self {
        Self {
            ty,
            name: name.into(),
            visibility,
            binding,
            by_ref,
        }
    }

    /// `getType()`: the type of access.
    pub const fn get_type(&self) -> ReadType {
        self.ty
    }

    /// `getName()`: the method or property name.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// `getVisibility()`.
    pub const fn get_visibility(&self) -> Visibility {
        self.visibility
    }

    /// `isStatic()`.
    pub fn is_static(&self) -> bool {
        self.binding == Binding::Static
    }

    /// `canBeReference()`: whether the accessor can be read by reference.
    pub const fn can_be_reference(&self) -> bool {
        self.by_ref
    }
}
