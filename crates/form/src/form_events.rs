//! Port of Symfony\Component\Form\FormEvents.php: the event names.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormEvents.php

/// `FormEvents::PRE_SUBMIT`.
pub const PRE_SUBMIT: &str = "form.pre_submit";
/// `FormEvents::SUBMIT`.
pub const SUBMIT: &str = "form.submit";
/// `FormEvents::POST_SUBMIT`.
pub const POST_SUBMIT: &str = "form.post_submit";
/// `FormEvents::PRE_SET_DATA`.
pub const PRE_SET_DATA: &str = "form.pre_set_data";
/// `FormEvents::POST_SET_DATA`.
pub const POST_SET_DATA: &str = "form.post_set_data";

/// `FormEvents::POST_VALIDATE`: after the validation of the whole form
/// tree by the validator extension, on each submitted form, children before
/// their parents.
pub const POST_VALIDATE: &str = "form.post_validate";

/// `FormEvents::ALIASES`: the event classes and their names.
pub const ALIASES: [(&str, &str); 6] = [
    (
        "Symfony\\Component\\Form\\Event\\PreSubmitEvent",
        PRE_SUBMIT,
    ),
    ("Symfony\\Component\\Form\\Event\\SubmitEvent", SUBMIT),
    (
        "Symfony\\Component\\Form\\Event\\PostSubmitEvent",
        POST_SUBMIT,
    ),
    (
        "Symfony\\Component\\Form\\Event\\PreSetDataEvent",
        PRE_SET_DATA,
    ),
    (
        "Symfony\\Component\\Form\\Event\\PostSetDataEvent",
        POST_SET_DATA,
    ),
    (
        "Symfony\\Component\\Form\\Event\\PostValidateEvent",
        POST_VALIDATE,
    ),
];
