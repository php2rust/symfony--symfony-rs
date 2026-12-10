//! Port of Symfony\Component\Form\ChoiceList\Factory\Cache\ChoiceTranslationParameters.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Factory/Cache/ChoiceTranslationParameters.php

use crate::choice_list::factory::cache::abstract_static_option::value_option;

value_option!(
    /// `ChoiceTranslationParameters`: a cacheable `choice_translation_parameters` option of a form type or type
    /// extension.
    ChoiceTranslationParameters
);
