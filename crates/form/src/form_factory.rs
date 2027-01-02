//! Port of Symfony\Component\Form\FormFactory.php.
//!
//! Form flow builders are not ported yet.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormFactory.php

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_property_access::PropertyPath;

use crate::exception::{Class, Error};
use crate::extension::core::data_mapper::constructor_mapper::lone_property;
use crate::flow::form_flow_builder::FormFlowBuilder;
use crate::form_builder_interface::FormBuilderRef;
use crate::form_factory_interface::{FormFactoryInterface, FormFactoryRef};
use crate::form_registry_interface::FormRegistryRef;
use crate::php;
use crate::util::empty_data_guesser::EmptyDataGuesser;

/// The types that map a scalar to a single control, so that a scalar
/// `empty_data` is meaningful for them.
const SCALAR_INPUTS: [&str; 5] = [
    TEXT_TYPE,
    "Symfony\\Component\\Form\\Extension\\Core\\Type\\IntegerType",
    "Symfony\\Component\\Form\\Extension\\Core\\Type\\NumberType",
    "Symfony\\Component\\Form\\Extension\\Core\\Type\\MoneyType",
    "Symfony\\Component\\Form\\Extension\\Core\\Type\\PercentType",
];

/// `TextType::class`.
const TEXT_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType";

/// `FormFactory`: creates forms from the registry's types.
pub struct FormFactory {
    this: Weak<Self>,
    registry: FormRegistryRef,
    empty_data_guesser: EmptyDataGuesser,
}

impl std::fmt::Debug for FormFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormFactory").finish_non_exhaustive()
    }
}

/// `['attr' => [$name => $value]]`.
fn attr(name: &str, value: &Value) -> PhpArray {
    let mut attr = PhpArray::new();
    attr.insert(Key::from(name), value.clone());
    let mut options = PhpArray::new();
    options.insert(Key::from("attr"), Value::Array(attr));
    options
}

/// The types that render their own input although they descend from
/// `TextType`.
const NOT_TEXT_INPUTS: [&str; 2] = [
    "Symfony\\Component\\Form\\Extension\\Core\\Type\\RangeType",
    "Symfony\\Component\\Form\\Extension\\Core\\Type\\ColorType",
];

/// The types that render a text input.
const TEXT_INPUTS: [&str; 4] = [
    TEXT_TYPE,
    "Symfony\\Component\\Form\\Extension\\Core\\Type\\NumberType",
    "Symfony\\Component\\Form\\Extension\\Core\\Type\\MoneyType",
    "Symfony\\Component\\Form\\Extension\\Core\\Type\\PercentType",
];

/// `$options['property_path']` when it is set.
fn property_path_option(options: &PhpArray) -> Option<&Value> {
    options
        .get(&Key::from("property_path"))
        .filter(|path| !path.is_null())
}

/// `resolveWriteProperty($propertyPath)`: which property a
/// `property_path` writes to, when it writes to a property of the mapped
/// object at all.
///
/// A property path is an arbitrary expression, so only a lone property
/// segment names the write target.
fn resolve_write_property(property_path: &Value) -> Option<String> {
    match property_path {
        Value::Object(object) => lone_property(object.downcast_ref::<PropertyPath>()?),
        Value::String(path) => {
            let path = path.to_string_lossy();
            (!path.is_empty() && !path.contains(['.', '[', ']', '?', '\\']))
                .then(|| path.into_owned())
        }
        _ => None,
    }
}

