//! Port of Symfony\Component\Form\Extension\DataCollector\FormDataCollector.php.
//!
//! PHP builds `forms` and `forms_by_hash` with references: each tree node
//! of a form is the `forms_by_hash` entry of that form. Here the nodes of
//! the forms live in `forms_by_hash` ([`Node::Hash`]), and the trees name
//! them; a view without a form gives an inline node ([`Node::Inline`]).
//! [`FormDataCollector::get_data`] builds the PHP arrays. `__serialize()`
//! clones that array: the dump does not mark the shared nodes as hard
//! references.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/DataCollector/FormDataCollector.php

use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{DataCollector, DataCollectorInterface};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::collector::ProfiledCollector;
use symfony_var_dumper::caster::caster::Caster;
use symfony_var_dumper::caster::{class_stub, stub_caster};
use symfony_var_dumper::cloner::abstract_cloner::{CasterFn, caster};
use symfony_var_dumper::{Data, StubObject};

use super::form_data_collector_interface::FormDataCollectorInterface;
use super::form_data_extractor::{form_id, view_id};
use super::form_data_extractor_interface::FormDataExtractorInterface;
use crate::exception::Error;
use crate::form_interface::{FormRef, form_of};
use crate::form_view::FormViewRef;

/// `FormDataCollector::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\DataCollector\\FormDataCollector";

/// `FormInterface::class`.
const FORM_INTERFACE: &str = "Symfony\\Component\\Form\\FormInterface";
/// `FormView::class`.
const FORM_VIEW: &str = "Symfony\\Component\\Form\\FormView";
/// `ConstraintViolationInterface::class`.
const CONSTRAINT_VIOLATION_INTERFACE: &str =
    "Symfony\\Component\\Validator\\ConstraintViolationInterface";

/// A node of a form tree.
#[derive(Debug, Clone)]
enum Node {
    /// The `forms_by_hash` entry of a form.
    Hash(i64),
    /// The node of a view without a form.
    Inline(Box<NodeData>),
}

/// The data of a tree node, and its `children`.
#[derive(Debug, Clone, Default)]
struct NodeData {
    data: PhpArray,
    children: Vec<(Key, Node)>,
}

/// `$array[$key] = $value` on a list of pairs.
fn set<T>(entries: &mut Vec<(Key, T)>, key: Key, value: T) {
    match entries.iter_mut().find(|(k, _)| *k == key) {
        Some(entry) => entry.1 = value,
        None => entries.push((key, value)),
    }
}

/// `array_replace($base, $replacements)`.
fn array_replace(base: &mut PhpArray, replacements: &PhpArray) {
    for (key, value) in replacements.iter() {
        base.insert(key.clone(), value.clone());
    }
}

/// `empty($array[$key])`.
fn empty(array: &PhpArray, key: &str) -> bool {
    array
        .get(&Key::from(key))
        .is_none_or(|value| !value.is_truthy())
}

/// `FormDataCollector`: collects the data of the forms of a request.
#[derive(Clone)]
pub struct FormDataCollector {
    base: DataCollector,
    data_extractor: Arc<dyn FormDataExtractorInterface>,
    /// `$dataByForm`, by form id.
    data_by_form: HashMap<i64, PhpArray>,
    /// `$dataByView`, by view id.
    data_by_view: HashMap<i64, PhpArray>,
    /// `$formsByView`: the form id of a view id.
    forms_by_view: HashMap<i64, i64>,
    /// `$data['forms']`.
    forms: Vec<(Key, Node)>,
    /// `$data['forms_by_hash']`, in the order PHP creates the entries.
    forms_by_hash: Vec<(i64, NodeData)>,
    /// `$data['nb_errors']`.
    nb_errors: i64,
    /// `$data` is the `Data` of `__serialize()` (in `base.data`).
    cloned: bool,
}

impl std::fmt::Debug for FormDataCollector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormDataCollector")
            .field("forms", &self.forms)
            .field("nb_errors", &self.nb_errors)
            .finish_non_exhaustive()
    }
}

impl FormDataCollector {
    /// `new FormDataCollector($dataExtractor)`.
    pub fn new(data_extractor: Arc<dyn FormDataExtractorInterface>) -> Self {
        Self {
            base: DataCollector::new(),
            data_extractor,
            data_by_form: HashMap::new(),
            data_by_view: HashMap::new(),
            forms_by_view: HashMap::new(),
            forms: Vec::new(),
            forms_by_hash: Vec::new(),
            nb_errors: 0,
            cloned: false,
        }
    }

