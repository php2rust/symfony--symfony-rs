//! Port of Symfony\Component\Form\Extension\Validator\ViolationMapper\ViolationMapper.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Validator/ViolationMapper/ViolationMapper.php

use std::collections::HashMap;
use std::fmt;
use std::fmt::Write as _;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_property_access::property_path::PropertyPathInterface;
use symfony_property_access::property_path_builder::{PathArg, PropertyPathBuilder};
use symfony_translation::translatable_message::TranslatableMessage;
use symfony_translation_contracts::{TranslatableInterface, TranslatorInterface};
use symfony_validator::constraint_violation::{ConstraintViolation, ViolationObject};
use symfony_validator::constraint_violation_list::ViolationRef;
use symfony_validator::mapping::class_metadata::SharedClassMetadata;
use symfony_validator::mapping::factory::MetadataFactoryInterface;
use symfony_validator::mapping::member_metadata::MemberMetadata;
use symfony_validator::mapping::{CascadingStrategy, MetadataInterface};

use super::ViolationMapperInterface;
use super::mapping_rule::MappingRule;
use super::relative_path::RelativePath;
use super::violation_path::ViolationPath;
use crate::exception::Error;
use crate::form_error::{self, FormError};
use crate::form_interface::{FormRef, form_of, own_form_object};
use crate::form_renderer::FormRendererInterface;
use crate::php;

/// `Symfony\Component\Validator\Constraints\File`.
const FILE_CONSTRAINT: &str = "Symfony\\Component\\Validator\\Constraints\\File";

/// `ViolationMapper`: adds each violation of a validated form tree to the
/// form it belongs to, following the `error_mapping` options.
#[derive(Default)]
pub struct ViolationMapper {
    form_renderer: Option<Arc<dyn FormRendererInterface>>,
    translator: Option<Arc<dyn TranslatorInterface>>,
    metadata_factory: Option<Arc<dyn MetadataFactoryInterface>>,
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

/// `$value[$element] ?? null` of an array or an `\ArrayAccess`, else null.
fn value_at(value: &Value, element: &str) -> Result<Value, Thrown> {
    match value {
        Value::Array(array) => Ok(array
            .get(&Key::from_bytes(element.as_bytes()))
            .cloned()
            .unwrap_or(Value::Null)),
        Value::Object(object) => {
            let offset = Value::from(element);
            match object.offset_exists(&offset).transpose()? {
                Some(true) => Ok(object
                    .offset_get(&offset)
                    .transpose()?
                    .unwrap_or(Value::Null)),
                _ => Ok(Value::Null),
            }
        }
        _ => Ok(Value::Null),
    }
}

/// `$originForms`: the forms that the elements of a reconstructed property
/// path come from, by the offset in the path.
type OriginForms = HashMap<usize, FormRef>;

/// The search of the form that a property path maps to.
struct Matcher<'a> {
    metadata_factory: Option<&'a dyn MetadataFactoryInterface>,
    root: &'a FormRef,
    allow_non_synchronized: bool,
    origin_forms: OriginForms,
}