impl FormFactory {
    /// `isTextInput($type)`: whether the type or a parent renders a text
    /// input.
    fn is_text_input(&self, type_: &str) -> Result<bool, Error> {
        for class in self.inner_types(type_)? {
            // both descend from TextType but render their own input types
            if NOT_TEXT_INPUTS
                .iter()
                .any(|c| c.eq_ignore_ascii_case(class))
            {
                return Ok(false);
            }

            if TEXT_INPUTS.iter().any(|c| c.eq_ignore_ascii_case(class)) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `isScalarInput($type)`.
    fn is_scalar_input(&self, type_: &str) -> Result<bool, Error> {
        Ok(self
            .inner_types(type_)?
            .iter()
            .any(|class| SCALAR_INPUTS.iter().any(|c| c.eq_ignore_ascii_case(class))))
    }

    /// `getInnerTypes($type)`: the classes of the type and its parents.
    fn inner_types(&self, type_: &str) -> Result<Vec<&'static str>, Error> {
        let mut classes = Vec::new();
        let mut resolved_type = Some(self.registry.get_type(type_)?);
        while let Some(current) = resolved_type {
            classes.push(current.get_inner_type().class());
            resolved_type = current.get_parent();
        }
        Ok(classes)
    }

    /// `createBuilderWithEmptyDataGuess($class, $property, $type, $data,
    /// $options)`.
    fn create_builder_with_empty_data_guess(
        &self,
        class: &str,
        property: &str,
        type_: &str,
        data: Value,
        options: PhpArray,
    ) -> Result<FormBuilderRef, Error> {
        let (options, guessed) = self.add_empty_data_guess(class, property, type_, options)?;
        let builder = self.create_named_builder(property, type_, data, options)?;

        if guessed {
            // read by Form, for which a field left empty stays empty
            builder.set_attribute("empty_data_guessed", Value::Bool(true))?;
        }

        Ok(builder)
    }

    /// `addEmptyDataGuess($class, $property, $type, $options)`: derives
    /// `empty_data` from the type of the mapped property when it refuses
    /// null. Also whether the options changed.
    fn add_empty_data_guess(
        &self,
        class: &str,
        property: &str,
        type_: &str,
        mut options: PhpArray,
    ) -> Result<(PhpArray, bool), Error> {
        let empty_data = Key::from("empty_data");
        let mapped = options
            .get(&Key::from("mapped"))
            .is_none_or(|mapped| mapped.is_null() || mapped.is_truthy());
        if options.contains_key(&empty_data) || !mapped {
            return Ok((options, false));
        }

        let property = match property_path_option(&options) {
            None => property.to_owned(),
            Some(path) => match resolve_write_property(path) {
                Some(property) => property,
                None => return Ok((options, false)),
            },
        };

        if !self.is_scalar_input(type_)? {
            return Ok((options, false));
        }

        let guess = self.empty_data_guesser.guess(class, &property);
        let guessed = !guess.is_null();
        if guessed {
            options.insert(empty_data, guess);
        }

        Ok((options, guessed))
    }

    /// `new FormFactory($registry)`.
    pub fn new(registry: FormRegistryRef) -> Arc<Self> {
        Arc::new_cyclic(|this| Self {
            this: this.clone(),
            registry,
            empty_data_guesser: EmptyDataGuesser::default(),
        })
    }

    /// `$this->registry` (read by reflection in the tests).
    pub fn registry(&self) -> &FormRegistryRef {
        &self.registry
    }

    /// `$this`, as a shared factory.
    fn this(&self) -> Result<FormFactoryRef, Error> {
        match self.this.upgrade() {
            Some(this) => Ok(this),
            None => Err(Error::new(Class::Logic, "The form factory is gone.")),
        }
    }
}

impl FormFactoryInterface for FormFactory {
    fn create_builder(
        &self,
        type_: &str,
        data: Value,
        options: PhpArray,
    ) -> Result<FormBuilderRef, Error> {
        let name = self.registry.get_type(type_)?.get_block_prefix();
        self.create_named_builder(&name, type_, data, options)
    }

    fn create_named_builder(
        &self,
        name: &str,
        type_: &str,
        data: Value,
        mut options: PhpArray,
    ) -> Result<FormBuilderRef, Error> {
        let data_key = Key::from_bytes(b"data");
        if !matches!(data, Value::Null) && !options.contains_key(&data_key) {
            options.insert(data_key, data);
        }
        let type_ = self.registry.get_type(type_)?;
        let builder = type_.create_builder(&self.this()?, name, &options)?;

        if let Some(flow_builder) = FormFlowBuilder::of(builder.as_ref()) {
            flow_builder.set_initial_options(options);
        }

        // Explicitly call buildForm() in order to be able to override either
        // createBuilder() or buildForm() in the resolved form type
        type_.build_form(builder.as_ref(), &builder.get_options())?;
        Ok(builder)
    }

    fn create_builder_for_property(
        &self,
        class: &str,
        property: &str,
        data: Value,
        options: PhpArray,
    ) -> Result<FormBuilderRef, Error> {
        let Some(guesser) = self.registry.get_type_guesser()? else {
            return self
                .create_builder_with_empty_data_guess(class, property, TEXT_TYPE, data, options);
        };

        let guess_property = property_path_option(&options)
            .and_then(resolve_write_property)
            .unwrap_or_else(|| property.to_owned());

        let type_guess = guesser.guess_type(class, &guess_property)?;
        let max_length_guess = guesser.guess_max_length(class, &guess_property)?;
        let required_guess = guesser.guess_required(class, &guess_property)?;
        let pattern_guess = guesser.guess_pattern(class, &guess_property)?;

        let type_ = type_guess
            .as_ref()
            .map_or(TEXT_TYPE, |guess| guess.get_type())
            .to_owned();
        let mut options = options;

        // the "pattern" and "maxlength" attributes are valid on text inputs only
        if self.is_text_input(&type_)? {
            if let Some(pattern) = pattern_guess.as_ref().map(|g| g.get_value())
                && !matches!(pattern, Value::Null)
            {
                options = php::array_replace_recursive(&attr("pattern", pattern), &options);
            }

            if let Some(max_length) = max_length_guess.as_ref().map(|g| g.get_value())
                && !matches!(max_length, Value::Null)
            {
                options = php::array_replace_recursive(&attr("maxlength", max_length), &options);
            }
        }

        if let Some(required_guess) = &required_guess {
            let mut required = PhpArray::new();
            required.insert(Key::from("required"), required_guess.get_value().clone());
            options = php::array_merge(&[&required, &options]);
        }

        // user options may override guessed options
        if let Some(type_guess) = &type_guess {
            let mut attrs = PhpArray::new();
            let type_guess_options = type_guess.get_options();
            let attr_key = Key::from("attr");
            if let (Some(Value::Array(guessed)), Some(Value::Array(given))) =
                (type_guess_options.get(&attr_key), options.get(&attr_key))
            {
                attrs.insert(attr_key, Value::Array(php::array_merge(&[guessed, given])));
            }

            options = php::array_merge(&[type_guess_options, &options, &attrs]);
        }

        self.create_builder_with_empty_data_guess(class, property, &type_, data, options)
    }
}
