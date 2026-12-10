//! Port of Symfony\Component\Form\ChoiceList\Factory\Cache\ChoiceLabel.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Factory/Cache/ChoiceLabel.php

use crate::choice_list::factory::cache::abstract_static_option::value_option;

value_option!(
    /// `ChoiceLabel`: a cacheable `choice_label` option of a form type or type
    /// extension.
    ChoiceLabel
);
