//! Port of Symfony\Component\Form\MissingDataHandler.php.
//!
//! PHP marks "no data submitted" with a `\stdClass` sentinel
//! (`$missingData`); here it is `None`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form MissingDataHandler.php

use php_value::{Key, PhpArray, Value};

use crate::form_interface::FormRef;

/// `MissingDataHandler`: folds default values (typically from
/// `false_values`) into the submitted data for the children that the
/// payload omits.
#[derive(Debug, Default, Clone, Copy)]
pub struct MissingDataHandler;

impl MissingDataHandler {
    /// `handle($form, $data)`: `data` with the synthesised values, or
    /// `data` itself when no child synthesises a value. `None` is
    /// `$this->missingData`.
    pub fn handle(form: &FormRef, data: Option<Value>) -> Option<Value> {
        match Self::handle_missing_data(form, data.clone()) {
            None => data,
            processed => processed,
        }
    }

    /// `handleMissingData($form, $data)`: `None` means "nothing to
    /// synthesise for this branch".
    fn handle_missing_data(form: &FormRef, data: Option<Value>) -> Option<Value> {
        let config = form.get_config();
        let false_values = config.get_option("false_values", Value::Null);

        if let Value::Array(false_values) = &false_values {
            let Some(data) = &data else {
                return Some(
                    false_values
                        .get(&Key::Int(0))
                        .cloned()
                        .unwrap_or(Value::Null),
                );
            };

            if false_values.values().any(|value| value.identical(data)) {
                return Some(data.clone());
            }
        }

        let data = match data {
            None | Some(Value::Null) if config.get_compound() => {
                Some(Value::Array(PhpArray::new()))
            }
            data => data,
        };

        let Some(Value::Array(mut data)) = data else {
            return data;
        };

        let children = if config.get_compound() {
            form.all().into_iter().map(|(_, child)| child).collect()
        } else {
            vec![std::sync::Arc::clone(form)]
        };
        let allow_delete = config
            .get_option("allow_delete", Value::Bool(false))
            .is_truthy();

        for child in children {
            let name = Key::from(child.get_name());
            let child_data = match data.get(&name) {
                Some(child_data) => Some(child_data.clone()),
                // Don't re-add a deleted collection entry so ResizeFormListener can remove it.
                None if allow_delete => continue,
                None => None,
            };

            if let Some(value) = Self::handle_missing_data(&child, child_data) {
                data.insert(name, value);
            }
        }

        if data.is_empty() {
            None
        } else {
            Some(Value::Array(data))
        }
    }
}
