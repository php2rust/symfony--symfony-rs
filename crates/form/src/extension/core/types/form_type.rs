//! Port of Symfony\Component\Form\Extension\Core\Type\FormType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/FormType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::{DefaultValue, OptionsResolver};
use symfony_property_access::PropertyPath;

use super::{array_option, base_type, option, resolver_error};
use crate::callable::Callable;
use crate::choice_list::factory::property_access_decorator::PropertyAccessorRef;
use crate::data_mapper_interface::DataMapperRef;
use crate::exception::{Class, Error};
use crate::extension::core::data_accessor::{
    CallbackAccessor, ChainAccessor, PropertyPathAccessor,
};
use crate::extension::core::data_mapper::{DataMapper, constructor_mapper};
use crate::extension::core::event_listener::TrimListener;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_interface::{FormRef, form_of};
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::{FormViewRef, view_of};
use crate::php;

/// `FormType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType";

/// `FormType`: the root of every form type.
pub struct FormType {
    data_mapper: DataMapperRef,
}

impl std::fmt::Debug for FormType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormType").finish_non_exhaustive()
    }
}

impl Default for FormType {
    fn default() -> Self {
        Self::new(None)
    }
}

impl FormType {
    /// `new FormType($propertyAccessor)`.
    pub fn new(property_accessor: Option<PropertyAccessorRef>) -> Self {
        let property_path_accessor = PropertyPathAccessor::new(property_accessor);
        Self {
            data_mapper: Arc::new(DataMapper::new(Some(Arc::new(ChainAccessor::new(vec![
                Arc::new(CallbackAccessor),
                Arc::new(property_path_accessor),
            ]))))),
        }
    }
}

/// The `property_path` option (`string|PropertyPathInterface|null`) as
/// `setPropertyPath()` takes it.
fn property_path(value: &Value) -> Result<Option<PropertyPath>, Error> {
    match value {
        Value::Null => Ok(None),
        Value::Object(object) => match object.downcast_ref::<PropertyPath>() {
            Some(path) => Ok(Some(path.clone())),
            None => Err(Error::unexpected_type(
                value,
                "string|PropertyPathInterface|null",
            )),
        },
        _ => {
            let path = php::string_cast(value)?;
            PropertyPath::new(&path.to_string_lossy())
                .map(Some)
                .map_err(|e| Error::php(e.to_thrown()))
        }
    }
}

/// `(string) $option`.
fn string_option(options: &PhpArray, name: &str) -> Result<String, Error> {
    Ok(php::string_cast(&option(options, name))?
        .to_string_lossy()
        .into_owned())
}

/// `$options[$name]` as an optional callable.
fn callable_option(options: &PhpArray, name: &str) -> Option<Callable> {
    Callable::from_value(&option(options, name))
}

/// The form a callable's first argument holds.
fn form_argument(arguments: &[Value]) -> Result<FormRef, Error> {
    arguments.first().and_then(form_of).ok_or_else(|| {
        Error::php(php2rs_compatibility_tools::value::Thrown::new(
            "TypeError",
            "The closure expects a Symfony\\Component\\Form\\FormInterface.",
            0,
        ))
    })
}

/// `FormType`'s `$emptyData` closure: derived from the `data_class` option.
fn empty_data() -> DefaultValue {
    DefaultValue::lazy(|options| {
        let class = options.offset_get("data_class")?;

        if let Value::String(class) = class {
            let class = class.to_string_lossy().into_owned();
            return Ok(Callable::new(move |arguments| {
                let form = form_argument(arguments)?;
                if form.is_empty()? && !form.is_required() {
                    Ok(Value::Null)
                } else {
                    constructor_mapper::instantiate(&class, &form)
                }
            })
            .to_value());
        }

        Ok(Callable::new(|arguments| {
            let form = form_argument(arguments)?;
            Ok(if form.get_config().get_compound() {
                Value::Array(PhpArray::new())
            } else {
                Value::from("")
            })
        })
        .to_value())
    })
    .declared(php::closure_declaration(
        CLASS,
        "Extension/Core/Type/FormType.php",
        (137, 145),
        &[(php::OPTIONS, "options")],
    ))
}

