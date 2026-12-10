//! Port of Symfony\Component\Form\ChoiceList\Factory\Cache\ChoiceFieldName.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Factory/Cache/ChoiceFieldName.php

use crate::choice_list::factory::cache::abstract_static_option::value_option;

value_option!(
    /// `ChoiceFieldName`: a cacheable `choice_name` callback of a form type or type
    /// extension.
    ChoiceFieldName
);