    /// The collector `unserialize()` gives from its `__serialize()` data.
    pub fn from_serialized(data: &PhpArray) -> Self {
        let mut collector = Self::new(Arc::new(super::FormDataExtractor::new()));
        collector.base.unserialize(data);
        collector.cloned = true;
        collector
    }

    /// `reset()`.
    pub fn reset(&mut self) {
        self.forms.clear();
        self.forms_by_hash.clear();
        self.nb_errors = 0;
        self.cloned = false;
        self.base.data = Value::Array(PhpArray::new());
        self.data_by_form.clear();
        self.data_by_view.clear();
        self.forms_by_view.clear();
    }

    /// `associateFormWithView($form, $view)`.
    pub fn associate_form_with_view(&mut self, form: &FormRef, view: &FormViewRef) {
        self.forms_by_view.insert(view_id(view), form_id(form));
    }

    /// `collectConfiguration($form)`.
    ///
    /// # Errors
    ///
    /// What the data extractor throws.
    pub fn collect_configuration(&mut self, form: &FormRef) -> Result<(), Error> {
        let configuration = self.data_extractor.extract_configuration(form)?;
        array_replace(
            self.data_by_form.entry(form_id(form)).or_default(),
            &configuration,
        );

        for (_, child) in form.all() {
            self.collect_configuration(&child)?;
        }
        Ok(())
    }

    /// `collectDefaultData($form)`.
    ///
    /// # Errors
    ///
    /// What the data extractor throws.
    pub fn collect_default_data(&mut self, form: &FormRef) -> Result<(), Error> {
        let hash = form_id(form);

        if !self.data_by_form.contains_key(&hash) {
            // field was created by form event
            self.collect_configuration(form)?;
        }

        let default_data = self.data_extractor.extract_default_data(form)?;
        array_replace(self.data_by_form.entry(hash).or_default(), &default_data);

        for (_, child) in form.all() {
            self.collect_default_data(&child)?;
        }
        Ok(())
    }

    /// `collectSubmittedData($form)`.
    ///
    /// # Errors
    ///
    /// What the data extractor throws.
    pub fn collect_submitted_data(&mut self, form: &FormRef) -> Result<(), Error> {
        let hash = form_id(form);

        if !self.data_by_form.contains_key(&hash) {
            // field was created by form event
            self.collect_configuration(form)?;
            self.collect_default_data(form)?;
        }

        let submitted_data = self.data_extractor.extract_submitted_data(form)?;
        let form_data = self.data_by_form.entry(hash).or_default();
        array_replace(form_data, &submitted_data);

        // Count errors
        if let Some(Value::Array(errors)) = form_data.get(&Key::from("errors")) {
            self.nb_errors += i64::try_from(errors.len()).unwrap_or(i64::MAX);
        }

        for (_, child) in form.all() {
            self.collect_submitted_data(&child)?;

            // Expand current form if there are children with errors
            if empty(&self.data_by_form[&hash], "has_children_error") {
                let child_data = &self.data_by_form[&form_id(&child)];
                let has_children_error =
                    !empty(child_data, "has_children_error") || !empty(child_data, "errors");
                self.data_by_form
                    .entry(hash)
                    .or_default()
                    .insert("has_children_error", Value::Bool(has_children_error));
            }
        }
        Ok(())
    }

    /// `collectViewVariables($view)`.
    pub fn collect_view_variables(&mut self, view: &FormViewRef) {
        let variables = self.data_extractor.extract_view_variables(view);
        array_replace(
            self.data_by_view.entry(view_id(view)).or_default(),
            &variables,
        );

        for (_, child) in view.children() {
            self.collect_view_variables(&child);
        }
    }

    /// `buildPreliminaryFormTree($form)`.
    pub fn build_preliminary_form_tree(&mut self, form: &FormRef) {
        self.cloned = false;
        let node = self.recursive_build_preliminary_form_tree(form);
        set(&mut self.forms, Key::from(form.get_name().as_str()), node);
    }

    /// `buildFinalFormTree($form, $view)`.
    pub fn build_final_form_tree(&mut self, form: &FormRef, view: &FormViewRef) {
        self.cloned = false;
        let node = self.recursive_build_final_form_tree(Some(form), view);
        set(&mut self.forms, Key::from(form.get_name().as_str()), node);
    }

    /// `getData()`.
    pub fn get_data(&self) -> Value {
        if self.cloned {
            return self.base.data.clone();
        }
        self.data_value(false)
    }

    /// `__serialize()`: the `type_class` of each form is a `ClassStub`,
    /// and `$data` is its `cloneVar()` from now on.
    pub fn serialize(&mut self) -> PhpArray {
        if !self.cloned {
            let data = self.data_value(true);
            let cloned = self.clone_var(&data);
            self.base.data = cloned.to_value();
            self.cloned = true;
        }
        self.base.serialize()
    }