/// `resolveFormId($view, $form)`: fills the `form_id` view variable of a
/// root form and points the descendants that use the `form_attr` option
/// at it.
///
/// The option can sit on any descendant, so the id is only known once the
/// whole view tree exists, which is what `finishView()` guarantees.
fn resolve_form_id(view: &FormViewRef, form: &FormRef) -> Result<(), Error> {
    let root_form_attr = form.get_config().get_option("form_attr", Value::Null);
    let mut identifier = None;
    let mut referencing = Vec::new();

    collect_form_attr(
        view,
        form,
        root_form_attr.is_truthy(),
        &mut identifier,
        &mut referencing,
    );

    // the id is only worth rendering on the <form> element once something points at it, so
    // that forms that do not use "form_attr" keep the markup they had
    if referencing.is_empty() {
        return Ok(());
    }

    // a string "form_attr" on the root already went into vars["id"], and it wins over the one
    // of a descendant
    let id = view.var("id");
    if is_non_empty_string(&root_form_attr) {
        identifier = Some(id.clone());
    }

    // an explicit id is the one the theme renders, and a string "form_attr" is an identifier
    // the application chose for that very purpose, so only an id derived from the form name
    // needs a prefix to tell it apart from the id of the element wrapping the fields
    let explicit_id = match view.var("attr") {
        Value::Array(attr) => attr.get(&Key::from("id")).cloned(),
        _ => None,
    };
    let form_id = match explicit_id.filter(is_non_empty_string).or(identifier) {
        Some(form_id) => form_id,
        None if is_non_empty_string(&id) => {
            Value::from(format!("form_{}", php::string_cast(&id)?.to_string_lossy()))
        }
        None => {
            return Err(Error::new(
                Class::Logic,
                "\"form_attr\" option must be a string identifier on root form when it has no id.",
            ));
        }
    };

    view.set_var("form_id", form_id.clone());

    for child in referencing {
        child.with_vars(|vars| {
            let key = Key::from("attr");
            let mut attr = match vars.get(&key) {
                Some(Value::Array(attr)) => attr.clone(),
                _ => PhpArray::new(),
            };
            attr.insert(Key::from("form"), form_id.clone());
            vars.insert(key, Value::Array(attr));
        });
    }
    Ok(())
}

/// `\is_string($value) && '' !== $value`.
fn is_non_empty_string(value: &Value) -> bool {
    matches!(value, Value::String(string) if !string.as_bytes().is_empty())
}

/// `collectFormAttr($view, $form, $all, $identifier, $referencing)`.
fn collect_form_attr(
    view: &FormViewRef,
    form: &FormRef,
    all: bool,
    identifier: &mut Option<Value>,
    referencing: &mut Vec<FormViewRef>,
) {
    let mut children: Vec<(FormViewRef, FormRef)> = form
        .all()
        .into_iter()
        .filter_map(|(name, child)| Some((view.offset_get(&name)?, child)))
        .collect();

    // the prototypes of a collection are not among its children
    let config = form.get_config();
    children.extend(
        view_of(&view.var("prototype"))
            .zip(form_of(&config.get_attribute("prototype", Value::Null))),
    );
    if let (Value::Array(views), Value::Array(prototypes)) = (
        view.var("prototypes"),
        config.get_attribute("prototypes", Value::Null),
    ) {
        children.extend(prototypes.iter().filter_map(|(name, prototype)| {
            Some((views.get(name).and_then(view_of)?, form_of(prototype)?))
        }));
    }

    for (child_view, child) in children {
        let form_attr = child
            .get_config()
            .get_option("form_attr", Value::Bool(false));

        if all || form_attr.is_truthy() {
            referencing.push(Arc::clone(&child_view));
        }

        if identifier.is_none() && is_non_empty_string(&form_attr) {
            *identifier = Some(form_attr);
        }

        collect_form_attr(&child_view, &child, all, identifier, referencing);
    }
}

impl FormTypeInterface for FormType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn get_parent(&self) -> Option<String> {
        None
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        base_type::configure_options(resolver)?;

