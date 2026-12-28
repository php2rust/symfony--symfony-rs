//! Port of the Symfony\Component\Form\Flow\Type namespace, with
//! AbstractFlowType.php and AbstractButtonFlowType.php as helpers.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Flow/AbstractFlowType.php Flow/AbstractButtonFlowType.php Flow/ButtonFlowTypeInterface.php Flow/FormFlowTypeInterface.php

pub mod button_flow_type;
pub mod finish_flow_type;
pub mod form_flow_type;
pub mod navigator_flow_type;
pub mod next_flow_type;
pub mod previous_flow_type;
pub mod reset_flow_type;

pub use button_flow_type::ButtonFlowType;
pub use finish_flow_type::FinishFlowType;
pub use form_flow_type::FormFlowType;
pub use navigator_flow_type::NavigatorFlowType;
pub use next_flow_type::NextFlowType;
use php2rs_compatibility_tools::value::{Thrown, Value};
pub use previous_flow_type::PreviousFlowType;
pub use reset_flow_type::ResetFlowType;

use super::form_flow::FormFlow;
use crate::callable::Callable;
use crate::exception::Error;
use crate::form_interface::{FormRef, form_of};

/// `AbstractFlowType::class`.
pub const ABSTRACT_FLOW_TYPE: &str = "Symfony\\Component\\Form\\Flow\\AbstractFlowType";

/// The `\InvalidArgumentException` of `AbstractFlowType` for a form that
/// is not a flow.
///
/// # Errors
///
/// `\InvalidArgumentException` ("The "..." can only be used with
/// `FormFlowType`.").
pub fn expect_flow<'a>(form: &'a FormRef, class: &str) -> Result<&'a FormFlow, Error> {
    FormFlow::of(form).ok_or_else(|| {
        Error::php(Thrown::new(
            "InvalidArgumentException",
            format!("The \"{class}\" can only be used with FormFlowType."),
            0,
        ))
    })
}

/// A `handler` closure: `static fn (mixed $data, ButtonFlowInterface
/// $button, FormFlowInterface $flow) => ...`.
pub(crate) fn handler(
    f: impl Fn(&FormRef, &FormRef) -> Result<(), Error> + Send + Sync + 'static,
) -> Value {
    Callable::new(move |arguments| {
        let form = |index: usize| {
            arguments
                .get(index)
                .and_then(form_of)
                .ok_or_else(|| Error::php(Thrown::new("TypeError", "A form is expected.", 0)))
        };
        f(&form(1)?, &form(2)?)?;
        Ok(Value::Null)
    })
    .to_value()
}

/// The flow a handler gets.
pub(crate) fn flow_argument(form: &FormRef) -> Result<&FormFlow, Error> {
    expect_flow(form, super::form_flow::INTERFACE)
}