impl Matcher<'_> {
    /// `acceptsErrors($form)`.
    fn accepts_errors(&self, form: &FormRef) -> bool {
        self.allow_non_synchronized || form.is_synchronized()
    }

    /// `matchChild($form, $it, $originForms)`: the child that the start of
    /// the path at the cursor's position maps to.
    fn match_child(&self, form: &FormRef, it: &mut Cursor) -> Result<Option<FormRef>, Error> {
        let mut chunk = String::new();
        let mut found: Option<(usize, &Vec<FormRef>)> = None;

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
        let mut children: HashMap<String, Vec<FormRef>> = HashMap::new();
        for child in &all_children {
            children
                .entry(property_path_string(child))
                .or_default()
                .push(child.clone());
        }
        let start_index = it.valid().then_some(it.key);
        let origin = start_index.and_then(|index| self.origin_forms.get(&index));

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

            if let Some(candidates) = children.get(&chunk) {
                found = Some((it.key, candidates));
            }

            it.next();
        }

        // The keys of the validated collection can differ from the names of its entries, e.g. when an adder appended them
        if let Some(start_index) = start_index
            && found.is_none_or(|(found_at_index, _)| found_at_index == start_index)
            && let Some(entry) = self.match_entry(
                &all_children,
                found.map_or(&[], |(_, candidates)| candidates.as_slice()),
                it,
                start_index,
            )?
        {
            it.seek(start_index);

            return Ok(Some(entry));
        }

        let Some((found_at_index, candidates)) = found else {
            // No child matched the violation path verbatim: retry with
            // camelized paths.
            return match start_index {
                Some(start_index) => self.match_camelized_child(&all_children, it, start_index),
                None => Ok(None),
            };
        };

        if let Some(origin) = origin
            && candidates.iter().any(|child| Arc::ptr_eq(child, origin))
        {
            it.seek(found_at_index);
            return Ok(Some(origin.clone()));
        }

        self.select_candidate(candidates, it, found_at_index)
    }

    /// The entry of a collection that holds the object that the validator
    /// found at `start_index`, when none of the candidates holds it.
    fn match_entry(
        &self,
        children: &[FormRef],
        candidates: &[FormRef],
        it: &mut Cursor,
        start_index: usize,
    ) -> Result<Option<FormRef>, Error> {
        let mut entries = Vec::new();
        for child in children {
            if child
                .get_property_path()
                .is_some_and(|path| path.get_length() == 1 && path.is_index(0) == Ok(true))
            {
                let data = child.get_data()?;
                if data.as_object().is_some() {
                    entries.push((data, child));
                }
            }
        }
        if entries.is_empty() {
            return Ok(None);
        }

        let Some(data) = self.get_validated_value(it, start_index)? else {
            return Ok(None);
        };
        let Some((_, entry)) = entries.iter().find(|(entry, _)| entry.identical(&data)) else {
            return Ok(None);
        };
        for candidate in candidates {
            if data.identical(&candidate.get_data()?) {
                return Ok(None);
            }
        }
        Ok(Some(Arc::clone(entry)))
    }

    /// `getValidatedValue($it, $index, $originForms)`: the value that the
    /// validator found at the given offset of the path, or nothing if the
    /// path has the name of a form there.
    fn get_validated_value(&self, it: &mut Cursor, index: usize) -> Result<Option<Value>, Error> {
        // The path starts with the property paths of the origin forms, what follows is relative to the data of the last one
        let (start, form) = match self.origin_forms.iter().max_by_key(|(start, _)| **start) {
            Some((start, form)) => {
                let length = form
                    .get_property_path()
                    .map_or_default(|path| path.get_length());
                (start + length, form)
            }
            None => (0, self.root),
        };

        if index < start {
            return Ok(None);
        }

        let mut value = form.get_data()?;

        it.seek(start);
        while it.valid() && it.key <= index {
            let element = it.current().to_owned();
            let is_index = it.is_index();
            it.next();

            if is_index {
                value = match value_at(&value, &element) {
                    Ok(value) => value,
                    // Some collections reject string keys, e.g. \SplObjectStorage
                    Err(_) => return Ok(None),
                };
                continue;
            }

            let Some(metadata) = self
                .metadata_factory
                .filter(|_| value.as_object().is_some())
                .and_then(|factory| factory.get_metadata_for(&value).ok())
            else {
                return Ok(None);
            };
            let Some(metadata) = metadata.downcast_ref::<SharedClassMetadata>() else {
                return Ok(None);
            };

            let mut member: Option<Arc<MemberMetadata>> = None;

            let candidates = metadata.read().get_property_metadata_refs(&element);
            for candidate in candidates {
                // When both a property and its getter have constraints, the path of an entry comes from the one that cascades
                if member.is_none()
                    || candidate.get_cascading_strategy() == CascadingStrategy::Cascade
                {
                    member = Some(candidate);
                }
            }

            value = match member {
                Some(member) => member
                    .get_property_value(&value)
                    .map_err(|e| Error::php(e.to_thrown()))?,
                None => Value::Null,
            };
        }

        Ok(Some(value))
    }

    /// `matchCamelizedChild($id, $it, $startIndex, $originForms)`.
    fn match_camelized_child(
        &self,
        children: &[FormRef],
        it: &mut Cursor,
        start_index: usize,
    ) -> Result<Option<FormRef>, Error> {
        let mut candidates: &[FormRef] = &[];
        let mut chunk = String::new();
        let mut found_at_index = None;
        let mut camelized_children: HashMap<String, Vec<FormRef>> = HashMap::new();
        for child in children {
            camelized_children
                .entry(camelize_path(child))
                .or_default()
                .push(child.clone());
        }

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

            if let Some(children) = camelized_children.get(&chunk) {
                candidates = children.as_slice();
                found_at_index = Some(it.key);
            }
            it.next();
        }

        found_at_index.map_or(Ok(None), |index| {
            self.select_candidate(candidates, it, index)
        })
    }

    /// `selectCandidate($candidates, $it, $foundAtIndex, $originForms)`:
    /// the candidate through which the longest part of the property path
    /// can be matched, the last one on a tie.
    fn select_candidate(
        &self,
        candidates: &[FormRef],
        it: &mut Cursor,
        found_at_index: usize,
    ) -> Result<Option<FormRef>, Error> {
        let mut target = candidates.last();

        if candidates.len() > 1 {
            let mut deepest_index = 0;

            for candidate in candidates {
                it.seek(found_at_index);

                let index = self.match_descendants(candidate, it)?;
                if deepest_index <= index {
                    target = Some(candidate);
                    deepest_index = index;
                }
            }
        }

        it.seek(found_at_index);

        Ok(target.cloned())
    }

    /// `matchDescendants($form, $it, $originForms)`: the index of the last
    /// element of the property path that the mapping can reach through the
    /// descendants of the form.
    fn match_descendants(&self, form: &FormRef, it: &mut Cursor) -> Result<usize, Error> {
        let mut index = it.key;
        let mut form = form.clone();

        it.next();
        while self.accepts_errors(&form) && it.valid() {
            let Some(child) = self.match_child(&form, it)? else {
                break;
            };
            form = child;
            index = it.key;
            it.next();
        }

        Ok(index)
    }
}

