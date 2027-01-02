//! Port of Symfony\Component\Form\FormInterface.php, with
//! ClearableErrorsInterface.php and ClickableInterface.php as default
//! methods.
//!
//! A form is a PHP object: forms are shared ([`FormRef`]) and change
//! through `&self`. Callables that take the form get it as a PHP value
//! ([`form_object`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormInterface.php ClearableErrorsInterface.php

use std::any::Any;
use std::sync::{Arc, Mutex, Weak};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use symfony_property_access::PropertyPath;

use crate::exception::Error;
use crate::form_config_interface::FormConfigRef;
use crate::form_error::FormErrorRef;
use crate::form_error_iterator::FormErrorIterator;
use crate::form_view::FormViewRef;
use crate::objects::{self, Arguments, Called};

/// A shared form.
pub type FormRef = Arc<dyn FormInterface>;

/// The child that `add()` takes: a form, or a name that the form factory
/// turns into one.
#[derive(Clone)]
pub enum Child {
    /// A form (`FormInterface`).
    Form(FormRef),
    /// A name (`string`).
    Name(String),
}

impl std::fmt::Debug for Child {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Form(form) => write!(f, "Form({:?})", form.get_name()),
            Self::Name(name) => write!(f, "Name({name:?})"),
        }
    }
}

impl From<FormRef> for Child {
    fn from(form: FormRef) -> Self {
        Self::Form(form)
    }
}

impl From<&str> for Child {
    fn from(name: &str) -> Self {
        Self::Name(name.to_owned())
    }
}

/// `FormInterface`: a form of the form tree.
pub trait FormInterface: Any + Send + Sync {
    /// `setParent($parent)`.
    ///
    /// # Errors
    ///
    /// `AlreadySubmittedException` for a submitted form;
    /// `LogicException` for a form with an empty name.
    fn set_parent(&self, parent: Option<&FormRef>) -> Result<(), Error>;

    /// `getParent()`.
    fn get_parent(&self) -> Option<FormRef>;

    /// `add($child, $type, $options)`.
    ///
    /// # Errors
    ///
    /// `AlreadySubmittedException`, `LogicException` for a simple form,
    /// what creating or mapping the child throws.
    fn add(&self, child: Child, type_: Option<&str>, options: &PhpArray) -> Result<(), Error>;

    /// `get($name)`.
    ///
    /// # Errors
    ///
    /// `OutOfBoundsException` for a name without a child.
    fn get(&self, name: &str) -> Result<FormRef, Error>;

    /// `has($name)`.
    fn has(&self, name: &str) -> bool;

    /// `remove($name)`.
    ///
    /// # Errors
    ///
    /// `AlreadySubmittedException` for a submitted form.
    fn remove(&self, name: &str) -> Result<(), Error>;

    /// `all()`: the children by name, in order.
    fn all(&self) -> Vec<(String, FormRef)>;

    /// `count()`.
    fn count(&self) -> usize {
        self.all().len()
    }

    /// `offsetExists($name)` (`isset($form[$name])`).
    fn offset_exists(&self, name: &str) -> bool {
        self.has(name)
    }

    /// `offsetGet($name)` (`$form[$name]`).
    ///
    /// # Errors
    ///
    /// `OutOfBoundsException` for a name without a child.
    fn offset_get(&self, name: &str) -> Result<FormRef, Error> {
        self.get(name)
    }

    /// `offsetSet($name, $child)` (`$form[] = $child`): the name is
    /// ignored.
    ///
    /// # Errors
    ///
    /// What `add()` throws.
    fn offset_set(&self, _name: Option<&str>, child: FormRef) -> Result<(), Error> {
        self.add(Child::Form(child), None, &PhpArray::new())
    }

    /// `offsetUnset($name)` (`unset($form[$name])`).
    ///
    /// # Errors
    ///
    /// What `remove()` throws.
    fn offset_unset(&self, name: &str) -> Result<(), Error> {
        self.remove(name)
    }

    /// `clone $form`.
    fn php_clone(&self) -> FormRef;

