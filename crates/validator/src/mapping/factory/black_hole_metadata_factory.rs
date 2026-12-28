//! Port of Symfony\Component\Validator\Mapping\Factory\BlackHoleMetadataFactory.php:
//! a factory that has no metadata.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/Factory/BlackHoleMetadataFactory.php

use php2rs_compatibility_tools::value::Value;

use crate::exception::{Class, Error};
use crate::mapping::MetadataRef;
use crate::mapping::factory::MetadataFactoryInterface;

/// `BlackHoleMetadataFactory`.
#[derive(Debug, Clone, Copy, Default)]
pub struct BlackHoleMetadataFactory;

impl MetadataFactoryInterface for BlackHoleMetadataFactory {
    fn get_metadata_for(&self, _value: &Value) -> Result<MetadataRef, Error> {
        Err(Error::new(
            Class::Logic,
            "This class does not support metadata.",
        ))
    }

    fn has_metadata_for(&self, _value: &Value) -> bool {
        false
    }
}
