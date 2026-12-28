//! A form view as a PHP value: like a PHP variable, the value keeps the
//! view alive, and the view's own `form` variable does not.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{form_type, text_type};
use php2rs_rustfony_form::form_builder_interface::BuilderChild;
use php2rs_rustfony_form::form_view::{FormViewRef, view_object, view_of};
use php2rs_rustfony_form::forms;

/// `$factory->createBuilder(FormType::class)->add('name', TextType::class)
/// ->getForm()->createView()`.
fn create_view() -> Result<FormViewRef, Error> {
    let builder = forms::create_form_factory().create_builder(
        form_type::CLASS,
        Value::Null,
        PhpArray::new(),
    )?;
    builder.add(
        BuilderChild::from("name"),
        Some(text_type::CLASS),
        PhpArray::new(),
    )?;
    builder.get_form()?.create_view(None)
}

#[test]
fn a_value_keeps_its_view_alive() -> Result<(), Error> {
    let value = view_object(&create_view()?);
    let children = view_of(&value).map(|view| view.count());
    assert_eq!(children, Some(1));
    Ok(())
}

#[test]
fn a_view_is_freed_with_its_last_value() -> Result<(), Error> {
    let view = create_view()?;
    let freed = Arc::downgrade(&view);
    let value = view_object(&view);
    drop(view);
    assert!(freed.upgrade().is_some());
    drop(value);
    assert!(freed.upgrade().is_none());
    Ok(())
}
