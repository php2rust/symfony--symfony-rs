//! Port of Symfony\Component\Form\CallbackTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form CallbackTransformer.php

use php2rs_compatibility_tools::value::Value;

use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;

/// A transformation callable.
type Callback = Box<dyn Fn(&Value) -> Result<Value, Error> + Send + Sync>;

/// `CallbackTransformer`.
pub struct CallbackTransformer {
    transform: Callback,
    reverse_transform: Callback,
}

impl std::fmt::Debug for CallbackTransformer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CallbackTransformer")
            .finish_non_exhaustive()
    }
}

impl CallbackTransformer {
    /// `new CallbackTransformer($transform, $reverseTransform)`.
    pub fn new(
        transform: impl Fn(&Value) -> Result<Value, Error> + Send + Sync + 'static,
        reverse_transform: impl Fn(&Value) -> Result<Value, Error> + Send + Sync + 'static,
    ) -> Self {
        Self {
            transform: Box::new(transform),
            reverse_transform: Box::new(reverse_transform),
        }
    }
}

impl DataTransformerInterface for CallbackTransformer {
    fn transform(&self, data: &Value) -> Result<Value, Error> {
        (self.transform)(data)
    }

    fn reverse_transform(&self, data: &Value) -> Result<Value, Error> {
        (self.reverse_transform)(data)
    }
}
