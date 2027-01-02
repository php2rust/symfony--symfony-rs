//! Port of Symfony\Component\Form\FormView.php.
//!
//! A view is shared ([`FormViewRef`]); its `vars` and `children` change
//! through `&self`. A child holds its parent weakly, so a view tree is
//! no reference cycle; a view whose parent no other view holds keeps it
//! alive ([`FormView::new`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormView.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};

use crate::exception::{Class, Error};

/// A shared form view.
pub type FormViewRef = Arc<FormView>;

/// The changing state of a view.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream PHP class's bool properties"
)]
struct State {
    vars: PhpArray,
    children: Vec<(String, FormViewRef)>,
    rendered: bool,
    method_rendered: bool,
}

/// `FormView`: what a template renders of a form.
#[derive(Debug)]
pub struct FormView {
    parent: Option<Weak<Self>>,
    /// The parent, kept alive by this view until the parent holds this
    /// view as a child (no reference cycle).
    kept_parent: Mutex<Option<FormViewRef>>,
    state: Mutex<State>,
}

/// The default `$vars`: `['value' => null, 'attr' => []]`.
fn default_vars() -> PhpArray {
    let mut vars = PhpArray::new();
    vars.insert(Key::from_bytes(b"value"), Value::Null);
    vars.insert(Key::from_bytes(b"attr"), Value::from(PhpArray::new()));
    vars
}

impl FormView {
    /// `new FormView($parent)`. The view keeps `parent` alive.
    pub fn new(parent: Option<&FormViewRef>) -> FormViewRef {
        Arc::new(Self {
            parent: parent.map(Arc::downgrade),
            kept_parent: Mutex::new(parent.cloned()),
            state: Mutex::new(State {
                vars: default_vars(),
                children: Vec::new(),
                rendered: false,
                method_rendered: false,
            }),
        })
    }

