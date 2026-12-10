//! Port of Symfony\Component\Form\ChoiceList\Factory\Cache\GroupBy.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Factory/Cache/GroupBy.php

use crate::choice_list::factory::cache::abstract_static_option::value_option;

value_option!(
    /// `GroupBy`: a cacheable `group_by` callback of a form type or type
    /// extension.
    GroupBy
);
