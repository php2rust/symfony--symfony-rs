//! Port of the symfony/form test fixture Tests/Fixtures/AlternatingRowType.php,
//! which `AbstractDivLayoutTestCase::testCollectionWithAlternatingRowTypes`
//! uses: a `title` field that is a text field in even rows and a textarea
//! in odd rows.
//!
//! Upstream: symfony/form Tests/Fixtures/AlternatingRowType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_form::exception::Error;
use symfony_form::extension::core::types::{text_type, textarea_type};
use symfony_form::form_builder_interface::FormBuilderInterface;
use symfony_form::form_event::listener;
use symfony_form::form_events;
use symfony_form::form_interface::Child;
use symfony_form::form_registry::register_type;
use symfony_form::form_type_interface::FormTypeInterface;

/// `AlternatingRowType`.
#[derive(Debug, Clone, Copy)]
pub struct AlternatingRowType;

impl AlternatingRowType {
    pub const CLASS: &'static str = "Symfony\\Component\\Form\\Tests\\Fixtures\\AlternatingRowType";

    /// Makes `new AlternatingRowType()` known to the form registries.
    pub fn register() {
        register_type(Self::CLASS, || Arc::new(Self));
    }
}

impl FormTypeInterface for AlternatingRowType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = options;
        builder.add_event_listener(
            form_events::PRE_SET_DATA,
            listener(|event| {
                let form = event.get_form();
                // `0 === $form->getName() % 2`: the rows are named 0, 1...
                let row = form.get_name().parse::<i64>().unwrap_or_default();
                let type_ = if row % 2 == 0 {
                    text_type::CLASS
                } else {
                    textarea_type::CLASS
                };
                form.add(Child::from("title"), Some(type_), &PhpArray::new())
            }),
            0,
        )
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
