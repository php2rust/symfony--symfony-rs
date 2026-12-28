//! Port of symfony/json-streamer Mapping/Write/DateTimeTypePropertyMetadataLoader.php.
//!
//! Deprecated upstream (date times are value objects now): it gives the
//! decorated loader's metadata. The deprecation is triggered when the
//! first one is made.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Mapping/Write/DateTimeTypePropertyMetadataLoader.php

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::PhpArray;

use crate::Result;
use crate::mapping::{Context, Metadata, PropertyMetadataLoaderInterface};

const CLASS: &str =
    "Symfony\\Component\\JsonStreamer\\Mapping\\Write\\DateTimeTypePropertyMetadataLoader";

/// The deprecated date time loader: the decorated loader's metadata.
pub struct DateTimeTypePropertyMetadataLoader {
    decorated: Arc<dyn PropertyMetadataLoaderInterface>,
}

impl DateTimeTypePropertyMetadataLoader {
    /// `new DateTimeTypePropertyMetadataLoader($decorated)`.
    pub fn new(decorated: Arc<dyn PropertyMetadataLoaderInterface>) -> Self {
        static DEPRECATION: Once = Once::new();
        DEPRECATION.call_once(|| {
            symfony_deprecation_contracts::trigger_deprecation(
                b"symfony/json-streamer",
                b"8.1",
                format!(
                    "The \"{CLASS}\" class is deprecated, Date times are handled as value objects."
                )
                .as_bytes(),
            );
        });
        Self { decorated }
    }
}

impl PropertyMetadataLoaderInterface for DateTimeTypePropertyMetadataLoader {
    fn load(&self, class_name: &str, options: &PhpArray, context: &Context) -> Result<Metadata> {
        self.decorated.load(class_name, options, context)
    }
}
