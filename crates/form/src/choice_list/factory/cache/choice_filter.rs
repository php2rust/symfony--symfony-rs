//! Port of Symfony\Component\Form\ChoiceList\Factory\Cache\ChoiceFilter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Factory/Cache/ChoiceFilter.php

use crate::choice_list::factory::cache::abstract_static_option::value_option;

value_option!(
    /// `ChoiceFilter`: a cacheable `choice_filter` option of a form type or type
    /// extension.
    ChoiceFilter
);
