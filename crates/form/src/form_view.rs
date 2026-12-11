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

use php_value::{Key, PhpArray, Value};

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
        self.set_var(
            name,
            Value::new_object(FormViewObject(Holder::Strong(Arc::clone(child)))),
        );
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

/// The view as a PHP object. As `$view->vars['form']` it holds the view
/// weakly, as a view's own variables hold it; a view that another view's
/// variable keeps alive (`CollectionType`'s `prototype`) is held strongly.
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

impl php_value::PhpObject for FormViewObject {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\FormView"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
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

/// `$view` as a PHP value ([`FormViewObject`]).
pub fn view_object(view: &FormViewRef) -> Value {
    Value::new_object(FormViewObject(Holder::Weak(Arc::downgrade(view))))
}

/// The view a PHP value holds ([`view_object`]).
pub fn view_of(value: &Value) -> Option<FormViewRef> {
    value.as_object()?.downcast_ref::<FormViewObject>()?.view()
}
