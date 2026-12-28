//! Port of Symfony\Component\DomCrawler\Form.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Form.php
//!
//! `\ArrayAccess` is `offset_exists`, `offset_get`, `offset_set` and
//! `offset_unset`.

use php2rs_compatibility_tools::value::url::{http_build_query, parse_url};
use php2rs_compatibility_tools::value::vars::parse_str;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::abstract_uri_element::{UriElement, UriElementState};
use crate::crawler::{Crawler, root_node};
use crate::dom::{DomNode, NodeType};
use crate::error::Error;
use crate::field::{ChoiceFormField, FileFormField, FormField, InputFormField, TextareaFormField};
use crate::form_field_registry::{Entry, FormFieldRegistry};
use crate::uri_resolver::UriResolver;

const BODY_METHODS: [&str; 4] = ["POST", "PUT", "DELETE", "PATCH"];

/// `Form`: an HTML form.
#[derive(Debug, Clone)]
pub struct Form {
    state: UriElementState,
    button: DomNode,
    fields: FormFieldRegistry,
    base_href: Option<String>,
}

fn truthy(s: &str) -> bool {
    !s.is_empty() && s != "0"
}

impl Form {
    /// `new Form($node, $currentUri, $method, $baseHref)`: the node is
    /// the form, or a button of it.
    ///
    /// # Errors
    ///
    /// The node is neither a form nor a button of one, or the form's URL
    /// is relative and the current URI is not absolute.
    pub fn new(
        node: DomNode,
        current_uri: Option<&str>,
        method: Option<&str>,
        base_href: Option<&str>,
    ) -> Result<Self, Error> {
        let (button, form) = set_node(node)?;
        let raw = raw_uri(&button, &form);
        let mut this = Self {
            state: UriElementState::new(form, &raw, current_uri, method)?,
            button,
            fields: FormFieldRegistry::default(),
            base_href: base_href.map(str::to_owned),
        };
        this.initialize()?;
        Ok(this)
    }

    /// `getFormNode()`.
    #[must_use]
    pub const fn get_form_node(&self) -> &DomNode {
        &self.state.node
    }

    /// `setValues()`: the values of the fields, by name.
    ///
    /// # Errors
    ///
    /// As [`FormFieldRegistry::set`].
    pub fn set_values(&mut self, values: &PhpArray) -> Result<&mut Self, Error> {
        for (name, value) in values.iter() {
            self.fields
                .set(&String::from_utf8_lossy(&name.bytes()), value)?;
        }
        Ok(self)
    }

    /// `getValues()`: the values of the fields that are sent (not
    /// disabled, not files, with a value).
    #[must_use]
    pub fn get_values(&self) -> PhpArray {
        let mut values = PhpArray::new();
        for (name, field) in self.fields.all() {
            if field.is_disabled() {
                continue;
            }
            if !matches!(field, FormField::File(_)) && field.has_value() {
                let value = field.as_choice().map_or_else(
                    || field.get_value().clone(),
                    ChoiceFormField::get_submitted_value,
                );
                values.insert(Key::from_bytes(name.as_bytes()), value);
            }
        }
        values
    }

    /// `getFiles()`: the file fields' values, for a method with a body.
    #[must_use]
    pub fn get_files(&self) -> PhpArray {
        let mut files = PhpArray::new();
        if !BODY_METHODS.contains(&self.get_method().as_str()) {
            return files;
        }
        for (name, field) in self.fields.all() {
            if field.is_disabled() {
                continue;
            }
            if matches!(field, FormField::File(_)) {
                files.insert(Key::from_bytes(name.as_bytes()), field.get_value().clone());
            }
        }
        files
    }

    /// `getPhpValues()`: the values as PHP would get them in `$_POST`.
    #[must_use]
    pub fn get_php_values(&self) -> PhpArray {
        expand(&self.get_values(), false)
    }

    /// `getPhpFiles()`: the files as PHP would get them in `$_FILES`.
    #[must_use]
    pub fn get_php_files(&self) -> PhpArray {
        expand(&self.get_files(), true)
    }

    /// `getName()`.
    #[must_use]
    pub fn get_name(&self) -> String {
        self.state.node.get_attribute("name")
    }

