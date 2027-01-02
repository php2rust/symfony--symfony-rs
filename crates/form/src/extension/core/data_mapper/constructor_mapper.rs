//! Port of Symfony\Component\Form\Extension\Core\DataMapper\ConstructorMapper.php:
//! passes the data of forms to the constructor of the class they are
//! mapped to.
//!
//! A promoted readonly property cannot be written once the object exists,
//! so the data of the form mapped to it has to go through the constructor.
//!
//! The class is read from the declared classes
//! ([`crate::class_reflection`]); the constructor of a class that is not
//! declared there is taken to need no arguments.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataMapper/ConstructorMapper.php

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::reflection::{
    ParameterInfo, ParameterKind, PropertyInfo, Visibility, engine,
};
use php2rs_compatibility_tools::value::{Object, Value};
use symfony_property_access::PropertyPathInterface;
use symfony_property_info::extractor::reflection_extractor::ReflectionExtractor;
use symfony_property_info::{Context, WriteType};

use crate::class_reflection::ReflectionClass;
use crate::exception::{Class, Error, MissingConstructorArguments};
use crate::form::inherit_data_aware;
use crate::form_interface::FormRef;
use crate::php;
use crate::util::empty_data_guesser::write_info_extractor;

/// `getConstructor($class)`: what the mapper knows of a class.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the entries of upstream's array"
)]
struct Constructor {
    parameters: Vec<ParameterInfo>,
    promoted: Vec<PropertyInfo>,
    readonly: Vec<PropertyInfo>,
    /// The optional parameters whose property can be written without the
    /// constructor.
    writable: Vec<String>,
    required: bool,
    replaceable: bool,
}

/// The forms by the property they are mapped to.
type MappedForms = Vec<(String, FormRef)>;

fn mapped_form<'a>(forms: &'a MappedForms, name: &str) -> Option<&'a FormRef> {
    forms
        .iter()
        .find(|(property, _)| property == name)
        .map(|(_, form)| form)
}

fn property<'a>(properties: &'a [PropertyInfo], name: &str) -> Option<&'a PropertyInfo> {
    properties.iter().find(|property| property.name == name)
}

/// `instantiate($class, $form)`: an instance of the class from the data of
/// the children of the form.
///
/// The constructor is called without arguments when none of them is
/// required or a promoted readonly property.
///
/// # Errors
///
/// `MissingConstructorArgumentsException` when a field gives no value for
/// a required argument, `LogicException` when no field matches one; what
/// the constructor throws.
pub fn instantiate(class: &str, form: &FormRef) -> Result<Value, Error> {
    let constructor = ReflectionClass::new(class).map(|class| constructor(&class));
    let Some(constructor) = constructor.filter(|c| c.required || !c.readonly.is_empty()) else {
        return php::new_instance(class);
    };

    let children = form.all().into_iter().map(|(_, child)| child);
    let forms = mapped_forms(&inherit_data_aware(children));
    let class = class.trim_start_matches('\\');
    php::new_instance_args(class, &arguments(class, &constructor, &forms, None)?)
}

/// `mapFormsToObject($forms, $data)`: creates the object again when the
/// data of a form mapped to one of its promoted readonly properties
/// changed. Gives the forms whose data remains to be written to the
/// object.
///
/// The object is created again only when its constructor promotes all its
/// properties, so that no state is lost.
///
/// # Errors
///
/// As [`instantiate`].
pub fn map_forms_to_object(forms: &[FormRef], data: &mut Value) -> Result<Vec<FormRef>, Error> {
    let Some(object) = data.as_object().cloned() else {
        return Ok(forms.to_vec());
    };
    let Some(constructor) = ReflectionClass::of_object(&object)
        .map(|class| constructor(&class))
        .filter(|constructor| !constructor.readonly.is_empty())
    else {
        return Ok(forms.to_vec());
    };

    let mapped = mapped_forms(forms);
    let mut readonly_forms: Vec<&FormRef> = Vec::new();
    let mut changed = false;

    for property in &constructor.readonly {
        let Some(form) = mapped_form(&mapped, &property.name) else {
            continue;
        };

        readonly_forms.push(form);

        if !changed
            && has_submitted_data(form)
            && let Some(parameter) = constructor
                .parameters
                .iter()
                .find(|parameter| parameter.name == property.name)
        {
            changed = match (
                resolve_argument(parameter, form)?,
                property_value(&object, property)?,
            ) {
                (Some(argument), Some(value)) => !is_same(&argument, &value),
                _ => true,
            };
        }
    }

    if readonly_forms.is_empty() {
        return Ok(forms.to_vec());
    }

    if changed {
        if !constructor.replaceable {
            return Ok(forms.to_vec());
        }

        let class = object.class().to_owned();
        let arguments = arguments(&class, &constructor, &mapped, Some(&object))?;
        *data = php::new_instance_args(&class, &arguments)?;
    }

    Ok(forms
        .iter()
        .filter(|form| !readonly_forms.iter().any(|other| Arc::ptr_eq(form, other)))
        .cloned()
        .collect())
}

