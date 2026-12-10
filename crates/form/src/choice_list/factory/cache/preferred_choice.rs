//! Port of Symfony\Component\Form\ChoiceList\Factory\Cache\PreferredChoice.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Factory/Cache/PreferredChoice.php

use crate::choice_list::factory::cache::abstract_static_option::value_option;

value_option!(
    /// `PreferredChoice`: a cacheable `preferred_choices` option of a form type or type
    /// extension.
    PreferredChoice
);