    /// `getErrors($deep, $flatten)`.
    ///
    /// # Errors
    ///
    /// What checking whether a child is valid throws.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "upstream's getErrors($deep, $flatten)"
    )]
    fn get_errors(&self, deep: bool, flatten: bool) -> Result<FormErrorIterator, Error>;

    /// `setData($modelData)`.
    ///
    /// # Errors
    ///
    /// `AlreadySubmittedException`, `RuntimeException`, `LogicException`,
    /// what a listener or a transformer throws.
    fn set_data(&self, model_data: Value) -> Result<(), Error>;

    /// `getData()`.
    ///
    /// # Errors
    ///
    /// `RuntimeException` when the data cannot be read; what setting the
    /// default data throws.
    fn get_data(&self) -> Result<Value, Error>;

    /// `getNormData()`.
    ///
    /// # Errors
    ///
    /// As [`FormInterface::get_data`].
    fn get_norm_data(&self) -> Result<Value, Error>;

    /// `getViewData()`.
    ///
    /// # Errors
    ///
    /// As [`FormInterface::get_data`].
    fn get_view_data(&self) -> Result<Value, Error>;

    /// `getExtraData()`.
    fn get_extra_data(&self) -> PhpArray;

    /// `getConfig()`.
    fn get_config(&self) -> FormConfigRef;

    /// `isSubmitted()`.
    fn is_submitted(&self) -> bool;

    /// `getName()`.
    fn get_name(&self) -> String;

    /// `getPropertyPath()`.
    fn get_property_path(&self) -> Option<PropertyPath>;

    /// `addError($error)`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` for a button.
    fn add_error(&self, error: FormErrorRef) -> Result<(), Error>;

    /// `isValid()`.
    ///
    /// # Errors
    ///
    /// `LogicException` for a form that is not submitted.
    fn is_valid(&self) -> Result<bool, Error>;

    /// `isRequired()`.
    fn is_required(&self) -> bool;

    /// `isDisabled()`.
    fn is_disabled(&self) -> bool;

    /// `isEmpty()`.
    ///
    /// # Errors
    ///
    /// What the `is_empty_callback` throws.
    fn is_empty(&self) -> Result<bool, Error>;

    /// `isSynchronized()`.
    fn is_synchronized(&self) -> bool;

    /// `getTransformationFailure()`.
    fn get_transformation_failure(&self) -> Option<Error>;

    /// `initialize()`.
    ///
    /// # Errors
    ///
    /// `RuntimeException` for a form with a parent; what setting the data
    /// throws.
    fn initialize(&self) -> Result<(), Error>;

    /// `handleRequest($request)`.
    ///
    /// # Errors
    ///
    /// What the request handler throws.
    fn handle_request(&self, request: &Value) -> Result<(), Error>;

    /// `submit($submittedData, $clearMissing)`.
    ///
    /// # Errors
    ///
    /// `AlreadySubmittedException`; what a listener throws.
    fn submit(&self, submitted_data: Value, clear_missing: bool) -> Result<(), Error>;

    /// `getRoot()`.
    fn get_root(&self) -> FormRef;

    /// `isRoot()`.
    fn is_root(&self) -> bool;

    /// `createView($parent)`.
    ///
    /// # Errors
    ///
    /// What the form type throws.
    fn create_view(&self, parent: Option<&FormViewRef>) -> Result<FormViewRef, Error>;

    /// `ClearableErrorsInterface::clearErrors($deep)`: `false` for a form
    /// that does not implement it.
    fn clear_errors(&self, deep: bool) -> bool {
        let _ = deep;
        false
    }

    /// `ClickableInterface::isClicked()`: `None` for a form that is not
    /// clickable.
    fn is_clicked(&self) -> Option<bool> {
        None
    }

    /// `getClickedButton()`, for forms that have the method.
    fn get_clicked_button(&self) -> Option<FormRef> {
        None
    }

    /// `method_exists($form, 'getClickedButton')`.
    fn has_clicked_button_method(&self) -> bool {
        false
    }

    /// The class name.
    fn class(&self) -> &'static str;

    /// The form as `Any`, for `instanceof`.
    fn as_any(&self) -> &dyn Any;
}

/// `ClickableInterface::class`.
pub const CLICKABLE_INTERFACE: &str = "Symfony\\Component\\Form\\ClickableInterface";

/// The form as a PHP object, for callables that take a form. The object of
/// [`form_object`] keeps the form alive. The object of [`own_form_object`]
/// does not.
#[derive(Clone)]
pub struct FormObject {
    holder: Holder,
    class: &'static str,
}

/// How a [`FormObject`] holds its form.
#[derive(Clone)]
enum Holder {
    Strong(FormRef),
    Weak(Weak<dyn FormInterface>),
}

impl FormObject {
    /// The form, while it lives.
    pub fn form(&self) -> Option<FormRef> {
        match &self.holder {
            Holder::Strong(form) => Some(Arc::clone(form)),
            Holder::Weak(form) => form.upgrade(),
        }
    }
}

impl std::fmt::Debug for FormObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = self.form().map(|form| form.get_name());
        write!(f, "{}({:?})", self.class, name.unwrap_or_default())
    }
}

