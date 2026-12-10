//! Port of Symfony\Component\Form\ChoiceList\Factory\Cache\ChoiceValue.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Factory/Cache/ChoiceValue.php

use crate::choice_list::factory::cache::abstract_static_option::value_option;

value_option!(
    /// `ChoiceValue`: a cacheable `choice_value` callback of a form type or type
    /// extension.
    ChoiceValue
);