    /// `has()`.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.fields.has(name)
    }

    /// `remove()`.
    pub fn remove(&mut self, name: &str) {
        self.fields.remove(name);
    }

    /// `get()`.
    ///
    /// # Errors
    ///
    /// No field at the name.
    pub fn get(&self, name: &str) -> Result<&Entry, Error> {
        self.fields.get(name)
    }

    /// [`Self::get`], mutable.
    ///
    /// # Errors
    ///
    /// No field at the name.
    pub fn get_mut(&mut self, name: &str) -> Result<&mut Entry, Error> {
        self.fields.get_mut(name)
    }

    /// `set()`: adds or replaces a field.
    pub fn set(&mut self, field: FormField) {
        self.fields.add(field);
    }

    /// `all()`.
    #[must_use]
    pub fn all(&self) -> Vec<(String, &FormField)> {
        self.fields.all()
    }

    /// `offsetExists()`.
    #[must_use]
    pub fn offset_exists(&self, name: &str) -> bool {
        self.has(name)
    }

    /// `offsetGet()`.
    ///
    /// # Errors
    ///
    /// No field at the name.
    pub fn offset_get(&self, name: &str) -> Result<&Entry, Error> {
        self.fields.get(name)
    }

    /// `offsetSet()`: the value of the field at the name.
    ///
    /// # Errors
    ///
    /// As [`FormFieldRegistry::set`].
    pub fn offset_set(&mut self, name: &str, value: &Value) -> Result<(), Error> {
        self.fields.set(name, value)
    }

    /// `offsetUnset()`.
    pub fn offset_unset(&mut self, name: &str) {
        self.fields.remove(name);
    }

    /// `disableValidation()`: choice fields take any value.
    pub fn disable_validation(&mut self) -> &mut Self {
        for (_, field) in self.fields.all_mut() {
            if let Some(choice) = field.as_choice_mut() {
                choice.disable_validation();
            }
        }
        self
    }

    fn initialize(&mut self) -> Result<(), Error> {
        let button = self.button.clone();
        let document = self.state.node.owner_document();

        // add submitted button if it has a valid name
        if button.node_name() != "form"
            && button.has_attribute("name")
            && !button.get_attribute("name").is_empty()
        {
            if button.node_name() == "input"
                && button.get_attribute("type").to_lowercase() == "image"
            {
                let name = button.get_attribute("name");
                button.set_attribute("value", "0")?;

                // temporarily change the name of the input node for the x coordinate
                button.set_attribute("name", &format!("{name}.x"))?;
                self.set(InputFormField::new(button.clone())?.into());

                // temporarily change the name of the input node for the y coordinate
                button.set_attribute("name", &format!("{name}.y"))?;
                self.set(InputFormField::new(button.clone())?.into());

                // restore the original name of the input node
                button.set_attribute("name", &name)?;
            } else {
                self.set(InputFormField::new(button)?.into());
            }
        }

        // find form elements corresponding to the current form
        let node = self.state.node.clone();
        let field_nodes = if root_node(&node).node_type() != NodeType::Document {
            // the HTML5 form attribute is ignored outside of a document, so the elements of a detached form are its descendants
            document.xpath_query(
                b"( descendant::input | descendant::button | descendant::textarea | descendant::select )[( not(ancestor::template) or ancestor::turbo-stream )]",
                Some(&node),
                &[],
            )
        } else if node.has_attribute("id") {
            // corresponding elements are either descendants or have a matching HTML5 form attribute
            let form_id = Crawler::xpath_literal(&node.get_attribute("id"));
            let query = format!(
                "( descendant::input[@form={form_id}] | descendant::button[@form={form_id}] | descendant::textarea[@form={form_id}] | descendant::select[@form={form_id}] | //form[@id={form_id}]//input[not(@form)] | //form[@id={form_id}]//button[not(@form)] | //form[@id={form_id}]//textarea[not(@form)] | //form[@id={form_id}]//select[not(@form)] )[( not(ancestor::template) or ancestor::turbo-stream )]"
            );
            document.xpath_query(query.as_bytes(), None, &[])
        } else {
            // do the xpath query with $this->node as the context node, to only find descendant elements
            // however, descendant elements with form attribute are not part of this form
            document.xpath_query(
                b"( descendant::input[not(@form)] | descendant::button[not(@form)] | descendant::textarea[not(@form)] | descendant::select[not(@form)] )[( not(ancestor::template) or ancestor::turbo-stream )]",
                Some(&node),
                &[],
            )
        };
        for node in field_nodes.unwrap_or_default() {
            self.add_field(node)?;
        }

        if let Some(base_href) = self.base_href.clone().filter(|b| truthy(b))
            && !node.get_attribute("action").is_empty()
        {
            self.state.current_uri = Some(base_href);
        }
        Ok(())
    }

    fn add_field(&mut self, node: DomNode) -> Result<(), Error> {
        if node.get_attribute("name").is_empty() {
            return Ok(());
        }
        let node_name = node.node_name();
        let r#type = node.get_attribute("type").to_lowercase();
        if node_name == "select" || node_name == "input" && r#type == "checkbox" {
            self.set(ChoiceFormField::new(node)?.into());
        } else if node_name == "input" && r#type == "radio" {
            // there may be other fields with the same name that are no choice
            // fields already registered (see https://github.com/symfony/symfony/issues/11689)
            let name = node.get_attribute("name");
            match self
                .fields
                .get_mut(&name)
                .ok()
                .and_then(Entry::as_field_mut)
                .and_then(FormField::as_choice_mut)
            {
                Some(choice) => choice.add_choice(&node)?,
                None => self.set(ChoiceFormField::new(node)?.into()),
            }
        } else if node_name == "input" && r#type == "file" {
            self.set(FileFormField::new(node)?.into());
        } else if node_name == "input"
            && !["submit", "button", "image", "reset"].contains(&r#type.as_str())
        {
            self.set(InputFormField::new(node)?.into());
        } else if node_name == "textarea" {
            self.set(TextareaFormField::new(node)?.into());
        }
        Ok(())
    }
}

