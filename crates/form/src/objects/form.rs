//! The methods of a form that code which keeps PHP's shape calls, such as a
//! controller or a listener, next to those that an expression calls.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::config::config_value;
use super::{Arguments, Called, type_error};
use crate::exception::Error;
use crate::form_error::FormErrorObject;
use crate::form_interface::{Child, FormRef, form_object, form_of};
use crate::form_view::{view_object, view_of};

/// The methods of this module.
pub(crate) const METHODS: [&str; 28] = [
    "add",
    "remove",
    "all",
    "count",
    "offsetExists",
    "offsetGet",
    "offsetSet",
    "offsetUnset",
    "getIterator",
    "getErrors",
    "setData",
    "getExtraData",
    "getConfig",
    "getPropertyPath",
    "addError",
    "isValid",
    "isRequired",
    "isDisabled",
    "isEmpty",
    "getTransformationFailure",
    "initialize",
    "handleRequest",
    "submit",
    "createView",
    "clearErrors",
    "setParent",
    "isClicked",
    "getClickedButton",
];

/// A call of one of [`METHODS`].
pub(crate) fn call(form: &FormRef, name: &str, arguments: Arguments<'_>) -> Called {
    let value = match read(form, name, arguments) {
        Some(value) => value,
        None => change(form, name, arguments)?.map(|()| form_object(form)),
    };
    Some(value.map_err(|error| error.to_thrown()))
}

/// The children by name.
pub(crate) fn children(form: &FormRef) -> PhpArray {
    let mut children = PhpArray::new();
    for (name, child) in form.all() {
        children.insert(name.as_str(), form_object(&child));
    }
    children
}

/// The methods that give something else than the form.
fn read(form: &FormRef, name: &str, arguments: Arguments<'_>) -> Option<Result<Value, Error>> {
    Some(Ok(match name {
        "all" | "getiterator" => children(form).into(),
        "count" => Value::Int(i64::try_from(form.count()).unwrap_or(i64::MAX)),
        "offsetexists" => form.has(&arguments.text(0)).into(),
        "offsetget" => return Some(form.get(&arguments.text(0)).map(|form| form_object(&form))),
        "geterrors" => {
            let errors = form.get_errors(arguments.flag(0, false), arguments.flag(1, true));
            return Some(errors.map(|errors| errors.to_value()));
        }
        "getextradata" => form.get_extra_data().into(),
        "getconfig" => config_value(&form.get_config()),
        "getpropertypath" => form
            .get_property_path()
            .map_or(Value::Null, Value::new_object),
        "isvalid" => return Some(form.is_valid().map(Value::from)),
        "isrequired" => form.is_required().into(),
        "isdisabled" => form.is_disabled().into(),
        "isempty" => return Some(form.is_empty().map(Value::from)),
        "gettransformationfailure" => form
            .get_transformation_failure()
            .map_or(Value::Null, |failure| failure.to_value()),
        "createview" => {
            let parent = view_of(&arguments.get(0));
            return Some(
                form.create_view(parent.as_ref())
                    .map(|view| view_object(&view)),
            );
        }
        "isclicked" => form.is_clicked()?.into(),
        "getclickedbutton" if form.has_clicked_button_method() => form
            .get_clicked_button()
            .map_or(Value::Null, |button| form_object(&button)),
        _ => return None,
    }))
}

/// The methods that give the form.
fn change(form: &FormRef, name: &str, arguments: Arguments<'_>) -> Option<Result<(), Error>> {
    Some(match name {
        "add" => {
            let child = form_of(&arguments.get(0))
                .map_or_else(|| Child::Name(arguments.text(0)), Child::Form);
            let type_ = arguments.optional_text(1);
            form.add(child, type_.as_deref(), &arguments.array(2))
        }
        "offsetset" => form.offset_set(None, form_of(&arguments.get(1))?),
        "remove" | "offsetunset" => form.remove(&arguments.text(0)),
        "setdata" => form.set_data(arguments.get(0)),
        "adderror" => {
            let error = arguments.get(0);
            let known = error
                .as_object()
                .and_then(|error| error.downcast_ref::<FormErrorObject>());
            match known {
                Some(error) => form.add_error(error.0.clone()),
                None => Err(type_error(
                    "Symfony\\Component\\Form\\Form::addError",
                    (0, "error"),
                    "Symfony\\Component\\Form\\FormError",
                    &error,
                )
                .into()),
            }
        }
        "initialize" => form.initialize(),
        "handlerequest" => form.handle_request(&arguments.get(0)),
        "submit" => form.submit(arguments.get(0), arguments.flag(1, true)),
        "setparent" => form.set_parent(form_of(&arguments.get(0)).as_ref()),
        "clearerrors" => {
            form.clear_errors(arguments.flag(0, false));
            Ok(())
        }
        _ => return None,
    })
}
