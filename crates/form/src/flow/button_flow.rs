//! Port of Symfony\Component\Form\Flow\ButtonFlow.php (with
//! ButtonFlowInterface.php and ButtonFlowBuilder.php).
//!
//! `ButtonFlow extends SubmitButton`: a [`Button`] made with
//! [`Button::flow`]. Its builder is a `ButtonBuilder` made with
//! `ButtonBuilder::flow`. This module has the `ButtonFlowInterface`
//! methods.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Flow/ButtonFlow.php Flow/ButtonFlowInterface.php Flow/ButtonFlowBuilder.php

use php2rs_compatibility_tools::value::Value;

use super::form_flow::FormFlow;
use crate::button::Button;
use crate::callable::Callable;
use crate::exception::Error;
use crate::form_interface::{FormInterface, FormRef, form_object};

/// `ButtonFlowInterface::class`.
pub const INTERFACE: &str = "Symfony\\Component\\Form\\Flow\\ButtonFlowInterface";

/// `ButtonFlow`: the submit button of a form flow.
pub type ButtonFlow = Button;

impl Button {
    /// The button flow a form is, if it is one (`$form instanceof
    /// ButtonFlowInterface`).
    pub fn of(form: &FormRef) -> Option<&Self> {
        form.as_any()
            .downcast_ref::<Self>()
            .filter(|button| button.is_flow())
    }

    /// `handle()`: calls the `handler` option with the data of the parent,
    /// the button and the flow.
    ///
    /// # Errors
    ///
    /// What the handler throws.
    pub fn handle(&self) -> Result<(), Error> {
        let mut form = self.get_parent();
        let data = match &form {
            Some(parent) => parent.get_data()?,
            None => Value::Null,
        };

        while let Some(current) = &form {
            if FormFlow::of(current).is_some() {
                break;
            }
            form = current.get_parent();
        }

        let handler = self.get_config().get_option("handler", Value::Null);
        if let Some(handler) = Callable::from_value(&handler) {
            handler.call(&[
                data,
                form_object(&self.this()?),
                form.as_ref().map_or(Value::Null, form_object),
            ])?;
        }

        self.set_handled();
        Ok(())
    }

    /// `isHandled()`.
    pub fn is_handled(&self) -> bool {
        self.handled()
    }

    /// `isResetAction()`.
    pub fn is_reset_action(&self) -> bool {
        self.is_action("reset")
    }

    /// `isPreviousAction()`.
    pub fn is_previous_action(&self) -> bool {
        self.is_action("previous")
    }

    /// `isNextAction()`.
    pub fn is_next_action(&self) -> bool {
        self.is_action("next")
    }

    /// `isFinishAction()`.
    pub fn is_finish_action(&self) -> bool {
        self.is_action("finish")
    }

    /// `isClearSubmission()`.
    pub fn is_clear_submission(&self) -> bool {
        self.get_config()
            .get_option("clear_submission", Value::Null)
            .is_truthy()
    }

    /// `$action === $this->getConfig()->getAttribute('action')`.
    fn is_action(&self, action: &str) -> bool {
        matches!(
            self.get_config().get_attribute("action", Value::Null),
            Value::String(ref s) if s.as_bytes() == action.as_bytes()
        )
    }
}