    /// `new FormView($parent)` for a child that `parent` will hold.
    pub fn new_child(parent: &FormViewRef) -> FormViewRef {
        Arc::new(Self {
            parent: Some(Arc::downgrade(parent)),
            kept_parent: Mutex::new(None),
            state: Mutex::new(State {
                vars: default_vars(),
                children: Vec::new(),
                rendered: false,
                method_rendered: false,
            }),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$view->parent`.
    pub fn parent(&self) -> Option<FormViewRef> {
        self.parent.as_ref().and_then(Weak::upgrade)
    }

    /// `$view->vars`.
    pub fn vars(&self) -> PhpArray {
        self.state().vars.clone()
    }

    /// `$view->vars[$name]`, or `null`.
    pub fn var(&self, name: &str) -> Value {
        self.state()
            .vars
            .get(&Key::from_bytes(name.as_bytes()))
            .cloned()
            .unwrap_or(Value::Null)
    }

    /// `$view->vars[$name] = $value`.
    pub fn set_var(&self, name: &str, value: Value) {
        self.state()
            .vars
            .insert(Key::from_bytes(name.as_bytes()), value);
    }

    /// `$view->vars = $vars`.
    pub fn set_vars(&self, vars: PhpArray) {
        self.state().vars = vars;
    }

    /// Changes `$view->vars` in place.
    pub fn with_vars<R>(&self, f: impl FnOnce(&mut PhpArray) -> R) -> R {
        f(&mut self.state().vars)
    }

    /// `$view->children`.
    pub fn children(&self) -> Vec<(String, FormViewRef)> {
        self.state().children.clone()
    }

    /// A child that this view now holds stops keeping this view alive.
    fn adopt(&self, child: &Self) {
        if child
            .parent
            .as_ref()
            .is_some_and(|parent| std::ptr::eq(parent.as_ptr(), self))
        {
            child
                .kept_parent
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take();
        }
    }

    /// `$view->vars[$name] = $child` for a view that this view keeps alive
    /// (`CollectionType`'s `prototype`): the child stops keeping this view
    /// alive, so the two do not form a cycle.
    pub fn set_view_var(&self, name: &str, child: &FormViewRef) {
        self.adopt(child);
        self.set_var(name, view_object(child));
    }

    /// `$view->vars[$name] = $children`: an array of views that this view
    /// keeps alive (`PolymorphicCollectionType`'s `prototypes`), as
    /// [`FormView::set_view_var`].
    pub fn set_views_var(&self, name: &str, children: &[(Key, FormViewRef)]) {
        let mut views = PhpArray::new();
        for (key, child) in children {
            self.adopt(child);
            views.insert(key.clone(), view_object(child));
        }
        self.set_var(name, Value::Array(views));
    }

    /// `$view->children[$name] = $child`.
    pub fn set_child(&self, name: &str, child: FormViewRef) {
        self.adopt(&child);
        let mut state = self.state();
        if let Some(entry) = state.children.iter_mut().find(|(n, _)| n == name) {
            entry.1 = child;
        } else {
            state.children.push((name.to_owned(), child));
        }
    }

    /// `$view->children = $children`.
    pub fn set_children(&self, children: Vec<(String, FormViewRef)>) {
        for (_, child) in &children {
            self.adopt(child);
        }
        self.state().children = children;
    }

    /// `isRendered()`.
    pub fn is_rendered(&self) -> bool {
        let children = {
            let state = self.state();
            if state.rendered || state.children.is_empty() {
                return state.rendered;
            }
            state.children.clone()
        };
        if children.iter().any(|(_, child)| !child.is_rendered()) {
            return false;
        }
        self.state().rendered = true;
        true
    }

    /// `setRendered()`.
    pub fn set_rendered(&self) {
        self.state().rendered = true;
    }

    /// `isMethodRendered()`.
    pub fn is_method_rendered(&self) -> bool {
        self.state().method_rendered
    }

    /// `setMethodRendered()`.
    pub fn set_method_rendered(&self) {
        self.state().method_rendered = true;
    }

    /// `offsetGet($name)`: `None` where PHP warns and returns `null`.
    pub fn offset_get(&self, name: &str) -> Option<FormViewRef> {
        self.state()
            .children
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, child)| Arc::clone(child))
    }

    /// `offsetExists($name)`.
    pub fn offset_exists(&self, name: &str) -> bool {
        self.state().children.iter().any(|(n, _)| n == name)
    }

    /// `offsetSet()`.
    ///
    /// # Errors
    ///
    /// Always: `BadMethodCallException`.
    #[expect(clippy::unused_self, reason = "an instance method in PHP")]
    pub fn offset_set(&self) -> Result<(), Error> {
        Err(Error::new(Class::BadMethodCall, "Not supported."))
    }

    /// `offsetUnset($name)`.
    pub fn offset_unset(&self, name: &str) {
        self.state().children.retain(|(n, _)| n != name);
    }

    /// `count()`.
    pub fn count(&self) -> usize {
        self.state().children.len()
    }
}

/// The view as a PHP object, which keeps the view alive ([`view_object`]).
/// Only a view's own `$view->vars['form']` holds it weakly
/// ([`own_view_object`]), so the view does not keep itself alive.
#[derive(Debug, Clone)]
pub struct FormViewObject(Holder);

/// How a [`FormViewObject`] holds its view.
#[derive(Debug, Clone)]
enum Holder {
    Weak(Weak<FormView>),
    Strong(FormViewRef),
}

impl FormViewObject {
    /// The view, while it lives.
    pub fn view(&self) -> Option<FormViewRef> {
        match &self.0 {
            Holder::Weak(view) => view.upgrade(),
            Holder::Strong(view) => Some(Arc::clone(view)),
        }
    }
}

impl php2rs_compatibility_tools::value::PhpObject for FormViewObject {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\FormView"
    }

    fn properties(&self) -> PhpArray {
        let Some(view) = self.view() else {
            return PhpArray::new();
        };
        let mut properties = PhpArray::new();
        properties.insert(Key::from_bytes(b"vars"), Value::from(view.vars()));
        properties.insert(Key::from_bytes(b"parent"), parent_value(&view));
        properties.insert(
            Key::from_bytes(b"children"),
            Value::from(children_array(&view)),
        );
        properties
    }

    fn property(&self, name: &[u8]) -> Option<Value> {
        let view = self.view()?;
        match name {
            b"vars" => Some(Value::from(view.vars())),
            b"parent" => Some(parent_value(&view)),
            b"children" => Some(Value::from(children_array(&view))),
            _ => None,
        }
    }

    /// `$view->vars = $vars` and `$view->children = $children`.
    fn set_property(&self, name: &[u8], value: Value) -> Option<Result<(), Thrown>> {
        let view = self.view()?;
        let value = value.as_array()?;
        match name {
            b"vars" => view.set_vars(value.clone()),
            b"children" => {
                let children = value.iter().filter_map(|(name, child)| {
                    let name = String::from_utf8_lossy(&name.bytes()).into_owned();
                    Some((name, view_of(child)?))
                });
                view.set_children(children.collect());
            }
            _ => return None,
        }
        Some(Ok(()))
    }

    fn methods(&self) -> Vec<String> {
        METHODS.iter().map(|&m| m.to_owned()).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let method = METHODS.iter().find(|m| m.eq_ignore_ascii_case(name))?;
        let Some(view) = self.view() else {
            return Some(Err(released()));
        };
        let name_argument = || {
            arguments
                .first()
                .and_then(Value::to_php_string)
                .map_or_default(|s| s.to_string_lossy().into_owned())
        };
        Some(Ok(match *method {
            "isRendered" => Value::Bool(view.is_rendered()),
            "setRendered" => {
                view.set_rendered();
                self.clone().into_value()
            }
            "isMethodRendered" => Value::Bool(view.is_method_rendered()),
            "setMethodRendered" => {
                view.set_method_rendered();
                Value::Null
            }
            "offsetGet" => return self.offset_get(&Value::from(name_argument())),
            "offsetExists" => Value::Bool(view.offset_exists(&name_argument())),
            "offsetUnset" => {
                view.offset_unset(&name_argument());
                Value::Null
            }
            "count" => Value::Int(i64::try_from(view.count()).unwrap_or(i64::MAX)),
            "getIterator" => Value::from(children_array(&view)),
            _ => return None,
        }))
    }

    fn offset_get(&self, offset: &Value) -> Option<Result<Value, Thrown>> {
        let Some(view) = self.view() else {
            return Some(Err(released()));
        };
        let name = offset
            .to_php_string()
            .map_or_default(|s| s.to_string_lossy().into_owned());
        // `$this->children[$name]`: a warning and `null` for an unknown
        // name.
        Some(Ok(view
            .offset_get(&name)
            .map_or(Value::Null, |child| view_object(&child))))
    }

    fn offset_exists(&self, offset: &Value) -> Option<Result<bool, Thrown>> {
        let view = self.view()?;
        let name = offset.to_php_string()?.to_string_lossy().into_owned();
        Some(Ok(view.offset_exists(&name)))
    }

    fn offset_set(&self, _offset: Option<&Value>, _value: Value) -> Option<Result<(), Thrown>> {
        Some(Err(Thrown::new(
            Class::BadMethodCall.name(),
            "Not supported.",
            0,
        )))
    }

    fn offset_unset(&self, offset: &Value) -> Option<Result<(), Thrown>> {
        let view = self.view()?;
        let name = offset.to_php_string()?.to_string_lossy().into_owned();
        view.offset_unset(&name);
        Some(Ok(()))
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        let view = self.view()?;
        Some(Ok(i64::try_from(view.count()).unwrap_or(i64::MAX)))
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        let view = self.view()?;
        Some(Ok(view
            .children()
            .iter()
            .map(|(name, child)| (Key::from_bytes(name.as_bytes()).into(), view_object(child)))
            .collect()))
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            "Symfony\\Component\\Form\\FormView",
            "ArrayAccess",
            "IteratorAggregate",
            "Traversable",
            "Countable",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }
}

/// The public methods of `FormView` that templates call.
const METHODS: [&str; 9] = [
    "isRendered",
    "setRendered",
    "isMethodRendered",
    "setMethodRendered",
    "offsetGet",
    "offsetExists",
    "offsetUnset",
    "count",
    "getIterator",
];

impl FormViewObject {
    fn into_value(self) -> Value {
        Value::new_object(self)
    }
}

/// What a call on a view that no longer lives throws.
fn released() -> Thrown {
    Thrown::new("Error", "The form view was released.", 0)
}

/// `$view->parent` as a PHP value.
fn parent_value(view: &FormView) -> Value {
    view.parent()
        .map_or(Value::Null, |parent| view_object(&parent))
}

/// `$view->children` as a PHP array of views.
fn children_array(view: &FormView) -> PhpArray {
    let mut children = PhpArray::new();
    for (name, child) in view.children() {
        children.insert(Key::from_bytes(name.as_bytes()), view_object(&child));
    }
    children
}

/// `$view` as a PHP value ([`FormViewObject`]), such as a template's
/// variable. The value keeps the view alive.
pub fn view_object(view: &FormViewRef) -> Value {
    Value::new_object(FormViewObject(Holder::Strong(Arc::clone(view))))
}

/// `$view` as the value of a variable of the view itself
/// (`$view->vars['form'] = $view`): it does not keep the view alive, or the
/// view would never be freed.
pub fn own_view_object(view: &FormViewRef) -> Value {
    Value::new_object(FormViewObject(Holder::Weak(Arc::downgrade(view))))
}

/// The view a PHP value holds ([`view_object`]).
pub fn view_of(value: &Value) -> Option<FormViewRef> {
    value.as_object()?.downcast_ref::<FormViewObject>()?.view()
}
