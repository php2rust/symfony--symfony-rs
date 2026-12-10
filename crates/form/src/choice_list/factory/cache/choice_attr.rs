//! Port of Symfony\Component\Form\ChoiceList\Factory\Cache\ChoiceAttr.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Factory/Cache/ChoiceAttr.php

use crate::choice_list::factory::cache::abstract_static_option::value_option;

value_option!(
    /// `ChoiceAttr`: a cacheable `choice_attr` option of a form type or type
    /// extension.
    ChoiceAttr
);
