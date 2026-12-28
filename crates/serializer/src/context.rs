//! Port of Symfony\Component\Serializer\Context: builders that make the
//! `$context` arrays of the serializer, one `with*()` call per option.
//!
//! PHP's builders are immutable: each `with*()` returns a new builder
//! (`new static()`) with the option merged in. Here a builder is a value
//! that each `with*()` consumes and returns. `ContextBuilderTrait` is the
//! [`ContextBuilderTrait`] trait; `AbstractNormalizerContextBuilder` and
//! `AbstractObjectNormalizerContextBuilder` are traits whose provided
//! methods are the withers, so their subclasses (and a test's anonymous
//! subclass) implement them with no code.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Context/ContextBuilderInterface.php Context/ContextBuilderTrait.php Context/SerializerContextBuilder.php

pub mod encoder;
pub mod normalizer;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::normalizer::{COLLECT_DENORMALIZATION_ERRORS, COLLECT_EXTRA_ATTRIBUTES_ERRORS};
use crate::serializer::EMPTY_ARRAY_AS_OBJECT;

/// What `withContext()` merges (`ContextBuilderInterface|array`): an
/// array, or another builder's `toArray()`.
pub trait ContextSource {
    /// The context to merge.
    fn context_array(&self) -> PhpArray;
}

impl ContextSource for PhpArray {
    fn context_array(&self) -> PhpArray {
        self.clone()
    }
}

impl<T: ContextBuilderTrait> ContextSource for T {
    fn context_array(&self) -> PhpArray {
        self.context().clone()
    }
}

/// `ContextBuilderInterface`.
pub trait ContextBuilderInterface: Sized {
    /// `withContext($context)`.
    #[must_use]
    fn with_context(self, context: &impl ContextSource) -> Self;

    /// `toArray()`.
    fn to_array(&self) -> PhpArray;
}

/// `ContextBuilderTrait`: a builder that holds its context.
pub trait ContextBuilderTrait: Sized {
    /// `$this->context`.
    fn context(&self) -> &PhpArray;

    /// `new static()` with `$instance->context = $context`.
    #[must_use]
    fn from_context(context: PhpArray) -> Self;

    /// `with($key, $value)`: `array_merge($this->context, [$key =>
    /// $value])` in a new builder.
    #[must_use]
    fn with(self, key: &str, value: impl Into<Value>) -> Self {
        let mut value_array = PhpArray::new();
        value_array.insert(Key::from(key), value.into());
        Self::from_context(crate::mapping::array_merge(self.context(), &value_array))
    }
}

impl<T: ContextBuilderTrait> ContextBuilderInterface for T {
    fn with_context(self, context: &impl ContextSource) -> Self {
        Self::from_context(crate::mapping::array_merge(
            self.context(),
            &context.context_array(),
        ))
    }

    fn to_array(&self) -> PhpArray {
        self.context().clone()
    }
}

/// A builder struct that holds its context and uses
/// [`ContextBuilderTrait`].
macro_rules! context_builder {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Default)]
        pub struct $name {
            context: php2rs_compatibility_tools::value::PhpArray,
        }

        impl $name {
            /// `new static()`.
            pub fn new() -> Self {
                Self::default()
            }
        }

        impl $crate::context::ContextBuilderTrait for $name {
            fn context(&self) -> &php2rs_compatibility_tools::value::PhpArray {
                &self.context
            }

            fn from_context(context: php2rs_compatibility_tools::value::PhpArray) -> Self {
                Self { context }
            }
        }
    };
}

pub(crate) use context_builder;

/// `null` for `None`, else the value.
pub(crate) fn nullable<T: Into<Value>>(value: Option<T>) -> Value {
    value.map_or(Value::Null, Into::into)
}

context_builder!(
    /// `SerializerContextBuilder`.
    SerializerContextBuilder
);

impl SerializerContextBuilder {
    /// `withEmptyArrayAsObject($emptyArrayAsObject)`.
    #[must_use]
    pub fn with_empty_array_as_object(self, empty_array_as_object: Option<bool>) -> Self {
        self.with(EMPTY_ARRAY_AS_OBJECT, nullable(empty_array_as_object))
    }

    /// `withCollectDenormalizationErrors($collectDenormalizationErrors)`.
    #[must_use]
    pub fn with_collect_denormalization_errors(
        self,
        collect_denormalization_errors: Option<bool>,
    ) -> Self {
        self.with(
            COLLECT_DENORMALIZATION_ERRORS,
            nullable(collect_denormalization_errors),
        )
    }

    /// `withCollectExtraAttributesErrors($collectExtraAttributesErrors)`.
    #[must_use]
    pub fn with_collect_extra_attributes_errors(
        self,
        collect_extra_attributes_errors: Option<bool>,
    ) -> Self {
        self.with(
            COLLECT_EXTRA_ATTRIBUTES_ERRORS,
            nullable(collect_extra_attributes_errors),
        )
    }
}