/// `getMappedForms($forms)`.
fn mapped_forms(forms: &[FormRef]) -> MappedForms {
    let mut mapped: MappedForms = Vec::new();

    for form in forms {
        let config = form.get_config();

        if !config.get_mapped() || !config.get_option("setter", Value::Null).is_null() {
            continue;
        }

        if let Some(path) = form.get_property_path()
            && let Some(name) = lone_property(&path)
        {
            match mapped.iter_mut().find(|(property, _)| *property == name) {
                Some(entry) => entry.1 = Arc::clone(form),
                None => mapped.push((name, Arc::clone(form))),
            }
        }
    }

    mapped
}

/// The element of a path that is one property.
pub(crate) fn lone_property(path: &dyn PropertyPathInterface) -> Option<String> {
    if path.get_length() != 1 || !path.is_property(0).unwrap_or(false) {
        return None;
    }
    path.get_element(0).ok()
}

/// `getArguments($class, $constructor, $forms, $previous)`.
fn arguments(
    class: &str,
    constructor: &Constructor,
    forms: &MappedForms,
    previous: Option<&Object>,
) -> Result<Vec<Value>, Error> {
    let mut arguments = Vec::new();
    let mut missing: Vec<&str> = Vec::new();
    let mut empty_forms = Vec::new();

    for parameter in &constructor.parameters {
        let name = parameter.name.as_str();
        // the data mapper writes these properties once the object is created
        let form = mapped_form(forms, name)
            .filter(|_| !constructor.writable.iter().any(|writable| writable == name));

        let previous_value = match (previous, property(&constructor.promoted, name)) {
            (Some(previous), Some(property)) => property_value(previous, property)?,
            _ => None,
        };
        let argument = match form {
            Some(form) if has_submitted_data(form) => resolve_argument(parameter, form)?,
            _ if previous_value.is_some() => previous_value,
            _ if parameter.default.is_some() => parameter.default.clone(),
            None => {
                return Err(Error::new(
                    Class::Logic,
                    format!(
                        "Cannot create \"{class}\": no mapped field matches the \"${name}\" argument of its constructor.{}",
                        if previous.is_some() {
                            ""
                        } else {
                            " Add such a field or set the \"empty_data\" option."
                        }
                    ),
                ));
            }
            // a disabled or unsubmitted field provides its data
            Some(form) if form.is_synchronized() => resolve_argument(parameter, form)?,
            Some(_) => None,
        };
        if let Some(argument) = argument {
            arguments.push(argument);
            continue;
        }

        missing.push(name);

        // an unsynchronized field reports its own error
        if let Some(form) = form.filter(|form| form.is_synchronized()) {
            empty_forms.push((name.to_owned(), Arc::clone(form)));
        }
    }

    if !missing.is_empty() {
        return Err(Error::new(
            Class::MissingConstructorArguments(Box::new(MissingConstructorArguments {
                class: class.to_owned(),
                empty_forms,
                invalid_message: crate::exception::InvalidMessage::default(),
            })),
            format!(
                "No value was submitted for the \"${}\" argument{} of \"{class}::__construct()\".",
                missing.join("\", \"$"),
                if missing.len() > 1 { "s" } else { "" }
            ),
        ));
    }

    Ok(arguments)
}

/// `hasSubmittedData($form)`.
fn has_submitted_data(form: &FormRef) -> bool {
    form.is_submitted() && form.is_synchronized() && !form.is_disabled()
}