    fn clone_var(&mut self, var: &Value) -> Data {
        self.base.clone_var_with(var, Self::get_casters())
    }

    /// The `forms_by_hash` entry of a form id, created empty when missing
    /// (`&$outputByHash[$hash]`).
    fn by_hash(&mut self, hash: i64) -> &mut NodeData {
        let position =
            if let Some(position) = self.forms_by_hash.iter().position(|(h, _)| *h == hash) {
                position
            } else {
                self.forms_by_hash.push((hash, NodeData::default()));
                self.forms_by_hash.len() - 1
            };
        &mut self.forms_by_hash[position].1
    }

    fn recursive_build_preliminary_form_tree(&mut self, form: &FormRef) -> Node {
        let hash = form_id(form);
        let data = self.data_by_form.get(&hash).cloned().unwrap_or_default();
        let output = self.by_hash(hash);
        output.data = data;
        output.children = Vec::new();

        for (name, child) in form.all() {
            let node = self.recursive_build_preliminary_form_tree(&child);
            set(
                &mut self.by_hash(hash).children,
                Key::from(name.as_str()),
                node,
            );
        }

        Node::Hash(hash)
    }

    fn recursive_build_final_form_tree(
        &mut self,
        form: Option<&FormRef>,
        view: &FormViewRef,
    ) -> Node {
        let view_hash = view_id(view);
        let form_hash = match form {
            Some(form) => Some(form_id(form)),
            // The FormInterface instance of the CSRF token is never
            // contained in the FormInterface tree of the form, so we need
            // to get the corresponding FormInterface instance for its view
            // in a different way
            None => self.forms_by_view.get(&view_hash).copied(),
        };

        let mut data = self
            .data_by_view
            .get(&view_hash)
            .cloned()
            .unwrap_or_default();
        if let Some(form_data) = form_hash.and_then(|hash| self.data_by_form.get(&hash)) {
            array_replace(&mut data, form_data);
        }
        if let Some(form_hash) = form_hash {
            *self.by_hash(form_hash) = NodeData {
                data: data.clone(),
                children: Vec::new(),
            };
        }

        let mut children = Vec::new();
        for (name, child_view) in view.children() {
            // The CSRF token, for example, is never added to the form tree.
            // It is only present in the view.
            let child_form = form
                .filter(|form| form.has(&name))
                .and_then(|form| form.get(&name).ok());
            let node = self.recursive_build_final_form_tree(child_form.as_ref(), &child_view);
            set(&mut children, Key::from(name.as_str()), node);
        }

        match form_hash {
            Some(form_hash) => {
                self.by_hash(form_hash).children = children;
                Node::Hash(form_hash)
            }
            None => Node::Inline(Box::new(NodeData { data, children })),
        }
    }

    /// The PHP array of a node; with `stub`, the `type_class` of a
    /// `forms_by_hash` entry is a `ClassStub` (`__serialize()`).
    fn node_value(&self, node: &Node, stub: bool) -> Value {
        match node {
            Node::Hash(hash) => self
                .forms_by_hash
                .iter()
                .find(|(h, _)| h == hash)
                .map_or_else(
                    || Value::Array(PhpArray::new()),
                    |(_, data)| self.node_data_value(data, stub),
                ),
            Node::Inline(data) => self.node_data_value(data, false),
        }
    }

    fn node_data_value(&self, node: &NodeData, stub: bool) -> Value {
        let mut data = node.data.clone();
        if stub
            && let Some(type_class) = data.get(&Key::from("type_class"))
            && StubObject::from_value(type_class).is_none()
        {
            let class = type_class
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            let stub = class_stub::new(&class).to_value();
            data.insert("type_class", stub);
        }
        let mut children = PhpArray::new();
        for (name, child) in &node.children {
            children.insert(name.clone(), self.node_value(child, stub));
        }
        data.insert("children", Value::Array(children));
        Value::Array(data)
    }

    /// `$this->data` as the PHP array.
    fn data_value(&self, stub: bool) -> Value {
        let mut forms = PhpArray::new();
        for (name, node) in &self.forms {
            forms.insert(name.clone(), self.node_value(node, stub));
        }
        let mut forms_by_hash = PhpArray::new();
        for (hash, node) in &self.forms_by_hash {
            forms_by_hash.insert(Key::Int(*hash), self.node_data_value(node, stub));
        }
        let mut data = PhpArray::new();
        data.insert("forms", Value::Array(forms));
        data.insert("forms_by_hash", Value::Array(forms_by_hash));
        data.insert("nb_errors", Value::Int(self.nb_errors));
        Value::Array(data)
    }

