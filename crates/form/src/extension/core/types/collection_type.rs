//! Port of Symfony\Component\Form\Extension\Core\Type\CollectionType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/CollectionType.php

use std::any::Any;
use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use symfony_options_resolver::{OptionClosure, OptionsResolver};

use super::{array_option, option, resolver_error, text_type};
use crate::exception::Error;
use crate::extension::core::event_listener::{DeleteEmpty, ResizeFormListener};
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_interface::{FormRef, form_object, form_of};
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::{FormViewRef, view_of};
use crate::php;

/// `CollectionType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\CollectionType";

/// `CollectionType`: a list of entries of one type.
#[derive(Debug, Default, Clone, Copy)]
pub struct CollectionType;

/// `(string) $options[$name]`.
fn string_option(options: &PhpArray, name: &str) -> Result<String, Error> {
    Ok(php::string_cast(&option(options, name))?
        .to_string_lossy()
        .into_owned())
}

/// `array_splice($view->vars['block_prefixes'], $offset, 0, 'collection_entry')`.
fn insert_collection_entry(view: &FormViewRef, offset: i64) {
    view.with_vars(|vars| {
        let mut prefixes: Vec<Value> = match vars.get(&Key::from("block_prefixes")) {
            Some(Value::Array(prefixes)) => prefixes.values().cloned().collect(),
            _ => Vec::new(),
        };
        let len = i64::try_from(prefixes.len()).unwrap_or(i64::MAX);
        let at = if offset < 0 {
            (len + offset).max(0)
        } else {
            offset.min(len)
        };
        let at = usize::try_from(at).unwrap_or(0);
        prefixes.insert(at, Value::from("collection_entry"));
        vars.insert(
            Key::from("block_prefixes"),
            Value::Array(PhpArray::list(prefixes)),
        );
    });
}

impl FormTypeInterface for CollectionType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let entry_type = string_option(options, "entry_type")?;
        let entry_options = array_option(options, "entry_options");
        let allow_add = option(options, "allow_add").is_truthy();

        let resize_prototype_options = if allow_add && option(options, "prototype").is_truthy() {
            let resize_options = php::array_replace(
                &entry_options,
                &[&array_option(options, "prototype_options")],
            );
            let mut defaults = PhpArray::new();
            defaults.insert(Key::from("required"), option(options, "required"));
            defaults.insert(
                Key::from("label"),
                Value::from(format!(
                    "{}label__",
                    string_option(options, "prototype_name")?
                )),
            );
            let mut prototype_options = php::array_replace(&defaults, &[&resize_options]);

            let prototype_data = option(options, "prototype_data");
            if !matches!(prototype_data, Value::Null) {
                prototype_options.insert(Key::from("data"), prototype_data);
            }

            let prototype = builder.create(
                &string_option(options, "prototype_name")?,
                Some(&entry_type),
                prototype_options,
            )?;
            builder.set_attribute("prototype", form_object(&prototype.get_form()?))?;
            Some(resize_options)
        } else {
            None
        };

        let resize_listener = ResizeFormListener::new(
            &entry_type,
            entry_options,
            allow_add,
            option(options, "allow_delete").is_truthy(),
            DeleteEmpty::from_value(&option(options, "delete_empty")),
            resize_prototype_options,
            option(options, "keep_as_list").is_truthy(),
        );

        builder.add_event_subscriber(Arc::new(resize_listener))
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        view.set_var("allow_add", option(options, "allow_add"));
        view.set_var("allow_delete", option(options, "allow_delete"));

        let config = form.get_config();
        if config.has_attribute("prototype")
            && let Some(prototype) = form_of(&config.get_attribute("prototype", Value::Null))
        {
            prototype.set_parent(Some(form))?;
            let prototype_view = prototype.create_view(Some(view))?;
            view.set_view_var("prototype", &prototype_view);
        }
        Ok(())
    }

    fn finish_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = options;
        let mut prefix_offset = -2;
        // check if the entry type also defines a block prefix
        if let Some((_name, entry)) = form.all().first()
            && entry
                .get_config()
                .get_option("block_prefix", Value::Null)
                .is_truthy()
        {
            prefix_offset -= 1;
        }

        for (_name, entry_view) in view.children() {
            insert_collection_entry(&entry_view, prefix_offset);
        }

        if let Some(prototype) = form_of(&form.get_config().get_attribute("prototype", Value::Null))
        {
            let Some(prototype_view) = view_of(&view.var("prototype")) else {
                return Ok(());
            };
            if prototype_view.var("multipart").is_truthy() {
                view.set_var("multipart", Value::Bool(true));
            }

            if prefix_offset > -3
                && prototype
                    .get_config()
                    .get_option("block_prefix", Value::Null)
                    .is_truthy()
            {
                prefix_offset -= 1;
            }

            insert_collection_entry(&prototype_view, prefix_offset);
        }
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let entry_options_normalizer = OptionClosure::new(|_options, value| {
            Ok(match value {
                Value::Array(mut value) => {
                    value.insert(Key::from("block_name"), Value::from("entry"));
                    Value::Array(value)
                }
                value => value,
            })
        });

        (|| {
            resolver.set_defaults([
                ("allow_add", Value::Bool(false)),
                ("allow_delete", Value::Bool(false)),
                ("prototype", Value::Bool(true)),
                ("prototype_data", Value::Null),
                ("prototype_name", Value::from("__name__")),
                ("entry_type", Value::from(text_type::CLASS)),
                ("entry_options", Value::Array(PhpArray::new())),
                ("prototype_options", Value::Array(PhpArray::new())),
                ("delete_empty", Value::Bool(false)),
                ("invalid_message", Value::from("The collection is invalid.")),
                ("keep_as_list", Value::Bool(false)),
            ])?;

            resolver.set_normalizer("entry_options", entry_options_normalizer)?;

            resolver.set_allowed_types("delete_empty", ["bool", "callable"])?;
            resolver.set_allowed_types("prototype_options", "array")?;
            resolver.set_allowed_types("keep_as_list", ["bool"])?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        "collection".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
