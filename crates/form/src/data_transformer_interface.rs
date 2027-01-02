//! Port of Symfony\Component\Form\DataTransformerInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form DataTransformerInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, Value};

use crate::exception::Error;

/// `DataTransformerInterface`: converts a value between two
/// representations. A failure is a `TransformationFailedException`.
pub trait DataTransformerInterface: Send + Sync {
    /// `transform($value)`: from the original representation to the
    /// transformed one.
    fn transform(&self, value: &Value) -> Result<Value, Error>;

    /// `reverseTransform($value)`: from the transformed representation
    /// back to the original one.
    fn reverse_transform(&self, value: &Value) -> Result<Value, Error>;

    /// The object of an application's own class that does the work, if
    /// there is one.
    fn own_object(&self) -> Option<Object> {
        None
    }
}

/// A shared data transformer.
pub type DataTransformerRef = Arc<dyn DataTransformerInterface>;
