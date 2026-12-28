//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\DataTransformerChain.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/DataTransformerChain.php

use php2rs_compatibility_tools::value::Value;

use crate::data_transformer_interface::{DataTransformerInterface, DataTransformerRef};
use crate::exception::Error;

/// `DataTransformerChain`: the transformers in order, and in reverse
/// order for `reverseTransform()`.
#[derive(Clone)]
pub struct DataTransformerChain {
    transformers: Vec<DataTransformerRef>,
}

impl std::fmt::Debug for DataTransformerChain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DataTransformerChain")
            .field("transformers", &self.transformers.len())
            .finish()
    }
}

impl DataTransformerChain {
    /// `new DataTransformerChain($transformers)`.
    pub fn new(transformers: Vec<DataTransformerRef>) -> Self {
        Self { transformers }
    }

    /// `getTransformers()`.
    pub fn get_transformers(&self) -> &[DataTransformerRef] {
        &self.transformers
    }
}

impl DataTransformerInterface for DataTransformerChain {
    fn transform(&self, value: &Value) -> Result<Value, Error> {
        let mut value = value.clone();
        for transformer in &self.transformers {
            value = transformer.transform(&value)?;
        }
        Ok(value)
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        let mut value = value.clone();
        for transformer in self.transformers.iter().rev() {
            value = transformer.reverse_transform(&value)?;
        }
        Ok(value)
    }
}