impl ViolationMapper {
    /// `new ViolationMapper($formRenderer, $translator, $metadataFactory)`.
    pub fn new(
        form_renderer: Option<Arc<dyn FormRendererInterface>>,
        translator: Option<Arc<dyn TranslatorInterface>>,
        metadata_factory: Option<Arc<dyn MetadataFactoryInterface>>,
    ) -> Self {
        Self {
            form_renderer,
            translator,
            metadata_factory,
        }
    }

    /// `reconstructPath($violationPath, $origin)`: the violation path
    /// with the child forms (`children[...]`) replaced by their property
    /// paths. Notes in `origin_forms` where each of them is.
    fn reconstruct_path(
        violation_path: &ViolationPath,
        origin: &FormRef,
        origin_forms: &mut OriginForms,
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
                if let Ok(offset) = usize::try_from(i) {
                    origin_forms.insert(offset, scope.clone());
                }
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

/// The violation as the cause of an error, which a form keeps. A form in the
/// violation must not keep itself alive through its own error, so the
/// violation gets [`own_form_object`].
fn cause(violation: &ViolationRef) -> ViolationRef {
    let root = form_of(violation.get_root());
    let invalid_value = form_of(violation.get_invalid_value());
    if root.is_none() && invalid_value.is_none() {
        return Arc::clone(violation);
    }
    let mut cause = ConstraintViolation::clone(violation);
    if let Some(form) = root {
        cause = cause.with_root(own_form_object(&form));
    }
    if let Some(form) = invalid_value {
        cause = cause.with_invalid_value(own_form_object(&form));
    }
    Arc::new(cause)
}

impl ViolationMapperInterface for ViolationMapper {
    fn map_violation(
        &self,
        violation: &ViolationRef,
        form: &FormRef,
        allow_non_synchronized: bool,
    ) -> Result<(), Error> {
        // The scope is the most specific form found so far that the error
        // is mapped to. The mapper then looks for more specific matches in
        // the children of the scope.
        let mut violation_path = None;
        let mut relative_path = None;
        let mut origin_forms = OriginForms::new();
        let mut found = false;

        // No ViolationPath for an empty property path.
        if !violation.get_property_path().is_empty() {
            let path = ViolationPath::new(violation.get_property_path())?;
            relative_path = Self::reconstruct_path(&path, form, &mut origin_forms)?;
            violation_path = Some(path);
        }

        let matcher = Matcher {
            metadata_factory: self.metadata_factory.as_deref(),
            root: form,
            allow_non_synchronized,
            origin_forms,
        };

        // An empty violation path: the violation belongs to the root form.
        let mut scope = form.clone();

        // Mapping goes from the root form to the leaf forms; it stops at
        // a form that is not synchronized.
        if let Some(relative_path) = &relative_path {
            // Usually the root is the form; with an unmapped form in the
            // path, it is the last unmapped form found.
            scope = relative_path.get_root().clone();
            let mut it = Cursor::new(&**relative_path);

            while matcher.accepts_errors(&scope) {
                let Some(child) = matcher.match_child(&scope, &mut it)? else {
                    break;
                };
                scope = child;
                it.next();
                found = true;
            }
        }

        // An error in the data under a form inheriting its parent data that
        // matches none of its children: map it to the innermost directly
        // mapped form of the violation path ("children[foo].children[bar]
        // .data.baz" -> "bar").
        if let Some(violation_path) = &violation_path
            && !found
        {
            scope = form.clone();
            let mut it = violation_path.get_iterator();

            while matcher.accepts_errors(&scope) && it.valid() && it.maps_form() {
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
        while matcher.accepts_errors(&scope) {
            let Some((_, target)) = error_mapping(&scope)
                .into_iter()
                .find(|(property_path, _)| property_path == ".")
            else {
                break;
            };
            scope = MappingRule::new(scope.clone(), ".", target).get_target()?;
        }

        // Only add the error if the form is synchronized.
        if !matcher.accepts_errors(&scope) {
            return Ok(());
        }

        if violation
            .get_constraint()
            .is_some_and(|constraint| constraint.is_a(FILE_CONSTRAINT))
            // the File constraint reports upload errors with their UPLOAD_ERR_* code
            && violation.get_code().is_some_and(|code| {
                !code.is_empty() && code.bytes().all(|byte| byte.is_ascii_digit())
            })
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
            ViolationObject::value(cause(violation)),
        ))
    }
}
