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
    /// The parent when this view is its only holder.
    kept_parent: Option<FormViewRef>,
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
            kept_parent: parent.cloned(),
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
            kept_parent: None,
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
        self.kept_parent
            .clone()
            .or_else(|| self.parent.as_ref().and_then(Weak::upgrade))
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

    /// `$view->children[$name] = $child`.
    pub fn set_child(&self, name: &str, child: FormViewRef) {
        let mut state = self.state();
        if let Some(entry) = state.children.iter_mut().find(|(n, _)| n == name) {
            entry.1 = child;
        } else {
            state.children.push((name.to_owned(), child));
        }
    }

    /// `$view->children = $children`.
    pub fn set_children(&self, children: Vec<(String, FormViewRef)>) {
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
