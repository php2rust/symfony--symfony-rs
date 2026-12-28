//! Port of Symfony\Component\Form\Extension\Core\Type\UrlType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/UrlType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::OptionsResolver;

use super::{option, resolver_error, text_type};
use crate::exception::Error;
use crate::extension::core::event_listener::FixUrlProtocolListener;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_interface::FormRef;
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::FormViewRef;

/// `UrlType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\UrlType";

/// `UrlType`: a URL input, which can add a default protocol to the
/// submitted URL.
#[derive(Debug, Default, Clone, Copy)]
pub struct UrlType;

impl FormTypeInterface for UrlType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        if let Value::String(protocol) = option(options, "default_protocol") {
            builder.add_event_subscriber(Arc::new(FixUrlProtocolListener::new(Some(
                protocol.to_string_lossy().into_owned(),
            ))))?;
        }
        Ok(())
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = form;
        if option(options, "default_protocol").is_truthy() {
            view.with_vars(|vars| {
                let mut attr = match vars.get(&Key::from("attr")) {
                    Some(Value::Array(attr)) => attr.clone(),
                    _ => PhpArray::new(),
                };
                attr.insert(Key::from("inputmode"), Value::from("url"));
                vars.insert(Key::from("attr"), Value::Array(attr));
                vars.insert(Key::from("type"), Value::from("text"));
            });
        }
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defaults([
                ("default_protocol", Value::Null),
                ("invalid_message", Value::from("Please enter a valid URL.")),
            ])
            .map_err(|e| resolver_error(&e))?;

        resolver
            .set_allowed_types("default_protocol", ["null", "string"])
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn get_parent(&self) -> Option<String> {
        Some(text_type::CLASS.to_owned())
    }

    fn get_block_prefix(&self) -> String {
        "url".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