impl UriElement for Form {
    fn state(&self) -> &UriElementState {
        &self.state
    }

    /// The form's action, or the button's `formaction`.
    fn get_raw_uri(&self) -> String {
        raw_uri(&self.button, &self.state.node)
    }

    /// The method given, the button's `formmethod`, the form's `method`,
    /// or `GET`.
    fn get_method(&self) -> String {
        if let Some(method) = &self.state.method {
            return method.clone();
        }
        // If the form was created from a button rather than the form node, check for HTML5 method override
        if self.button != self.state.node && truthy(&self.button.get_attribute("formmethod")) {
            return self.button.get_attribute("formmethod").to_uppercase();
        }
        let method = self.state.node.get_attribute("method");
        if truthy(&method) {
            method.to_uppercase()
        } else {
            "GET".to_owned()
        }
    }

    /// The URI, with the values as query string for a method without a
    /// body.
    fn get_uri(&self) -> Result<String, Error> {
        let mut uri = UriResolver::resolve(&self.get_raw_uri(), self.state.current_uri.as_deref())?;
        if !BODY_METHODS.contains(&self.get_method().as_str()) {
            let current_parameters = parse_url(uri.as_bytes())
                .and_then(|u| u.query)
                .filter(|q| !q.is_empty() && q.as_slice() != b"0")
                .map_or_default(|q| parse_str(&q));
            let merged = array_merge(&current_parameters, &self.get_values());
            let query_string = http_build_query(&merged, b"&").unwrap_or_default();
            let query_string = String::from_utf8_lossy(&query_string);
            let base = &uri[..uri.find(['?', '#']).unwrap_or(uri.len())];
            let fragment = uri.find('#').map_or("", |p| &uri[p..]);
            let mark = if query_string.is_empty() { "" } else { "?" };
            uri = format!("{base}{mark}{query_string}{fragment}");
        }
        Ok(uri)
    }
}

/// `getRawUri()`: the button's `formaction` when the form was created
/// from a button that has one, else the form's `action`.
fn raw_uri(button: &DomNode, form: &DomNode) -> String {
    // If the form was created from a button rather than the form node, check for HTML5 action overrides
    if button != form && truthy(&button.get_attribute("formaction")) {
        return button.get_attribute("formaction");
    }
    form.get_attribute("action")
}

