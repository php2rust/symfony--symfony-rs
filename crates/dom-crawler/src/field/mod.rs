//! The form fields of `Symfony\Component\DomCrawler\Field`, and
//! [`FormField`]: one of them, as the abstract class is used.
//!
//! Upstream: none

pub mod choice_form_field;
pub mod file_form_field;
pub mod form_field;
pub mod input_form_field;
pub mod textarea_form_field;

pub use choice_form_field::ChoiceFormField;
pub use file_form_field::FileFormField;
pub use form_field::FormFieldState;
pub use input_form_field::InputFormField;
use php2rs_compatibility_tools::value::Value;
pub use textarea_form_field::TextareaFormField;

use crate::dom::DomNode;
use crate::error::Error;

/// A form field (`Field\FormField`).
#[derive(Debug, Clone)]
pub enum FormField {
    Input(InputFormField),
    Textarea(TextareaFormField),
    File(FileFormField),
    Choice(ChoiceFormField),
}

impl FormField {
    fn state(&self) -> &FormFieldState {
        match self {
            Self::Input(f) => &f.state,
            Self::Textarea(f) => &f.state,
            Self::File(f) => &f.state,
            Self::Choice(f) => &f.state,
        }
    }

    const fn state_mut(&mut self) -> &mut FormFieldState {
        match self {
            Self::Input(f) => &mut f.state,
            Self::Textarea(f) => &mut f.state,
            Self::File(f) => &mut f.state,
            Self::Choice(f) => &mut f.state,
        }
    }

    /// The field of the same name that this one replaced in the form.
    pub(crate) fn previous(&self) -> Option<&Self> {
        self.state().previous.as_deref()
    }

    pub(crate) fn set_previous(&mut self, previous: Self) {
        self.state_mut().previous = Some(Box::new(previous));
    }

    /// `getName()`.
    #[must_use]
    pub fn get_name(&self) -> &str {
        &self.state().name
    }

    /// `getValue()`.
    #[must_use]
    pub fn get_value(&self) -> &Value {
        &self.state().value
    }

    /// `getLabel()`.
    #[must_use]
    pub fn get_label(&self) -> Option<DomNode> {
        self.state().get_label()
    }

    /// The field's node.
    #[must_use]
    pub fn node(&self) -> &DomNode {
        &self.state().node
    }

    /// `setValue()`.
    ///
    /// # Errors
    ///
    /// The value is not one the field can take.
    pub fn set_value(&mut self, value: &Value) -> Result<(), Error> {
        match self {
            Self::Input(f) => f.set_value(value),
            Self::Textarea(f) => f.set_value(value),
            Self::File(f) => f.set_value(value),
            Self::Choice(f) => f.set_value(value),
        }
    }

    /// `hasValue()`.
    #[must_use]
    pub fn has_value(&self) -> bool {
        match self {
            Self::Choice(f) => f.has_value(),
            _ => true,
        }
    }

    /// `isDisabled()`.
    #[must_use]
    pub fn is_disabled(&self) -> bool {
        match self {
            Self::Choice(f) => f.is_disabled(),
            _ => self.state().is_disabled(),
        }
    }

    /// The choice field, for `instanceof ChoiceFormField`.
    #[must_use]
    pub const fn as_choice(&self) -> Option<&ChoiceFormField> {
        match self {
            Self::Choice(f) => Some(f),
            _ => None,
        }
    }

    /// The choice field, mutable.
    pub const fn as_choice_mut(&mut self) -> Option<&mut ChoiceFormField> {
        match self {
            Self::Choice(f) => Some(f),
            _ => None,
        }
    }

    /// The file field, for `instanceof FileFormField`.
    pub const fn as_file_mut(&mut self) -> Option<&mut FileFormField> {
        match self {
            Self::File(f) => Some(f),
            _ => None,
        }
    }

    /// `get_class($field)`, short.
    #[must_use]
    pub const fn class_name(&self) -> &'static str {
        match self {
            Self::Input(_) => "InputFormField",
            Self::Textarea(_) => "TextareaFormField",
            Self::File(_) => "FileFormField",
            Self::Choice(_) => "ChoiceFormField",
        }
    }
}

impl From<InputFormField> for FormField {
    fn from(f: InputFormField) -> Self {
        Self::Input(f)
    }
}

impl From<TextareaFormField> for FormField {
    fn from(f: TextareaFormField) -> Self {
        Self::Textarea(f)
    }
}

impl From<FileFormField> for FormField {
    fn from(f: FileFormField) -> Self {
        Self::File(f)
    }
}

impl From<ChoiceFormField> for FormField {
    fn from(f: ChoiceFormField) -> Self {
        Self::Choice(f)
    }
}
