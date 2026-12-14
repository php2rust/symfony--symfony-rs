//! Port of symfony/notifier `FlashMessage`: the importance to flash message
//! type mappers.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier FlashMessage/FlashMessageImportanceMapperInterface.php FlashMessage/AbstractFlashMessageImportanceMapper.php FlashMessage/DefaultFlashMessageImportanceMapper.php FlashMessage/BootstrapFlashMessageImportanceMapper.php

use crate::notification::{IMPORTANCE_HIGH, IMPORTANCE_LOW, IMPORTANCE_MEDIUM, IMPORTANCE_URGENT};
use crate::{Error, Result};

/// `FlashMessageImportanceMapperInterface`.
pub trait FlashMessageImportanceMapperInterface: Send + Sync {
    /// `flashMessageTypeFromImportance($importance)`.
    ///
    /// # Errors
    ///
    /// `FlashMessageImportanceMapperException` for an unknown importance.
    fn flash_message_type_from_importance(&self, importance: &str) -> Result<String>;
}

/// `AbstractFlashMessageImportanceMapper` with its `IMPORTANCE_MAP`.
#[derive(Debug, Clone, Copy)]
pub struct ImportanceMapper {
    class: &'static str,
    map: [(&'static str, &'static str); 4],
}

impl ImportanceMapper {
    /// `new DefaultFlashMessageImportanceMapper()`.
    pub const DEFAULT: Self = Self {
        class: "Symfony\\Component\\Notifier\\FlashMessage\\DefaultFlashMessageImportanceMapper",
        map: [
            (IMPORTANCE_URGENT, "notification"),
            (IMPORTANCE_HIGH, "notification"),
            (IMPORTANCE_MEDIUM, "notification"),
            (IMPORTANCE_LOW, "notification"),
        ],
    };

    /// `new BootstrapFlashMessageImportanceMapper()`.
    pub const BOOTSTRAP: Self = Self {
        class: "Symfony\\Component\\Notifier\\FlashMessage\\BootstrapFlashMessageImportanceMapper",
        map: [
            (IMPORTANCE_URGENT, "danger"),
            (IMPORTANCE_HIGH, "warning"),
            (IMPORTANCE_MEDIUM, "info"),
            (IMPORTANCE_LOW, "success"),
        ],
    };

    /// `static::class`.
    pub fn class(&self) -> &'static str {
        self.class
    }
}

impl FlashMessageImportanceMapperInterface for ImportanceMapper {
    fn flash_message_type_from_importance(&self, importance: &str) -> Result<String> {
        self.map
            .iter()
            .find(|(i, _)| *i == importance)
            .map(|(_, t)| (*t).to_owned())
            .ok_or_else(|| Error::flash_message_importance_mapper(importance, self.class))
    }
}
