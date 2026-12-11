//! Port of Symfony\Component\Form\Extension\Validator\ViolationMapper\ViolationMapper.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Validator/ViolationMapper/ViolationMapper.php

use std::fmt;
use std::fmt::Write as _;
use std::sync::Arc;

use php_value::{PhpArray, PhpString, Value};
use symfony_property_access::property_path::PropertyPathInterface;
use symfony_property_access::property_path_builder::{PathArg, PropertyPathBuilder};
use symfony_translation::translatable_message::TranslatableMessage;
use symfony_translation_contracts::{TranslatableInterface, TranslatorInterface};
use symfony_validator::constraint_violation::ViolationObject;
use symfony_validator::constraint_violation_list::ViolationRef;

use super::ViolationMapperInterface;
use super::mapping_rule::MappingRule;
use super::relative_path::RelativePath;
use super::violation_path::ViolationPath;
use crate::exception::Error;
use crate::form_error::{self, FormError};
use crate::form_interface::FormRef;
use crate::form_renderer::FormRendererInterface;
use crate::php;

/// `Symfony\Component\Validator\Constraints\File`.
const FILE_CONSTRAINT: &str = "Symfony\\Component\\Validator\\Constraints\\File";
/// `(string) \UPLOAD_ERR_INI_SIZE`.
const UPLOAD_ERR_INI_SIZE: &str = "1";

/// `ViolationMapper`: adds each violation of a validated form tree to the
/// form it belongs to, following the `error_mapping` options.
#[derive(Default)]
pub struct ViolationMapper {
    form_renderer: Option<Arc<dyn FormRendererInterface>>,
    translator: Option<Arc<dyn TranslatorInterface>>,
}

impl fmt::Debug for ViolationMapper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ViolationMapper").finish_non_exhaustive()
    }
}

/// A cursor over the elements of a property path, with `seek()`
/// (`PropertyPathIterator`).
struct Cursor {
    elements: Vec<String>,
    is_index: Vec<bool>,
    key: usize,
}

impl Cursor {
    fn new(path: &dyn PropertyPathInterface) -> Self {
        let elements = path.get_elements();
        let is_index = (0..elements.len())
            .map(|i| path.is_index(i64::try_from(i).unwrap_or(i64::MAX)) == Ok(true))
            .collect();
        Self {
            elements,
            is_index,
            key: 0,
        }
    }

    fn valid(&self) -> bool {
        self.key < self.elements.len()
    }

    fn current(&self) -> &str {
        self.elements.get(self.key).map_or("", String::as_str)
    }

    fn is_index(&self) -> bool {
        self.is_index.get(self.key).copied().unwrap_or(false)
    }

    const fn next(&mut self) {
        self.key += 1;
    }

    const fn seek(&mut self, position: usize) {
        self.key = position;
    }
}

/// The `error_mapping` option of a form, as (property path, target path)
/// pairs.
fn error_mapping(form: &FormRef) -> Vec<(String, String)> {
    let Value::Array(mapping) = form
        .get_config()
        .get_option("error_mapping", Value::Array(PhpArray::new()))
    else {
        return Vec::new();
    };
    mapping
        .iter()
        .map(|(key, value)| {
            let target = php::string_cast(value)
                .map_or_default(|target| target.to_string_lossy().into_owned());
            (String::from_utf8_lossy(&key.bytes()).into_owned(), target)
        })
        .collect()
}

/// The children of a form, with the children of the ones that inherit
/// its data in their place (`RecursiveIteratorIterator` over
/// `InheritDataAwareIterator`).
fn inherit_data_aware_children(form: &FormRef, children: &mut Vec<FormRef>) {
    for (_, child) in form.all() {
        if child.get_config().get_inherit_data() {
            inherit_data_aware_children(&child, children);
        } else {
            children.push(child);
        }
    }
}

/// `(string) $child->getPropertyPath()`.
fn property_path_string(form: &FormRef) -> String {
    form.get_property_path()
        .map_or_default(|path| path.to_path_string())
}

/// `str_replace('_', ' ', ...)`, `ucwords()` and the spaces removed.
fn camelize(string: &str) -> String {
    if string.trim_start_matches('_').is_empty() {
        return string.to_owned();
    }
    let mut camelized = String::with_capacity(string.len());
    // ucwords() upper-cases the first letter after a space, tab, newline,
    // carriage return, form feed or vertical tab.
    let mut word_start = true;
    for c in string.replace('_', " ").chars() {
        if word_start {
            camelized.push(c.to_ascii_uppercase());
        } else {
            camelized.push(c);
        }
        word_start = matches!(c, ' ' | '\t' | '\r' | '\n' | '\x0C' | '\x0B');
    }
    camelized.replace(' ', "")
}

