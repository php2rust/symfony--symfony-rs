//! A constraint class of an application whose objects are PHP values: PHP
//! code declares it with `class CartItemAvailability extends Constraint`,
//! and a program with [`register_class`]. An [`ObjectConstraint`] calls the
//! object's `validatedBy()` and `getTargets()`, and the constraint's
//! validator gets the object.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::args::Parameter;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value, args};

use crate::ConstraintRef;
use crate::constraint::{Constraint, ConstraintBase, Target, Targets, is_constraint_class};
use crate::constraints::arguments::Arguments;
use crate::exception::Error;

/// An object of an application's own class as a constraint.
///
/// The groups are kept here and not in the object, because the metadata of
/// a class adds its implicit group to them: whoever gets the constraint as
/// a PHP value reads these groups.
#[derive(Debug, Clone)]
pub struct ObjectConstraint {
    object: Object,
    base: ConstraintBase,
    validated_by: String,
    targets: Targets,
}

/// The result of a method that the object has, `None` when it has none.
fn call(object: &Object, method: &str) -> Result<Option<Value>, Error> {
    let result = object.call_method(method, &[]).transpose();
    result.map_err(Error::php)
}

fn text(value: &Value) -> String {
    let text = value.to_php_string().unwrap_or_default();
    text.to_string_lossy().into_owned()
}

fn target(value: &Value) -> Option<Target> {
    [Target::Class, Target::Property]
        .into_iter()
        .find(|target| text(value) == target.as_str())
}

impl ObjectConstraint {
    /// The constraint `object`, whose class extends `Constraint`.
    ///
    /// # Errors
    ///
    /// What `validatedBy()` or `getTargets()` throws.
    pub fn new(object: Object) -> Result<Self, Error> {
        let groups = object.property(b"groups");
        let groups = groups.as_ref().and_then(Value::as_array);
        let groups = groups.map(|groups| groups.values().map(text).collect());
        let payload = object.property(b"payload").unwrap_or_default();
        let validated_by = call(&object, "validatedBy")?.map_or_else(
            || format!("{}Validator", object.class()),
            |name| text(&name),
        );
        let targets = match call(&object, "getTargets")? {
            Some(Value::Array(list)) => Targets::List(list.values().filter_map(target).collect()),
            one => Targets::One(one.as_ref().and_then(target).unwrap_or(Target::Property)),
        };
        Ok(Self {
            object,
            base: ConstraintBase::new(groups, payload),
            validated_by,
            targets,
        })
    }

    /// The constraint that `value` is, when its class extends `Constraint`.
    pub(crate) fn of(value: &Value) -> Option<Result<ConstraintRef, Error>> {
        let object = value.as_object()?;
        object
            .instance_of(crate::constraint::CLASS)
            .then(|| Ok(Arc::new(Self::new(Arc::clone(object))?) as ConstraintRef))
    }

    /// The object of the application.
    pub const fn object(&self) -> &Object {
        &self.object
    }
}

impl PhpObject for ObjectConstraint {
    fn class(&self) -> &str {
        self.object.class()
    }

    fn properties(&self) -> PhpArray {
        let mut properties = self.object.properties();
        if let Some(groups) = self.base.explicit_groups() {
            let groups = PhpArray::list(groups.into_iter().map(Value::from));
            properties.insert("groups", groups.into());
        } else {
            properties.remove(&Key::from("groups"));
        }
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        is_constraint_class(class) || self.object.instance_of(class)
    }

    fn methods(&self) -> Vec<String> {
        self.object.methods()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.object.call_method(name, arguments)
    }

    fn method_parameters(&self, name: &str) -> Option<Vec<Parameter>> {
        self.object.method_parameters(name)
    }

    /// `$constraint->groups` is `['Default']` when nobody gave groups.
    fn property(&self, name: &[u8]) -> Option<Value> {
        if name == b"groups" {
            let groups = self.base.groups().into_iter().map(Value::from);
            return Some(PhpArray::list(groups).into());
        }
        self.object.property(name)
    }
}

impl Constraint for ObjectConstraint {
    fn base(&self) -> &ConstraintBase {
        &self.base
    }

    fn validated_by(&self) -> String {
        self.validated_by.clone()
    }

    fn get_targets(&self) -> Targets {
        self.targets.clone()
    }

    fn constraint_eq(&self, other: &dyn Constraint) -> bool {
        other.downcast_ref::<Self>().is_some_and(|other| {
            self.class() == other.class() && self.properties() == other.properties()
        })
    }

    fn clone_constraint(&self) -> ConstraintRef {
        Arc::new(self.clone())
    }
}

/// Makes an object of a class from the arguments of its constructor.
type Construct = dyn Fn(&[Value]) -> Result<Value, Thrown> + Send + Sync;

/// A class given to [`register_class`].
#[derive(Clone)]
struct RegisteredClass {
    class: String,
    parameters: Vec<Parameter>,
    construct: Arc<Construct>,
}

static CLASSES: LazyLock<RwLock<HashMap<String, RegisteredClass>>> = LazyLock::new(RwLock::default);

fn key(class: &str) -> String {
    class.trim_start_matches('\\').to_ascii_lowercase()
}

fn registered(class: &str) -> Option<RegisteredClass> {
    let classes = CLASSES.read().unwrap_or_else(PoisonError::into_inner);
    classes.get(&key(class)).cloned()
}

/// Adds the constraint class `class` of an application, so that mapping
/// files and attributes can name it: `construct` makes the object from the
/// arguments of a constructor with the parameters `parameters`.
pub fn register_class(
    class: &str,
    parameters: Vec<Parameter>,
    construct: impl Fn(&[Value]) -> Result<Value, Thrown> + Send + Sync + 'static,
) {
    let registered = RegisteredClass {
        class: class.trim_start_matches('\\').to_owned(),
        parameters,
        construct: Arc::new(construct),
    };
    CLASSES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key(class), registered);
}

/// The names of the constructor's parameters of a class given to
/// [`register_class`].
pub(crate) fn parameter_names(class: &str) -> Option<Vec<String>> {
    let parameters = registered(class)?.parameters;
    Some(parameters.into_iter().map(|one| one.name).collect())
}

/// `new $class(...$arguments)` for a class given to [`register_class`].
pub(crate) fn new_object(
    class: &str,
    arguments: &Arguments,
) -> Option<Result<ConstraintRef, Error>> {
    let registered = registered(class)?;
    let construct = || {
        let mut given = PhpArray::new();
        for (position, (name, value)) in (0..).zip(&arguments.0) {
            let key = name
                .as_ref()
                .map_or(Key::Int(position), |name| Key::from(name.as_str()));
            given.insert(key, value.clone());
        }
        let function = format!("{}::__construct", registered.class);
        let bound = args::bind(&function, &registered.parameters, &given)?;
        (registered.construct)(&bound)
    };
    Some(construct().map_err(Error::php).and_then(|value| {
        ObjectConstraint::of(&value)
            .unwrap_or_else(|| Err(Error::unexpected_type(&value, crate::constraint::CLASS)))
    }))
}