/// `resolveArgument($parameter, $form, $argument)`: the argument that the
/// data of a field provides to a parameter.
///
/// An empty field leaves a non-nullable parameter to its default value, or
/// provides no argument when there is none.
fn resolve_argument(parameter: &ParameterInfo, form: &FormRef) -> Result<Option<Value>, Error> {
    let argument = form.get_data()?;
    if !argument.is_null()
        || parameter
            .ty
            .as_ref()
            .is_none_or(php2rs_compatibility_tools::value::reflection::Type::allows_null)
    {
        return Ok(Some(argument));
    }
    Ok(parameter.default.clone())
}

/// `isSame($value, $previous)`: date fields create a new instance on each
/// submission, so dates are compared by value like `PropertyPathAccessor`
/// does.
fn is_same(value: &Value, previous: &Value) -> bool {
    value.identical(previous)
        || (php::instance_of(value, "DateTimeInterface")
            && php2rs_compatibility_tools::value::compare::loose_equals(value, previous))
}

/// `$property->isInitialized($object) ? $property->getValue($object)`:
/// the value of a property of any visibility.
fn property_value(object: &Object, property: &PropertyInfo) -> Result<Option<Value>, Error> {
    if property.hooks.has_get() {
        return engine::read_property(object, &property.name)
            .map(Some)
            .map_err(Error::php);
    }
    match object.property_store() {
        Some(store) => Ok(store.get(&property.name)),
        None => object
            .try_property(property.name.as_bytes())
            .map_err(Error::php),
    }
}

/// `isWritable($class, $property)`: whether a property can be written
/// without the constructor, by its mutators or directly.
fn is_writable(class: &ReflectionClass, property: &str) -> bool {
    static WRITE_INFO_EXTRACTOR: LazyLock<ReflectionExtractor> =
        LazyLock::new(write_info_extractor);

    let context = Context {
        enable_getter_setter_extraction: Some(true),
        enable_constructor_extraction: Some(false),
        ..Context::default()
    };
    let Ok(write_info) = WRITE_INFO_EXTRACTOR.write_info(&class.info, property, &context) else {
        return false;
    };

    match write_info.get_type() {
        WriteType::AdderAndRemover => true,
        WriteType::Method | WriteType::Property => write_info
            .get_visibility()
            .is_ok_and(|visibility| visibility == Visibility::Public),
        _ => false,
    }
}

/// `getConstructor($class)`.
fn constructor(class: &ReflectionClass) -> Constructor {
    let mut constructor = Constructor {
        parameters: Vec::new(),
        promoted: Vec::new(),
        readonly: Vec::new(),
        writable: Vec::new(),
        required: false,
        replaceable: true,
    };
    let Some(method) = class.info.constructor().filter(|method| method.is_public()) else {
        return constructor;
    };
    let declaring = if method.class.eq_ignore_ascii_case(&class.info.name) {
        Some(class.clone())
    } else {
        ReflectionClass::new(&method.class)
    };

    for parameter in &method.parameters {
        if parameter.kind == ParameterKind::Variadic {
            break;
        }

        constructor.required |= parameter.kind == ParameterKind::Required;
        constructor.parameters.push(parameter.clone());

        if let Some(declaring) = &declaring
            && let Some(property) = declaring
                .info
                .get_property(&parameter.name)
                // a property of the same name that a parent class promotes is not promoted here
                .filter(|property| {
                    property.class.eq_ignore_ascii_case(&declaring.info.name)
                        && declaring.is_promoted(property)
                })
        {
            if !property.is_virtual() || property.hooks.has_get() {
                constructor.promoted.push(property.clone());
            }

            if property.is_readonly() {
                constructor.readonly.push(property.clone());
            }
        }

        if parameter.default.is_some()
            && property(&constructor.readonly, &parameter.name).is_none()
            && is_writable(class, &parameter.name)
        {
            constructor.writable.push(parameter.name.clone());
        }
    }

    // only the properties promoted by this constructor can be passed back
    // to it
    let promoted = &constructor.promoted;
    let mut reflector = Some(class.clone());
    constructor.replaceable = loop {
        let Some(current) = reflector else {
            break true;
        };
        let foreign = current.info.properties.iter().any(|p| {
            p.class.eq_ignore_ascii_case(&current.info.name)
                && !p.is_static()
                && !p.is_virtual()
                && !property(promoted, &p.name)
                    .is_some_and(|promoted| promoted.class.eq_ignore_ascii_case(&p.class))
        });
        if foreign {
            break false;
        }
        reflector = current.parent();
    };

    constructor
}
