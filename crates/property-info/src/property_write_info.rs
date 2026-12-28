//! Port of Symfony\Component\PropertyInfo\PropertyWriteInfo.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info PropertyWriteInfo.php

use php2rs_compatibility_tools::value::Thrown;
use php2rs_compatibility_tools::value::reflection::{Binding, Visibility};

/// `PropertyWriteInfo::TYPE_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WriteType {
    /// `TYPE_NONE`: no way to write it.
    #[default]
    None,
    /// `TYPE_METHOD`: call the method with the value.
    Method,
    /// `TYPE_PROPERTY`: assign the property.
    Property,
    /// `TYPE_ADDER_AND_REMOVER`: call the adder and remover per item.
    AdderAndRemover,
    /// `TYPE_CONSTRUCTOR`: a constructor parameter.
    Constructor,
}

impl WriteType {
    /// The constant's value (`'none'`, `'method'`, ...).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Method => "method",
            Self::Property => "property",
            Self::AdderAndRemover => "adder_and_remover",
            Self::Constructor => "constructor",
        }
    }
}

/// The way to write a property: a method, the property, an adder and a
/// remover, or none (with the reasons in [`PropertyWriteInfo::get_errors`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PropertyWriteInfo {
    ty: WriteType,
    name: Option<String>,
    visibility: Option<Visibility>,
    binding: Option<Binding>,
    has_hook: Option<bool>,
    adder_info: Option<Box<Self>>,
    remover_info: Option<Box<Self>>,
    errors: Vec<String>,
}

fn not_tolerated(method: &str, ty: WriteType) -> Thrown {
    Thrown::new(
        "LogicException",
        format!(
            "Calling {method}() when having a mutator of type {} is not tolerated.",
            ty.as_str()
        ),
        0,
    )
}

impl PropertyWriteInfo {
    /// `new PropertyWriteInfo($type, $name, $visibility, $static)`.
    pub fn new(
        ty: WriteType,
        name: Option<String>,
        visibility: Option<Visibility>,
        binding: Option<Binding>,
    ) -> Self {
        Self {
            ty,
            name,
            visibility,
            binding,
            ..Self::default()
        }
    }

    /// The constructor's `$hasHook` argument: whether the property has a
    /// `set` hook.
    #[must_use]
    pub const fn with_hook(mut self, has_hook: Option<bool>) -> Self {
        self.has_hook = has_hook;
        self
    }

    /// A `TYPE_METHOD` or `TYPE_PROPERTY` info.
    pub fn named(ty: WriteType, name: &str, visibility: Visibility, binding: Binding) -> Self {
        Self::new(ty, Some(name.to_owned()), Some(visibility), Some(binding))
    }

    /// `getType()`.
    pub const fn get_type(&self) -> WriteType {
        self.ty
    }

    /// `getName()`; a `LogicException` when there is none.
    pub fn get_name(&self) -> Result<&str, Thrown> {
        self.name
            .as_deref()
            .ok_or_else(|| not_tolerated("getName", self.ty))
    }

    /// `setAdderInfo()`.
    pub fn set_adder_info(&mut self, adder_info: Self) {
        self.adder_info = Some(Box::new(adder_info));
    }

    /// `getAdderInfo()`; a `LogicException` when there is none.
    pub fn get_adder_info(&self) -> Result<&Self, Thrown> {
        self.adder_info
            .as_deref()
            .ok_or_else(|| not_tolerated("getAdderInfo", self.ty))
    }

    /// `setRemoverInfo()`.
    pub fn set_remover_info(&mut self, remover_info: Self) {
        self.remover_info = Some(Box::new(remover_info));
    }

    /// `getRemoverInfo()`; a `LogicException` when there is none.
    pub fn get_remover_info(&self) -> Result<&Self, Thrown> {
        self.remover_info
            .as_deref()
            .ok_or_else(|| not_tolerated("getRemoverInfo", self.ty))
    }

    /// `getVisibility()`; a `LogicException` when there is none.
    pub fn get_visibility(&self) -> Result<Visibility, Thrown> {
        self.visibility
            .ok_or_else(|| not_tolerated("getVisibility", self.ty))
    }

    /// `isStatic()`; a `LogicException` when it is not known.
    pub fn is_static(&self) -> Result<bool, Thrown> {
        self.binding
            .map(|b| b == Binding::Static)
            .ok_or_else(|| not_tolerated("isStatic", self.ty))
    }

    /// `setErrors()`.
    pub fn set_errors(&mut self, errors: Vec<String>) {
        self.errors = errors;
    }

    /// `getErrors()`.
    pub fn get_errors(&self) -> &[String] {
        &self.errors
    }

    /// `hasErrors()`.
    pub fn has_errors(&self) -> bool {
        !self.errors.is_empty()
    }

    /// `hasHook()`: whether the property has a `set` hook, `None` when it
    /// is not known.
    pub const fn has_hook(&self) -> Option<bool> {
        self.has_hook
    }
}