    /// `getCasters()`: the parent's, then one for `\Exception` (no
    /// `previous` or `trace`), `FormInterface` (its name and type class),
    /// `FormView` (`cutInternals`) and `ConstraintViolationInterface`
    /// (its root, path and value).
    pub fn get_casters() -> Vec<(String, CasterFn)> {
        let mut casters = DataCollector::get_casters();
        casters.push((
            "Exception".to_owned(),
            caster(|_value, mut a, stub, _is_nested, _filter| {
                for k in [b"\0Exception\0previous".as_slice(), b"\0Exception\0trace"] {
                    let key = Key::from_bytes(k);
                    if a.get(&key).is_some_and(|v| !v.is_null()) {
                        a.remove(&key);
                        stub.cut += 1;
                    }
                }
                Ok(a)
            }),
        ));
        casters.push((
            FORM_INTERFACE.to_owned(),
            caster(|form, _a, _stub, _is_nested, _filter| {
                let Some(form) = form_of(form) else {
                    return Ok(PhpArray::new());
                };
                let type_class = form
                    .get_config()
                    .get_type()
                    .map_err(|e| e.to_thrown())?
                    .get_inner_type()
                    .class();
                let mut a = PhpArray::new();
                a.insert(virtual_key("name"), Value::from(form.get_name()));
                a.insert(
                    virtual_key("type_class"),
                    class_stub::new(type_class).to_value(),
                );
                Ok(a)
            }),
        ));
        casters.push((
            FORM_VIEW.to_owned(),
            caster(|value, a, stub, is_nested, _filter| {
                Ok(stub_caster::cut_internals(value, a, stub, is_nested))
            }),
        ));
        casters.push((
            CONSTRAINT_VIOLATION_INTERFACE.to_owned(),
            caster(|violation, _a, _stub, _is_nested, _filter| {
                let Some(violation) =
                    symfony_validator::constraint_violation::ViolationObject::of(violation)
                else {
                    return Ok(PhpArray::new());
                };
                let mut a = PhpArray::new();
                a.insert(virtual_key("root"), violation.get_root().clone());
                a.insert(
                    virtual_key("path"),
                    Value::from(violation.get_property_path()),
                );
                a.insert(virtual_key("value"), violation.get_invalid_value().clone());
                Ok(a)
            }),
        ));
        casters
    }
}

/// `Caster::PREFIX_VIRTUAL.$name`.
fn virtual_key(name: &str) -> Key {
    Key::from_bytes(&[Caster::PREFIX_VIRTUAL.as_bytes(), name.as_bytes()].concat())
}

impl DataCollectorInterface for FormDataCollector {
    /// Does nothing. The data is collected during the form event
    /// listeners.
    fn collect(
        &mut self,
        _request: &Request,
        _response: &Response,
        _exception: Option<&Throwable>,
    ) {
    }

    fn get_name(&self) -> String {
        "form".to_owned()
    }

    fn reset(&mut self) {
        Self::reset(self);
    }
}

impl ProfiledCollector for FormDataCollector {
    fn class(&self) -> &str {
        CLASS
    }

    fn template_methods(&self) -> Vec<&'static str> {
        vec!["getData"]
    }

    fn call_template_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("getData")
            .then(|| Ok(self.get_data()))
    }

    fn serialize(&self) -> PhpArray {
        Self::serialize(&mut self.clone())
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// A [`FormDataCollector`] shared through a mutex: the
/// [`FormDataCollectorInterface`] the form extension uses.
impl FormDataCollectorInterface for Mutex<FormDataCollector> {
    fn collect_configuration(&self, form: &FormRef) -> Result<(), Error> {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .collect_configuration(form)
    }

    fn collect_default_data(&self, form: &FormRef) -> Result<(), Error> {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .collect_default_data(form)
    }

    fn collect_submitted_data(&self, form: &FormRef) -> Result<(), Error> {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .collect_submitted_data(form)
    }

    fn collect_view_variables(&self, view: &FormViewRef) {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .collect_view_variables(view);
    }

    fn associate_form_with_view(&self, form: &FormRef, view: &FormViewRef) {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .associate_form_with_view(form, view);
    }

    fn build_preliminary_form_tree(&self, form: &FormRef) {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .build_preliminary_form_tree(form);
    }

    fn build_final_form_tree(&self, form: &FormRef, view: &FormViewRef) {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .build_final_form_tree(form, view);
    }

    fn get_data(&self) -> Value {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_data()
    }
}