impl PhpObject for FormObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let own = self.class;
        let parents: &[&str] = if own == crate::button::SUBMIT_CLASS {
            &[crate::button::CLASS, CLICKABLE_INTERFACE]
        } else if own == crate::button::FLOW_CLASS {
            &[
                crate::button::SUBMIT_CLASS,
                crate::button::CLASS,
                CLICKABLE_INTERFACE,
                crate::flow::button_flow::INTERFACE,
            ]
        } else if own == crate::flow::form_flow::CLASS {
            &[
                "Symfony\\Component\\Form\\Form",
                crate::flow::form_flow::INTERFACE,
                CLEARABLE_ERRORS_INTERFACE,
            ]
        } else if own == crate::button::CLASS {
            &[]
        } else {
            &[CLEARABLE_ERRORS_INTERFACE]
        };
        class.eq_ignore_ascii_case(own)
            || INTERFACES
                .iter()
                .any(|interface| class.eq_ignore_ascii_case(interface))
            || parents
                .iter()
                .any(|parent| class.eq_ignore_ascii_case(parent))
    }

    /// The getters an expression (`this.getParent().get("x").getData()`)
    /// calls.
    fn methods(&self) -> Vec<String> {
        FORM_OBJECT_METHODS
            .iter()
            .chain(&objects::form::METHODS)
            .map(|&method| method.to_owned())
            .collect()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::Thrown>> {
        let form = self.form()?;
        let thrown = |error: Error| error.to_thrown();
        let name = name.to_ascii_lowercase();
        Some(match name.as_str() {
            "getparent" => Ok(form.get_parent().map_or(Value::Null, |p| form_object(&p))),
            "getroot" => Ok(form_object(&form.get_root())),
            "isroot" => Ok(Value::Bool(form.is_root())),
            "get" | "has" => {
                let child = arguments
                    .first()
                    .and_then(Value::to_php_string)
                    .unwrap_or_default();
                let child = child.to_string_lossy();
                if name == "has" {
                    Ok(Value::Bool(form.has(&child)))
                } else {
                    form.get(&child).map(|c| form_object(&c)).map_err(thrown)
                }
            }
            "getdata" => form.get_data().map_err(thrown),
            "getnormdata" => form.get_norm_data().map_err(thrown),
            "getviewdata" => form.get_view_data().map_err(thrown),
            "getname" => Ok(Value::from(form.get_name())),
            "issubmitted" => Ok(Value::Bool(form.is_submitted())),
            "issynchronized" => Ok(Value::Bool(form.is_synchronized())),
            name => return objects::form::call(&form, name, Arguments(arguments)),
        })
    }

    fn offset_get(&self, offset: &Value) -> Called {
        self.call_method("offsetGet", std::slice::from_ref(offset))
    }

    fn offset_exists(&self, offset: &Value) -> Option<Result<bool, Thrown>> {
        let exists = self.call_method("offsetExists", std::slice::from_ref(offset))?;
        Some(exists.map(|exists| exists.is_truthy()))
    }

    fn offset_unset(&self, offset: &Value) -> Option<Result<(), Thrown>> {
        let unset = self.call_method("offsetUnset", std::slice::from_ref(offset))?;
        Some(unset.map(drop))
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        Some(Ok(i64::try_from(self.form()?.count()).unwrap_or(i64::MAX)))
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        let children = objects::form::children(&self.form()?);
        let children = children.iter();
        Some(Ok(children
            .map(|(name, child)| (name.to_value(), child.clone()))
            .collect()))
    }
}

/// What a form is an instance of, and a button is not.
const CLEARABLE_ERRORS_INTERFACE: &str = "Symfony\\Component\\Form\\ClearableErrorsInterface";

/// What every form is an instance of.
const INTERFACES: [&str; 5] = [
    "Symfony\\Component\\Form\\FormInterface",
    "IteratorAggregate",
    "ArrayAccess",
    "Traversable",
    "Countable",
];

/// The methods of [`FormObject`] that PHP code (expressions) calls.
const FORM_OBJECT_METHODS: [&str; 11] = [
    "getParent",
    "getRoot",
    "isRoot",
    "get",
    "has",
    "getData",
    "getNormData",
    "getViewData",
    "getName",
    "isSubmitted",
    "isSynchronized",
];

/// The PHP objects of the forms that are alive, by the address of the
/// form: a form keeps one object while any value holds it.
static FORM_OBJECTS: std::sync::LazyLock<
    Mutex<std::collections::HashMap<usize, std::sync::Weak<dyn PhpObject>>>,
> = std::sync::LazyLock::new(Default::default);

/// `$form` as a PHP value: while a value of the form lives, the form
/// gives that same (`===`) object, as PHP's form is one object.
pub fn form_object(form: &FormRef) -> Value {
    let address = Arc::as_ptr(form).cast::<()>() as usize;
    let mut objects = FORM_OBJECTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // A live object holds its form, so the address is still that form's.
    if let Some(object) = objects.get(&address).and_then(std::sync::Weak::upgrade) {
        return Value::Object(object);
    }
    objects.retain(|_, object| object.strong_count() > 0);
    let object: php2rs_compatibility_tools::value::Object =
        php2rs_compatibility_tools::value::value::new_object(FormObject {
            holder: Holder::Strong(Arc::clone(form)),
            class: form.class(),
        });
    objects.insert(address, Arc::downgrade(&object));
    Value::Object(object)
}

/// `$form` as a value that the form itself keeps, such as the root of the
/// violation in one of its errors: it does not keep the form alive, or the
/// form would never be freed. PHP's garbage collector frees such a cycle.
///
/// It is not the same (`===`) object as that of [`form_object`]. Compare the
/// forms of both with [`form_of`].
pub fn own_form_object(form: &FormRef) -> Value {
    Value::new_object(FormObject {
        holder: Holder::Weak(Arc::downgrade(form)),
        class: form.class(),
    })
}

/// The form a PHP value holds ([`form_object`]).
pub fn form_of(value: &Value) -> Option<FormRef> {
    value.as_object()?.downcast_ref::<FormObject>()?.form()
}