        (|| {
            // Derive "data_class" option from passed "data" object
            let data_class = DefaultValue::lazy(|options| {
                if options.offset_exists("data")?
                    && let Value::Object(object) = options.offset_get("data")?
                {
                    return Ok(Value::from(object.class()));
                }
                Ok(Value::Null)
            });

            // Derive "empty_data" closure from "data_class" option
            let empty_data = empty_data();

            // Wrap "post_max_size_message" in a closure to translate it lazily
            let upload_max_size_message = DefaultValue::lazy(|options| {
                let post_max_size_message = options.offset_get("post_max_size_message")?;

                Ok(Callable::new(move |_| Ok(post_max_size_message.clone())).to_value())
            });

            // For any form that is not represented by a single HTML control,
            // errors should bubble up by default
            let error_bubbling = DefaultValue::lazy(|options| {
                Ok(Value::Bool(
                    options.offset_get("compound")?.is_truthy()
                        && !options.offset_get("inherit_data")?.is_truthy(),
                ))
            });

            // If data is given, the form is locked to that data
            // (independent of its value)
            resolver.set_defined(["data"])?;

            resolver.set_defaults([
                ("data_class", data_class),
                ("empty_data", empty_data),
                ("trim", DefaultValue::from(true)),
                ("required", DefaultValue::from(true)),
                ("property_path", DefaultValue::from(Value::Null)),
                ("mapped", DefaultValue::from(true)),
                ("by_reference", DefaultValue::from(true)),
                ("error_bubbling", error_bubbling),
                ("label_attr", DefaultValue::from(PhpArray::new())),
                ("inherit_data", DefaultValue::from(false)),
                ("compound", DefaultValue::from(true)),
                ("method", DefaultValue::from("POST")),
                // According to RFC 2396 (http://www.ietf.org/rfc/rfc2396.txt)
                // section 4.2., empty URIs are considered same-document references
                ("action", DefaultValue::from("")),
                (
                    "post_max_size_message",
                    DefaultValue::from(
                        "The uploaded file was too large. Please try to upload a smaller file.",
                    ),
                ),
                ("upload_max_size_message", upload_max_size_message), // internal
                ("allow_file_upload", DefaultValue::from(false)),
                ("allow_array_submission", DefaultValue::from(false)),
                ("help", DefaultValue::from(Value::Null)),
                ("help_attr", DefaultValue::from(PhpArray::new())),
                ("help_html", DefaultValue::from(false)),
                ("help_translation_parameters", DefaultValue::from(PhpArray::new())),
                ("invalid_message", DefaultValue::from("This value is not valid.")),
                ("invalid_message_parameters", DefaultValue::from(PhpArray::new())),
                ("is_empty_callback", DefaultValue::from(Value::Null)),
                ("getter", DefaultValue::from(Value::Null)),
                ("setter", DefaultValue::from(Value::Null)),
            ])?;

            resolver.set_allowed_types("label_attr", "array")?;
            resolver.set_allowed_types("action", "string")?;
            resolver.set_allowed_types("upload_max_size_message", ["callable"])?;
            resolver.set_allowed_types(
                "help",
                ["string", "null", base_type::TRANSLATABLE_INTERFACE],
            )?;
            resolver.set_allowed_types("help_attr", "array")?;
            resolver.set_allowed_types("help_html", "bool")?;
            resolver.set_allowed_types("is_empty_callback", ["null", "callable"])?;
            resolver.set_allowed_types("getter", ["null", "callable"])?;
            resolver.set_allowed_types("setter", ["null", "callable"])?;

            resolver.set_info(
                "getter",
                "A callable that accepts two arguments (the view data and the current form field) and must return a value.",
            )?;
            resolver.set_info(
                "setter",
                "A callable that accepts three arguments (a reference to the view data, the submitted value and the current form field).",
            )?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        base_type::build_form(builder, options)?;

        let is_data_option_set = options.contains_key(&Key::from("data"));
        let compound = option(options, "compound").is_truthy();

        builder.set_required(option(options, "required").is_truthy())?;
        builder.set_error_bubbling(option(options, "error_bubbling").is_truthy())?;
        builder.set_empty_data(option(options, "empty_data"))?;
        builder.set_property_path(property_path(&option(options, "property_path"))?)?;
        builder.set_mapped(option(options, "mapped").is_truthy())?;
        builder.set_by_reference(option(options, "by_reference").is_truthy())?;
        builder.set_inherit_data(option(options, "inherit_data").is_truthy())?;
        builder.set_compound(compound)?;
        builder.set_data(if is_data_option_set {
            option(options, "data")
        } else {
            Value::Null
        })?;
        builder.set_data_locked(is_data_option_set)?;
        builder.set_data_mapper(compound.then(|| Arc::clone(&self.data_mapper)))?;
        builder.set_method(&string_option(options, "method")?)?;
        builder.set_action(&string_option(options, "action")?)?;

        if option(options, "trim").is_truthy() {
            builder.add_event_subscriber(Arc::new(TrimListener))?;
        }

        builder.set_is_empty_callback(callable_option(options, "is_empty_callback"))?;
        Ok(())
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        base_type::build_view(view, form, options)?;

        let name = form.get_name();
        let mut help_translation_parameters = array_option(options, "help_translation_parameters");

        if let Some(parent) = view.parent() {
            if name.is_empty() {
                return Err(Error::new(
                    Class::Logic,
                    "Form node with empty name can be used only as root form node.",
                ));
            }

            // Complex fields are read-only if they themselves or their parents are.
            let readonly = Key::from("readonly");
            let parent_readonly = match parent.var("attr") {
                Value::Array(attr) => attr.get(&readonly).cloned(),
                _ => None,
            };
            view.with_vars(|vars| {
                let attr_key = Key::from("attr");
                let mut attr = match vars.get(&attr_key) {
                    Some(Value::Array(attr)) => attr.clone(),
                    _ => PhpArray::new(),
                };
                let own_set = attr
                    .get(&readonly)
                    .is_some_and(|value| !matches!(value, Value::Null));
                if !own_set
                    && parent_readonly
                        .as_ref()
                        .is_some_and(|value| !matches!(value, Value::Null | Value::Bool(false)))
                {
                    attr.insert(readonly.clone(), Value::Bool(true));
                    vars.insert(attr_key, Value::Array(attr));
                }
            });

            if !php::instance_of(&option(options, "help"), base_type::TRANSLATABLE_INTERFACE) {
                let parent_parameters = match parent.var("help_translation_parameters") {
                    Value::Array(parameters) => parameters,
                    _ => PhpArray::new(),
                };
                help_translation_parameters =
                    php::array_merge(&[&parent_parameters, &help_translation_parameters]);
            }
        }

        let form_config = form.get_config();
        let submitted = form.is_submitted();
        let mut vars = PhpArray::new();
        let mut set = |name: &str, value: Value| vars.insert(Key::from(name), value);
        set("errors", form.get_errors(false, true)?.to_value());
        set(
            "valid",
            Value::Bool(if submitted { form.is_valid()? } else { true }),
        );
        set("value", form.get_view_data()?);
        set("data", form.get_norm_data()?);
        set("required", Value::Bool(form.is_required()));
        set("label_attr", option(options, "label_attr"));
        set("help", option(options, "help"));
        set("help_attr", option(options, "help_attr"));
        set("help_html", option(options, "help_html"));
        set(
            "help_translation_parameters",
            Value::Array(help_translation_parameters),
        );
        set("compound", Value::Bool(form_config.get_compound()));
        set("method", Value::from(form_config.get_method()?));
        set("action", Value::from(form_config.get_action()?));
        set("submitted", Value::Bool(submitted));
        view.with_vars(|current| *current = php::array_replace(current, &[&vars]));
        Ok(())
    }

    fn finish_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        let multipart = view
            .children()
            .iter()
            .any(|(_, child)| child.var("multipart").is_truthy());

        view.set_var("multipart", Value::Bool(multipart));

        if view.parent().is_none() {
            resolve_form_id(view, form)?;
        }
        Ok(())
    }

    fn get_block_prefix(&self) -> String {
        "form".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