fn camelize_path(form: &FormRef) -> String {
    let Some(path) = form.get_property_path() else {
        return String::new();
    };
    let mut camelized = String::new();
    for (i, element) in path.get_elements().iter().enumerate() {
        if path.is_index(i64::try_from(i).unwrap_or(i64::MAX)) == Ok(true) {
            let _ = write!(camelized, "[{element}]");
        } else {
            if !camelized.is_empty() {
                camelized.push('.');
            }
            camelized.push_str(&camelize(element));
        }
    }
    camelized
}

/// `str_replace($search, $replace, $subject)` on bytes.
fn str_replace(search: &[u8], replace: &[u8], subject: &[u8]) -> Vec<u8> {
    if search.is_empty() {
        return subject.to_vec();
    }
    let mut out = Vec::with_capacity(subject.len());
    let mut i = 0;
    while i < subject.len() {
        if subject[i..].starts_with(search) {
            out.extend_from_slice(replace);
            i += search.len();
        } else {
            out.push(subject[i]);
            i += 1;
        }
    }
    out
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

impl ViolationMapper {
    /// `new ViolationMapper($formRenderer, $translator)`.
    pub fn new(
        form_renderer: Option<Arc<dyn FormRendererInterface>>,
        translator: Option<Arc<dyn TranslatorInterface>>,
    ) -> Self {
        Self {
            form_renderer,
            translator,
        }
    }

    /// `acceptsErrors($form)`.
    fn accepts_errors(allow_non_synchronized: bool, form: &FormRef) -> bool {
        allow_non_synchronized || form.is_synchronized()
    }

    /// `matchChild($form, $it)`: the child that the start of the path at
    /// the cursor's position maps to.
    fn match_child(form: &FormRef, it: &mut Cursor) -> Result<Option<FormRef>, Error> {
        let mut target = None;
        let mut chunk = String::new();
        let mut found_at_index = None;

        // The mapping rules of the form; dot rules come at the very end.
        let mut rules: Vec<MappingRule> = error_mapping(form)
            .into_iter()
            .filter(|(property_path, _)| property_path != ".")
            .map(|(property_path, target_path)| {
                MappingRule::new(form.clone(), property_path, target_path)
            })
            .collect();

        let mut all_children = Vec::new();
        inherit_data_aware_children(form, &mut all_children);
        let mut children: Vec<Option<FormRef>> = all_children.iter().cloned().map(Some).collect();
        let start_index = it.valid().then_some(it.key);

        while it.valid() {
            if it.is_index() {
                let _ = write!(chunk, "[{}]", it.current());
            } else {
                if !chunk.is_empty() {
                    chunk.push('.');
                }
                chunk.push_str(it.current());
            }

            // Test mapping rules as long as there are any.
            let mut kept = Vec::with_capacity(rules.len());
            for rule in rules {
                // A rule that matches completely ends the search.
                if let Some(form) = rule.r#match(&chunk)? {
                    return Ok(Some(form));
                }
                // Keep only rules that have the chunk as prefix.
                if rule.is_prefix(&chunk) {
                    kept.push(rule);
                }
            }
            rules = kept;

            for slot in &mut children {
                let Some(child) = slot else { continue };
                let child_path = property_path_string(child);
                if child_path == chunk {
                    target = Some(child.clone());
                    found_at_index = Some(it.key);
                } else if child_path.starts_with(&chunk) {
                    continue;
                }
                *slot = None;
            }

            it.next();
        }

        // No child matched the violation path verbatim: retry with
        // camelized paths.
        if target.is_none()
            && let Some(start_index) = start_index
        {
            return Ok(Self::match_camelized_child(&all_children, it, start_index));
        }

        if let Some(found_at_index) = found_at_index {
            it.seek(found_at_index);
        }

        Ok(target)
    }

    /// `matchCamelizedChild($children, $it, $startIndex)`.
    fn match_camelized_child(
        children: &[FormRef],
        it: &mut Cursor,
        start_index: usize,
    ) -> Option<FormRef> {
        let mut target = None;
        let mut chunk = String::new();
        let mut found_at_index = None;
        let mut child_paths: Vec<Option<String>> = children
            .iter()
            .map(|child| Some(camelize_path(child)))
            .collect();

        it.seek(start_index);
        while it.valid() {
            if it.is_index() {
                let _ = write!(chunk, "[{}]", it.current());
            } else {
                if !chunk.is_empty() {
                    chunk.push('.');
                }
                chunk.push_str(&camelize(it.current()));
            }

            for (i, slot) in child_paths.iter_mut().enumerate() {
                let Some(child_path) = slot else { continue };
                if *child_path == chunk {
                    target = Some(children[i].clone());
                    found_at_index = Some(it.key);
                } else if child_path.starts_with(&chunk) {
                    continue;
                }
                *slot = None;
            }
            it.next();
        }

        if let Some(found_at_index) = found_at_index {
            it.seek(found_at_index);
        }

        target
    }

    /// `reconstructPath($violationPath, $origin)`: the violation path
    /// with the child forms (`children[...]`) replaced by their property
    /// paths.
    fn reconstruct_path(
        violation_path: &ViolationPath,
        origin: &FormRef,
    ) -> Result<Option<RelativePath>, Error> {
        let to_form = |e: symfony_property_access::exception::Error| Error::php(e.to_thrown());
        let mut builder =
            PropertyPathBuilder::new(Some(PathArg::Path(violation_path))).map_err(to_form)?;
        let mut it = violation_path.get_iterator();
        let mut scope = origin.clone();

        // The current index in the builder.
        let mut i: i64 = 0;

        // Expand the elements that map to a form (like "children[address]").
        it.rewind();
        while it.valid() && it.maps_form() {
            let current = it.current().unwrap_or_default();
            if !scope.has(current) {
                // The scope relates to a form that does not exist.
                break;
            }
            scope = scope.get(current)?;

            if scope.get_config().get_inherit_data() {
                // The form inherits its parent data: cut the piece out of
                // the property path and proceed.
                builder.remove(i, 1).map_err(to_form)?;
            } else {
                let Some(property_path) = scope.get_property_path() else {
                    // The property path of a mapped form is null: should
                    // not happen.
                    break;
                };
                builder
                    .replace(i, 1, PathArg::Path(&property_path), 0, 0)
                    .map_err(to_form)?;
                i += i64::try_from(property_path.get_length()).unwrap_or(i64::MAX);
            }
            it.next();
        }

        let Some(final_path) = builder.get_property_path().map_err(to_form)? else {
            return Ok(None);
        };
        RelativePath::new(origin.clone(), &final_path.to_path_string()).map(Some)
    }

    /// The `{{ label }}` of a violation message for the form `scope`.
    fn label(&self, scope: &FormRef) -> Result<Option<PhpString>, Error> {
        let mut form = Some(scope.clone());
        let mut label_format = Value::Null;
        while let Some(current) = form {
            label_format = current.get_config().get_option("label_format", Value::Null);
            if !matches!(label_format, Value::Null) {
                break;
            }
            form = current.get_parent();
        }

        let label = if matches!(label_format, Value::Null) {
            scope.get_config().get_option("label", Value::Null)
        } else {
            let format = php::string_cast(&label_format)?;
            let named = str_replace(b"%name%", scope.get_name().as_bytes(), format.as_bytes());
            Value::String(PhpString::from(str_replace(
                b"%id%",
                property_path_string(scope).as_bytes(),
                &named,
            )))
        };

        if matches!(label, Value::Bool(false)) {
            return Ok(None);
        }

        let label = match (label, &self.form_renderer) {
            (Value::Null, Some(renderer)) => Value::from(renderer.humanize(&scope.get_name())),
            (Value::Null, None) => Value::from(scope.get_name()),
            (label, _) => label,
        };

        let Some(translator) = &self.translator else {
            return php::string_cast(&label).map(Some);
        };

        if let Some(translatable) = TranslatableMessage::of(&label) {
            return translatable
                .trans(&**translator, None)
                .map(Some)
                .map_err(Error::php);
        }

        let label_parameters = |form: &FormRef| match form.get_config().get_option(
            "label_translation_parameters",
            Value::Array(PhpArray::new()),
        ) {
            Value::Array(parameters) => parameters,
            _ => PhpArray::new(),
        };
        let mut translation_parameters = vec![label_parameters(scope)];
        let mut form = Some(scope.clone());
        let mut translation_domain = Value::Null;
        while let Some(current) = form {
            translation_domain = current
                .get_config()
                .get_option("translation_domain", Value::Null);
            translation_parameters.insert(0, label_parameters(&current));
            if !matches!(translation_domain, Value::Null) {
                break;
            }
            form = current.get_parent();
        }
        let parameters = php::array_merge(&translation_parameters.iter().collect::<Vec<_>>());
        let domain = match &translation_domain {
            Value::Null => None,
            Value::Bool(false) => Some(String::new()),
            other => Some(php::string_cast(other)?.to_string_lossy().into_owned()),
        };

        let label = php::string_cast(&label)?;
        translator
            .trans(Some(label.as_bytes()), &parameters, domain.as_deref(), None)
            .map(Some)
            .map_err(Error::php)
    }
}