/// `setNode()`: (the button, the form).
fn set_node(node: DomNode) -> Result<(DomNode, DomNode), Error> {
    let button = node.clone();
    let name = node.node_name();
    if name == "button"
        || name == "input"
            && ["submit", "button", "image"]
                .contains(&node.get_attribute("type").to_lowercase().as_str())
    {
        if node.has_attribute("form") {
            // if the node has the HTML5-compliant 'form' attribute, use it
            let form_id = node.get_attribute("form");
            let Some(form) = node.owner_document().get_element_by_id(&form_id) else {
                return Err(Error::logic(format!(
                    "The selected node has an invalid form attribute ({form_id})."
                )));
            };
            return Ok((button, form));
        }
        // we loop until we find a form ancestor
        let mut at = node;
        loop {
            let Some(parent) = at.parent_node() else {
                return Err(Error::logic(
                    "The selected node does not have a form ancestor.",
                ));
            };
            at = parent;
            if at.node_name() == "form" {
                return Ok((button, at));
            }
        }
    } else if name != "form" {
        return Err(Error::logic(format!(
            "Unable to submit on a \"{name}\" tag."
        )));
    }
    Ok((button, node))
}

/// `getPhpValues()`/`getPhpFiles()`: each value through
/// `http_build_query()` and `parse_str()`, merged with
/// `array_replace_recursive()`; for files, digit strings under `size`
/// and `error` become integers.
fn expand(values: &PhpArray, files: bool) -> PhpArray {
    let mut out = PhpArray::new();
    for (name, value) in values.iter() {
        let mut single = PhpArray::new();
        single.insert(name.clone(), value.clone());
        let qs = http_build_query(&single, b"&").unwrap_or_default();
        if qs.is_empty() || qs == b"0" {
            continue;
        }
        let mut expanded = Value::from(parse_str(&qs));
        if files {
            cast_sizes(&mut expanded);
        }
        let Value::Array(expanded) = expanded else {
            continue;
        };
        // parse_str() strips leading spaces and ignores names that start with a bracket
        let Some((key, current)) = expanded.first() else {
            replace_recursive(&mut out, &single);
            continue;
        };
        let name = name.bytes();
        let spaces = name.iter().take_while(|&&b| b == b' ').count();
        let var_name = &name[..(spaces + key.bytes().len()).min(name.len())];
        let mut entry = PhpArray::new();
        entry.insert(Key::from_bytes(var_name), current.clone());
        replace_recursive(&mut out, &entry);
    }
    out
}

/// `array_walk_recursive()` of the cast.
fn cast_sizes(value: &mut Value) {
    if let Value::Array(array) = value {
        let keys: Vec<Key> = array.keys().cloned().collect();
        for key in keys {
            let is_size =
                matches!(&key, Key::Str(s) if s.as_bytes() == b"size" || s.as_bytes() == b"error");
            if let Some(v) = array.get_mut(&key) {
                match v {
                    Value::Array(_) => cast_sizes(v),
                    Value::String(s)
                        if is_size
                            && !s.as_bytes().is_empty()
                            && s.as_bytes().iter().all(u8::is_ascii_digit) =>
                    {
                        if let Ok(i) = String::from_utf8_lossy(s.as_bytes()).parse::<i64>() {
                            *v = Value::Int(i);
                        } else if let Ok(f) = String::from_utf8_lossy(s.as_bytes()).parse::<f64>() {
                            *v = Value::Float(f);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

/// `array_replace_recursive($base, $replacement)` into `base`.
fn replace_recursive(base: &mut PhpArray, replacement: &PhpArray) {
    for (key, value) in replacement.iter() {
        match (base.get_mut(key), value) {
            (Some(Value::Array(existing)), Value::Array(inner)) => {
                replace_recursive(existing, inner);
            }
            _ => base.insert(key.clone(), value.clone()),
        }
    }
}

/// `array_merge($a, $b)`: string keys of `b` replace, integer keys are
/// renumbered.
fn array_merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut out = PhpArray::new();
    for array in [a, b] {
        for (key, value) in array.iter() {
            match key {
                Key::Int(_) => {
                    let _ = out.push(value.clone());
                }
                Key::Str(_) => out.insert(key.clone(), value.clone()),
            }
        }
    }
    out
}
