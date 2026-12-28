//! Port of Symfony\Component\Notifier\Bridge\MicrosoftTeams\Action\Input\AbstractInput.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-teams-notifier Action/Input/AbstractInput.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::action::input::InputInterface;

/// `abstract class AbstractInput implements InputInterface`: the setters
/// of the parent class, on its private `$options`
/// ([`Self::abstract_input_options_mut`]).
pub trait AbstractInput: InputInterface + Sized {
    /// `AbstractInput::$options`.
    fn abstract_input_options_mut(&mut self) -> &mut PhpArray;

    /// `id($id)`.
    #[must_use]
    fn id(mut self, id: &str) -> Self {
        self.abstract_input_options_mut()
            .insert("id", Value::from(id));
        self
    }

    /// `isRequired($required)`.
    #[expect(clippy::wrong_self_convention, reason = "upstream's setter name")]
    #[must_use]
    fn is_required(mut self, required: bool) -> Self {
        self.abstract_input_options_mut()
            .insert("isRequired", Value::from(required));
        self
    }

    /// `title($title)`.
    #[must_use]
    fn title(mut self, title: &str) -> Self {
        self.abstract_input_options_mut()
            .insert("title", Value::from(title));
        self
    }

    /// `value($value)`.
    #[must_use]
    fn value(mut self, value: &str) -> Self {
        self.abstract_input_options_mut()
            .insert("value", Value::from(value));
        self
    }
}

/// `parent::toArray() + $this->options + ['@type' => $type]`.
pub(crate) fn input_array(parent: &PhpArray, options: &PhpArray, r#type: &str) -> PhpArray {
    let mut array = parent.clone();
    for (key, value) in options.iter() {
        if array.get(key).is_none() {
            array.insert(key.clone(), value.clone());
        }
    }
    if array.get(&Key::from("@type")).is_none() {
        array.insert("@type", Value::from(r#type));
    }
    array
}
