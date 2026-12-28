//! Port of Symfony\Component\Form\ReversedTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ReversedTransformer.php

use php2rs_compatibility_tools::value::Value;

use crate::data_transformer_interface::{DataTransformerInterface, DataTransformerRef};
use crate::exception::Error;

/// `ReversedTransformer`: the given transformer, both ways swapped.
#[derive(Clone)]
pub struct ReversedTransformer {
    reversed_transformer: DataTransformerRef,
}

impl std::fmt::Debug for ReversedTransformer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReversedTransformer")
            .finish_non_exhaustive()
    }
}

impl ReversedTransformer {
    /// `new ReversedTransformer($reversedTransformer)`.
    pub fn new(reversed_transformer: DataTransformerRef) -> Self {
        Self {
            reversed_transformer,
        }
    }
}

impl DataTransformerInterface for ReversedTransformer {
    fn transform(&self, value: &Value) -> Result<Value, Error> {
        self.reversed_transformer.reverse_transform(value)
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        self.reversed_transformer.transform(value)
    }
}