impl ViolationMapperInterface for ViolationMapper {
    fn map_violation(
        &self,
        violation: &ViolationRef,
        form: &FormRef,
        allow_non_synchronized: bool,
    ) -> Result<(), Error> {
        let accepts_errors = |form: &FormRef| Self::accepts_errors(allow_non_synchronized, form);

        // The scope is the most specific form found so far that the error
        // is mapped to. The mapper then looks for more specific matches in
        // the children of the scope.
        let mut violation_path = None;
        let mut relative_path = None;
        let mut matched = false;

        // No ViolationPath for an empty property path.
        if !violation.get_property_path().is_empty() {
            let path = ViolationPath::new(violation.get_property_path())?;
            relative_path = Self::reconstruct_path(&path, form)?;
            violation_path = Some(path);
        }

        // An empty violation path: the violation belongs to the root form.
        let mut scope = form.clone();

        // Mapping goes from the root form to the leaf forms; it stops at
        // a form that is not synchronized.
        if let Some(relative_path) = &relative_path {
            // Usually the root is the form; with an unmapped form in the
            // path, it is the last unmapped form found.
            scope = relative_path.get_root().clone();
            let mut it = Cursor::new(&**relative_path);

            while accepts_errors(&scope) {
                let Some(child) = Self::match_child(&scope, &mut it)? else {
                    break;
                };
                scope = child;
                it.next();
                matched = true;
            }
        }

        // An error in the data under a form inheriting its parent data that
        // matches none of its children: map it to the innermost directly
        // mapped form of the violation path ("children[foo].children[bar]
        // .data.baz" -> "bar").
        if let Some(violation_path) = &violation_path
            && !matched
        {
            scope = form.clone();
            let mut it = violation_path.get_iterator();

            while accepts_errors(&scope) && it.valid() && it.maps_form() {
                let current = it.current().unwrap_or_default();
                if !scope.has(current) {
                    // A reference to a child that does not exist.
                    break;
                }
                scope = scope.get(current)?;
                it.next();
            }
        }

        // Follow the dot rules to the final target.
        while accepts_errors(&scope) {
            let Some((_, target)) = error_mapping(&scope)
                .into_iter()
                .find(|(property_path, _)| property_path == ".")
            else {
                break;
            };
            scope = MappingRule::new(scope.clone(), ".", target).get_target()?;
        }

        // Only add the error if the form is synchronized.
        if !accepts_errors(&scope) {
            return Ok(());
        }

        if violation
            .get_constraint()
            .is_some_and(|constraint| constraint.is_a(FILE_CONSTRAINT))
            && violation.get_code() == Some(UPLOAD_ERR_INI_SIZE)
        {
            let mut errors_target = scope.clone();
            while errors_target.get_config().get_error_bubbling() {
                let Some(parent) = errors_target.get_parent() else {
                    break;
                };
                errors_target = parent;
            }

            let errors = errors_target.get_errors(false, false)?;
            errors_target.clear_errors(false);
            for item in &errors {
                if let Some(error) = item.error()
                    && error.class() != form_error::FILE_UPLOAD_ERROR
                {
                    errors_target.add_error(error.clone())?;
                }
            }
        }

        let mut message = violation.get_message().to_php_string().as_bytes().to_vec();
        let mut message_template = violation.get_message_template().as_bytes().to_vec();

        if (contains(&message, b"{{ label }}") || contains(&message_template, b"{{ label }}"))
            && let Some(label) = self.label(&scope)?
        {
            message = str_replace(b"{{ label }}", label.as_bytes(), &message);
            message_template = str_replace(b"{{ label }}", label.as_bytes(), &message_template);
        }

        scope.add_error(FormError::new(
            String::from_utf8_lossy(&message).into_owned(),
            Some(&String::from_utf8_lossy(&message_template)),
            violation.get_parameters().clone(),
            violation.get_plural(),
            ViolationObject::value(Arc::clone(violation)),
        ))
    }
}
