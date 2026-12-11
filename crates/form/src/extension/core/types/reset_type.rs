//! Port of Symfony\Component\Form\Extension\Core\Type\ResetType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/ResetType.php

use std::any::Any;

use super::button_type;
use crate::form_type_interface::FormTypeInterface;

/// `ResetType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\ResetType";

/// `ResetType`: a reset button.
#[derive(Debug, Default, Clone, Copy)]
pub struct ResetType;

impl FormTypeInterface for ResetType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn get_parent(&self) -> Option<String> {
        Some(button_type::CLASS.to_owned())
    }

    fn get_block_prefix(&self) -> String {
        "reset".to_owned()
    }

    fn is_button_type(&self) -> bool {
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
