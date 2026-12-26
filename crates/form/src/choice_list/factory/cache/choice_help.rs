//! Port of Symfony\Component\Form\ChoiceList\Factory\Cache\ChoiceHelp.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Factory/Cache/ChoiceHelp.php

use crate::choice_list::factory::cache::abstract_static_option::value_option;

value_option!(
    /// `ChoiceHelp`: a cacheable `choice_help` option of a form type or type
    /// extension.
    ChoiceHelp
);
