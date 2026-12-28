//! `serialize()` and `unserialize()` of the metadata and its constraints:
//! the `__serialize()` and `__unserialize()` of `Constraint`,
//! `GenericMetadata`, `MemberMetadata` and `ClassMetadata`.
//!
//! The serialized form is PHP's, byte for byte (checked on recorded
//! strings, `scripts/record.sh validator-serialize`): a constraint is its
//! public properties with `groups` set (reading it sets `['Default']`, as
//! upstream's `__serialize()` does), the metadata the arrays upstream's
//! `__serialize()` methods build, without their empty entries. An object
//! met twice (a constraint in `constraints` and in `constraintsByGroup`, a
//! member in `members` and in `properties`) is written once and then
//! referred to, as PHP writes it. A closure cannot be serialized, as in
//! PHP.
//!
//! PHP's `unserialize()` sets the properties of a constraint without its
//! constructor; Rust constraints are built by their constructors only, so
//! a constraint is rebuilt with its constructor, its serialized
//! properties passed as named arguments, then given its groups. A class
//! unserialize does not know (neither metadata nor a constraint class of
//! the registry, [`crate::constraints::arguments`]) is an error.
//!
//! The `__serialize()`/`__unserialize()` methods of Constraint.php and
//! Mapping/{Generic,Member,Class}Metadata.php, gathered here.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::serialize::{Classes, Unserializer, serialize};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpString, Thrown, Value};

use crate::constraint::ConstraintRef;
use crate::constraints::arguments::{Arguments, factory, is_constraint_class, new_constraint};
use crate::constraints::group_sequence::GroupSequence;
use crate::exception::{Class, Error};
use crate::mapping::class_metadata::{ClassMetadata, MemberId};
use crate::mapping::generic_metadata::{AutoMappingStrategy, GenericMetadata};
use crate::mapping::member_metadata::{MemberKind, MemberMetadata};
use crate::mapping::{CascadingStrategy, TraversalStrategy};
use crate::validator::ConstraintObject;

/// `ClassMetadata`'s class.
pub const CLASS_METADATA: &str = "Symfony\\Component\\Validator\\Mapping\\ClassMetadata";
/// `PropertyMetadata`'s class.
pub const PROPERTY_METADATA: &str = "Symfony\\Component\\Validator\\Mapping\\PropertyMetadata";
/// `GetterMetadata`'s class.
pub const GETTER_METADATA: &str = "Symfony\\Component\\Validator\\Mapping\\GetterMetadata";

/// The address of the object behind an `Arc`, its identity.
fn address<T: ?Sized>(arc: &Arc<T>) -> *const () {
    Arc::as_ptr(arc).cast()
}

/// Whether PHP's `array_filter()` keeps the value (it is truthy).
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Int(i) => *i != 0,
        Value::Float(f) => *f != 0.0,
        Value::String(s) => !(s.as_bytes().is_empty() || s.as_bytes() == b"0"),
        Value::Array(array) => !array.is_empty(),
        _ => true,
    }
}

/// `array_filter($entries)`.
fn filtered(entries: Vec<(&str, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        if truthy(&value) {
            array.insert(key, value);
        }
    }
    array
}

/// Builds the objects that `serialize()` writes: one generic object per
/// PHP object, so that an object met twice is written once.
#[derive(Default)]
struct Writer {
    objects: HashMap<*const (), Value>,
}

impl Writer {
    /// `Constraint::__serialize()`.
    fn constraint(&mut self, constraint: &ConstraintRef) -> Result<Value, Error> {
        if let Some(object) = self.objects.get(&address(constraint)) {
            return Ok(object.clone());
        }
        // Initialize "groups" option if it is not set
        constraint.groups();
        let nested: HashMap<*const (), ConstraintRef> = constraint
            .nested_constraints()
            .into_iter()
            .map(|nested| (address(&nested), nested))
            .collect();
        let mut properties = PhpArray::new();
        for (key, value) in constraint.properties().iter() {
            properties.insert(key.clone(), self.value(value, &nested)?);
        }
        let object = Value::new_object(GenericObject::new(constraint.class(), properties));
        self.objects.insert(address(constraint), object.clone());
        Ok(object)
    }

    /// A property value: nested constraints and other objects as their
    /// properties.
    fn value(
        &mut self,
        value: &Value,
        nested: &HashMap<*const (), ConstraintRef>,
    ) -> Result<Value, Error> {
        match value {
            Value::Array(array) => {
                let mut copy = PhpArray::new();
                for (key, item) in array.iter() {
                    copy.insert(key.clone(), self.value(item, nested)?);
                }
                Ok(Value::Array(copy))
            }
            Value::Object(object) => self.object(object, nested),
            other => Ok(other.clone()),
        }
    }

    fn object(
        &mut self,
        object: &Object,
        nested: &HashMap<*const (), ConstraintRef>,
    ) -> Result<Value, Error> {
        if object.class().eq_ignore_ascii_case("Closure") {
            return Err(Error::php(Thrown::new(
                "Exception",
                "Serialization of 'Closure' is not allowed",
                0,
            )));
        }
        if let Some(constraint) = nested.get(&address(object)) {
            return self.constraint(constraint);
        }
        if let Some(constraint) = object.downcast_ref::<ConstraintObject>() {
            return self.constraint(&constraint.0);
        }
        if object
            .downcast_ref::<php2rs_compatibility_tools::value::object::EnumCase>()
            .is_some()
        {
            return Ok(Value::Object(object.clone()));
        }
        if let Some(copy) = self.objects.get(&address(object)) {
            return Ok(copy.clone());
        }
        let mut properties = PhpArray::new();
        for (key, item) in object.properties().iter() {
            properties.insert(key.clone(), self.value(item, &HashMap::new())?);
        }
        let copy = Value::new_object(GenericObject::new(object.class(), properties));
        self.objects.insert(address(object), copy.clone());
        Ok(copy)
    }

    fn constraints(&mut self, constraints: &[ConstraintRef]) -> Result<Value, Error> {
        let mut list = Vec::with_capacity(constraints.len());
        for constraint in constraints {
            list.push(self.constraint(constraint)?);
        }
        Ok(Value::Array(PhpArray::list(list)))
    }

    /// `GenericMetadata::__serialize()`, before `array_filter()`.
    fn generic(&mut self, generic: &GenericMetadata) -> Result<Vec<(&'static str, Value)>, Error> {
        let mut by_group = PhpArray::new();
        for (group, constraints) in &generic.constraints_by_group {
            by_group.insert(group.as_str(), self.constraints(constraints)?);
        }
        Ok(vec![
            ("constraints", self.constraints(&generic.constraints)?),
            ("constraintsByGroup", Value::Array(by_group)),
            (
                "cascadingStrategy",
                cascading_value(generic.cascading_strategy),
            ),
            (
                "traversalStrategy",
                traversal_value(generic.traversal_strategy, TraversalStrategy::NONE),
            ),
            (
                "autoMappingStrategy",
                match generic.auto_mapping_strategy {
                    AutoMappingStrategy::None => Value::Null,
                    other => Value::Int(other as i64),
                },
            ),
            (
                "cascadeGroups",
                generic
                    .cascade_groups
                    .as_ref()
                    .map_or(Value::Null, |groups| {
                        Value::Array(PhpArray::list(
                            groups.iter().map(|group| Value::from(group.as_str())),
                        ))
                    }),
            ),
        ])
    }

    /// `MemberMetadata::__serialize()`.
    fn member(&mut self, member: &Arc<MemberMetadata>) -> Result<Value, Error> {
        if let Some(object) = self.objects.get(&address(member)) {
            return Ok(object.clone());
        }
        let mut properties = filtered(self.generic(&member.generic)?);
        properties.insert("class", Value::from(member.class.as_str()));
        properties.insert("name", Value::from(member.name.as_str()));
        properties.insert("property", Value::from(member.property.as_str()));
        let object = Value::new_object(GenericObject::new(member_class(&member.kind), properties));
        self.objects.insert(address(member), object.clone());
        Ok(object)
    }

    /// `ClassMetadata::__serialize()`.
    fn class(&mut self, metadata: &ClassMetadata) -> Result<Value, Error> {
        let mut entries = vec![
            (
                "cascadingStrategy",
                cascading_value(metadata.cascading_strategy),
            ),
            (
                "traversalStrategy",
                traversal_value(metadata.traversal_strategy, TraversalStrategy::IMPLICIT),
            ),
        ];
        // `+ parent::__serialize()` (filtered): the keys above stay
        for (key, value) in self.generic(&metadata.generic)? {
            if truthy(&value) && !entries.iter().any(|(k, _)| *k == key) {
                entries.push((key, value));
            }
        }
        let member = |writer: &mut Self, id: &MemberId| writer.member(&metadata.member_ref(*id));
        let mut getters = PhpArray::new();
        for (property, id) in &metadata.getters {
            getters.insert(property.as_str(), member(self, id)?);
        }
        let mut members = PhpArray::new();
        for (property, ids) in &metadata.members {
            let mut list = Vec::with_capacity(ids.len());
            for id in ids {
                list.push(member(self, id)?);
            }
            members.insert(property.as_str(), Value::Array(PhpArray::list(list)));
        }
        let mut properties = PhpArray::new();
        for (property, id) in &metadata.properties {
            properties.insert(property.as_str(), member(self, id)?);
        }
        let group_sequence = match &metadata.group_sequence {
            Some(sequence) => {
                let object: Object = Arc::new(sequence.clone());
                self.object(&object, &HashMap::new())?
            }
            None => Value::Null,
        };
        entries.extend([
            ("getters", Value::Array(getters)),
            ("groupSequence", group_sequence),
            (
                "groupSequenceProvider",
                Value::Bool(metadata.group_sequence_provider),
            ),
            (
                "groupProvider",
                metadata
                    .group_provider
                    .as_deref()
                    .map_or(Value::Null, Value::from),
            ),
            (
                "cascadeCurrentGroup",
                Value::Bool(metadata.cascade_current_group),
            ),
            ("members", Value::Array(members)),
            ("name", Value::from(metadata.name.as_str())),
            ("properties", Value::Array(properties)),
            ("defaultGroup", Value::from(metadata.default_group.as_str())),
        ]);
        Ok(Value::new_object(GenericObject::new(
            CLASS_METADATA,
            filtered(entries),
        )))
    }
}

fn cascading_value(strategy: CascadingStrategy) -> Value {
    match strategy {
        CascadingStrategy::None => Value::Null,
        CascadingStrategy::Cascade => Value::Int(CascadingStrategy::Cascade as i64),
    }
}

fn traversal_value(strategy: TraversalStrategy, default: TraversalStrategy) -> Value {
    if strategy == default {
        Value::Null
    } else {
        Value::Int(i64::from(strategy.0))
    }
}

const fn member_class(kind: &MemberKind) -> &'static str {
    match kind {
        MemberKind::Property => PROPERTY_METADATA,
        MemberKind::Getter => GETTER_METADATA,
    }
}

/// `serialize($constraint)`.
///
/// # Errors
///
/// PHP's `Exception` for a closure in the constraint.
pub fn serialize_constraint(constraint: &ConstraintRef) -> Result<PhpString, Error> {
    Ok(serialize(&Writer::default().constraint(constraint)?))
}

/// `serialize($memberMetadata)`.
///
/// # Errors
///
/// PHP's `Exception` for a closure in a constraint.
pub fn serialize_member_metadata(member: &MemberMetadata) -> Result<PhpString, Error> {
    Ok(serialize(
        &Writer::default().member(&Arc::new(member.clone()))?,
    ))
}

/// `serialize($classMetadata)`.
///
/// # Errors
///
/// PHP's `Exception` for a closure in a constraint.
pub fn serialize_class_metadata(metadata: &ClassMetadata) -> Result<PhpString, Error> {
    Ok(serialize(&Writer::default().class(metadata)?))
}

/// The classes of the objects in serialized data (`O:<n>:"<class>"`).
fn object_classes(data: &[u8]) -> Vec<String> {
    let mut classes = Vec::new();
    let mut i = 0;
    while let Some(start) = data[i..].windows(2).position(|w| w == b"O:") {
        let mut j = i + start + 2;
        let digits = data[j..].iter().take_while(|b| b.is_ascii_digit()).count();
        let length = std::str::from_utf8(&data[j..j + digits])
            .ok()
            .and_then(|n| n.parse::<usize>().ok());
        j += digits;
        if let Some(length) = length
            && data.get(j..j + 2) == Some(b":\"")
            && let Some(name) = data.get(j + 2..j + 2 + length)
        {
            classes.push(String::from_utf8_lossy(name).into_owned());
            i = j + 2 + length;
        } else {
            i = j;
        }
    }
    classes
}

fn invalid(message: impl Into<String>) -> Error {
    Error::new(Class::Validator, message)
}

/// `unserialize($data)` with the metadata and constraint classes allowed.
fn unserialize_value(data: &[u8]) -> Result<Value, Error> {
    let mut classes = Classes::new();
    for class in object_classes(data) {
        let known = [
            CLASS_METADATA,
            PROPERTY_METADATA,
            GETTER_METADATA,
            GroupSequence::CLASS,
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(&class))
            || is_constraint_class(&class);
        if known {
            classes.allow(&class);
        }
    }
    let constants = Registry::empty();
    Unserializer::new(&classes, &constants)
        .unserialize(data)
        .map_err(Error::php)?
        .ok_or_else(|| invalid("unserialize(): the data is not a serialized value"))
}

/// Rebuilds the objects that `unserialize()` read.
#[derive(Default)]
struct Reader {
    constraints: HashMap<*const (), ConstraintRef>,
    members: HashMap<*const (), Arc<MemberMetadata>>,
}

fn object_of<'a>(value: &'a Value, what: &str) -> Result<&'a Object, Error> {
    match value {
        Value::Object(object) => Ok(object),
        other => Err(invalid(format!(
            "Expected {what}, \"{}\" given.",
            other.debug_type()
        ))),
    }
}

fn string_of(properties: &PhpArray, key: &str) -> String {
    prop(properties, key)
        .and_then(Value::to_php_string)
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

fn int_of(properties: &PhpArray, key: &str) -> Option<i64> {
    match prop(properties, key) {
        Some(Value::Int(i)) => Some(*i),
        _ => None,
    }
}

impl Reader {
    /// `Constraint::__unserialize()`: the constraint rebuilt with its
    /// constructor.
    fn constraint(&mut self, object: &Object) -> Result<ConstraintRef, Error> {
        if let Some(constraint) = self.constraints.get(&address(object)) {
            return Ok(constraint.clone());
        }
        let class = object.class().to_owned();
        let Some(factory) = factory(&class) else {
            return Err(invalid(format!("\"{class}\" is not a constraint class.")));
        };
        let mut arguments = Arguments::new();
        let mut groups = None;
        for (key, value) in object.properties().iter() {
            let Key::Str(name) = key else {
                continue;
            };
            let name = name.to_string_lossy().into_owned();
            let value = self.value(value)?;
            if name == "groups" {
                groups = Some(value);
                continue;
            }
            // A property the constructor sets by itself (`Positive`'s
            // `value`, a fixed message) is no parameter: checked below
            if factory.signature.parameters.contains(&name.as_str()) {
                arguments.0.push((Some(name), value));
            }
        }
        let constraint = new_constraint(&class, arguments)?;
        if let Some(Value::Array(groups)) = groups {
            constraint.base().set_groups(
                groups
                    .values()
                    .filter_map(Value::to_php_string)
                    .map(|g| g.to_string_lossy().into_owned())
                    .collect(),
            );
        }
        // A compound constraint makes its nested constraints by itself: the
        // groups they got later (the implicit group of the class) are not
        // arguments
        if !factory.signature.parameters.contains(&"constraints") {
            restore_nested_groups(&constraint, object);
        }
        // The constraint must hold the properties that were read, as the
        // one PHP makes without its constructor does
        if serialize_constraint(&constraint)? != serialize(&Value::Object(object.clone())) {
            return Err(invalid(format!(
                "The properties of \"{class}\" cannot be restored by its constructor."
            )));
        }
        self.constraints.insert(address(object), constraint.clone());
        Ok(constraint)
    }

    /// A property value: constraint objects as the constraints they are.
    fn value(&mut self, value: &Value) -> Result<Value, Error> {
        match value {
            Value::Array(array) => {
                let mut copy = PhpArray::new();
                for (key, item) in array.iter() {
                    copy.insert(key.clone(), self.value(item)?);
                }
                Ok(Value::Array(copy))
            }
            Value::Object(object) if is_constraint_class(object.class()) => {
                Ok(ConstraintObject::value(self.constraint(object)?))
            }
            other => Ok(other.clone()),
        }
    }

    fn constraint_list(&mut self, value: Option<&Value>) -> Result<Vec<ConstraintRef>, Error> {
        let Some(Value::Array(list)) = value else {
            return Ok(Vec::new());
        };
        list.values()
            .map(|item| self.constraint(object_of(item, "a constraint")?))
            .collect()
    }

    /// `GenericMetadata::__unserialize()`.
    fn generic(&mut self, properties: &PhpArray) -> Result<GenericMetadata, Error> {
        let mut generic = GenericMetadata::new();
        generic.constraints = self.constraint_list(prop(properties, "constraints"))?;
        if let Some(Value::Array(by_group)) = prop(properties, "constraintsByGroup") {
            for (group, list) in by_group.iter() {
                let group = match group {
                    Key::Str(s) => s.to_string_lossy().into_owned(),
                    Key::Int(i) => i.to_string(),
                };
                let list = self.constraint_list(Some(list))?;
                generic.constraints_by_group.push((group, list));
            }
        }
        if int_of(properties, "cascadingStrategy") == Some(CascadingStrategy::Cascade as i64) {
            generic.cascading_strategy = CascadingStrategy::Cascade;
        }
        if let Some(strategy) = int_of(properties, "traversalStrategy") {
            generic.traversal_strategy = TraversalStrategy(u8::try_from(strategy).unwrap_or(0));
        }
        generic.auto_mapping_strategy = match int_of(properties, "autoMappingStrategy") {
            Some(1) => AutoMappingStrategy::Enabled,
            Some(2) => AutoMappingStrategy::Disabled,
            _ => AutoMappingStrategy::None,
        };
        if let Some(Value::Array(groups)) = prop(properties, "cascadeGroups") {
            generic.cascade_groups = Some(
                groups
                    .values()
                    .filter_map(Value::to_php_string)
                    .map(|g| g.to_string_lossy().into_owned())
                    .collect(),
            );
        }
        Ok(generic)
    }

    /// `MemberMetadata::__unserialize()`.
    fn member(&mut self, object: &Object) -> Result<Arc<MemberMetadata>, Error> {
        if let Some(member) = self.members.get(&address(object)) {
            return Ok(member.clone());
        }
        let kind = if object.class().eq_ignore_ascii_case(PROPERTY_METADATA) {
            MemberKind::Property
        } else if object.class().eq_ignore_ascii_case(GETTER_METADATA) {
            MemberKind::Getter
        } else {
            return Err(invalid(format!(
                "\"{}\" is not member metadata.",
                object.class()
            )));
        };
        let properties = object.properties();
        let member = Arc::new(MemberMetadata {
            generic: self.generic(&properties)?,
            class: string_of(&properties, "class"),
            name: string_of(&properties, "name"),
            property: string_of(&properties, "property"),
            kind,
        });
        self.members.insert(address(object), member.clone());
        Ok(member)
    }

    /// `ClassMetadata::__unserialize()`.
    fn class(&mut self, object: &Object) -> Result<ClassMetadata, Error> {
        if !object.class().eq_ignore_ascii_case(CLASS_METADATA) {
            return Err(invalid(format!(
                "\"{}\" is not class metadata.",
                object.class()
            )));
        }
        let properties = object.properties();
        let mut metadata = ClassMetadata::new(&string_of(&properties, "name"));
        metadata.generic = self.generic(&properties)?;
        metadata.default_group = string_of(&properties, "defaultGroup");
        // The class's own strategies hide the generic ones, which are
        // never written: they stay at their defaults
        metadata.cascading_strategy = metadata.generic.cascading_strategy;
        metadata.traversal_strategy = match int_of(&properties, "traversalStrategy") {
            Some(strategy) => TraversalStrategy(u8::try_from(strategy).unwrap_or(0)),
            None => TraversalStrategy::IMPLICIT,
        };
        let defaults = GenericMetadata::new();
        metadata.generic.cascading_strategy = defaults.cascading_strategy;
        metadata.generic.traversal_strategy = defaults.traversal_strategy;

        let mut ids: HashMap<*const (), MemberId> = HashMap::new();
        let mut id_of = |reader: &mut Self, metadata: &mut ClassMetadata, value: &Value| {
            let object = object_of(value, "member metadata")?;
            if let Some(id) = ids.get(&address(object)) {
                return Ok::<_, Error>(*id);
            }
            let member = reader.member(object)?;
            let id = MemberId(metadata.arena.len());
            metadata.arena.push(member);
            ids.insert(address(object), id);
            Ok(id)
        };
        if let Some(Value::Array(members)) = prop(&properties, "members") {
            for (property, list) in members.iter() {
                let Value::Array(list) = list else { continue };
                let mut member_ids = Vec::with_capacity(list.len());
                for item in list.values() {
                    member_ids.push(id_of(self, &mut metadata, item)?);
                }
                metadata.members.push((key_name(property), member_ids));
            }
        }
        for (key, index) in [("properties", true), ("getters", false)] {
            if let Some(Value::Array(entries)) = prop(&properties, key) {
                for (property, item) in entries.iter() {
                    let id = id_of(self, &mut metadata, item)?;
                    let entry = (key_name(property), id);
                    if index {
                        metadata.properties.push(entry);
                    } else {
                        metadata.getters.push(entry);
                    }
                }
            }
        }
        if let Some(Value::Object(sequence)) = prop(&properties, "groupSequence") {
            metadata.group_sequence = GroupSequence::from_properties(&sequence.properties());
        }
        metadata.group_sequence_provider = matches!(
            prop(&properties, "groupSequenceProvider"),
            Some(Value::Bool(true))
        );
        metadata.group_provider = match prop(&properties, "groupProvider") {
            Some(Value::String(provider)) => Some(provider.to_string_lossy().into_owned()),
            _ => None,
        };
        metadata.cascade_current_group = matches!(
            prop(&properties, "cascadeCurrentGroup"),
            Some(Value::Bool(true))
        );
        Ok(metadata)
    }
}

/// `$properties[$key]`.
fn prop<'a>(properties: &'a PhpArray, key: &str) -> Option<&'a Value> {
    properties.get(&Key::Str(PhpString::from(key)))
}

fn key_name(key: &Key) -> String {
    match key {
        Key::Str(s) => s.to_string_lossy().into_owned(),
        Key::Int(i) => i.to_string(),
    }
}

/// The properties of upstream's `ClassMetadata::__serialize()`, as the
/// object `serialize()` writes holds them.
///
/// # Errors
///
/// PHP's `Exception` for a closure in a constraint.
pub fn class_metadata_properties(metadata: &ClassMetadata) -> Result<PhpArray, Error> {
    match Writer::default().class(metadata)? {
        Value::Object(object) => Ok(object.properties()),
        _ => Ok(PhpArray::new()),
    }
}

/// The class metadata of an object that `unserialize()` made (upstream's
/// `__unserialize()`).
///
/// # Errors
///
/// A value that is not class metadata, and what the constructor of one
/// of its constraints throws.
pub fn class_metadata_of(value: &Value) -> Result<ClassMetadata, Error> {
    Reader::default().class(object_of(value, "class metadata")?)
}

/// `unserialize($data)` of a serialized constraint.
///
/// # Errors
///
/// Data that is not a serialized constraint, and what its constructor
/// throws.
pub fn unserialize_constraint(data: &[u8]) -> Result<ConstraintRef, Error> {
    let value = unserialize_value(data)?;
    Reader::default().constraint(object_of(&value, "a constraint")?)
}

/// `unserialize($data)` of a serialized `GroupSequence`.
///
/// # Errors
///
/// Data that is not a serialized `GroupSequence`.
pub fn unserialize_group_sequence(data: &[u8]) -> Result<GroupSequence, Error> {
    let value = unserialize_value(data)?;
    let object = object_of(&value, "a group sequence")?;
    if !object.class().eq_ignore_ascii_case(GroupSequence::CLASS) {
        return Err(invalid(format!(
            "\"{}\" is not a group sequence.",
            object.class()
        )));
    }
    GroupSequence::from_properties(&object.properties())
        .ok_or_else(|| invalid("The groups of a group sequence must be an array."))
}

/// `unserialize($data)` of serialized member metadata.
///
/// # Errors
///
/// Data that is not serialized member metadata, and what the constructor
/// of one of its constraints throws.
pub fn unserialize_member_metadata(data: &[u8]) -> Result<MemberMetadata, Error> {
    let value = unserialize_value(data)?;
    let member = Reader::default().member(object_of(&value, "member metadata")?)?;
    Ok(Arc::unwrap_or_clone(member))
}

/// `unserialize($data)` of serialized class metadata.
///
/// # Errors
///
/// Data that is not serialized class metadata, and what the constructor
/// of one of its constraints throws.
pub fn unserialize_class_metadata(data: &[u8]) -> Result<ClassMetadata, Error> {
    let value = unserialize_value(data)?;
    Reader::default().class(object_of(&value, "class metadata")?)
}

/// `unserialize(serialize($metadata))`: a copy that shares no object with
/// the original, as a cache keeps it.
///
/// # Errors
///
/// What [`serialize_class_metadata`] and [`unserialize_class_metadata`]
/// fail with.
pub fn copy_class_metadata(metadata: &ClassMetadata) -> Result<ClassMetadata, Error> {
    unserialize_class_metadata(serialize_class_metadata(metadata)?.as_bytes())
}

/// Gives the nested constraints of a compound constraint the groups that
/// were read.
fn restore_nested_groups(constraint: &ConstraintRef, object: &Object) {
    let properties = object.properties();
    let Some(Value::Array(nested)) = properties.get(&Key::from("constraints")) else {
        return;
    };
    for (constraint, value) in constraint.nested_constraints().iter().zip(nested.values()) {
        let Value::Object(object) = value else {
            continue;
        };
        match object.properties().get(&Key::from("groups")) {
            Some(Value::Array(groups)) => constraint.base().set_groups(
                groups
                    .values()
                    .filter_map(Value::to_php_string)
                    .map(|group| group.to_string_lossy().into_owned())
                    .collect(),
            ),
            _ => constraint.base().unset_groups(),
        }
        restore_nested_groups(constraint, object);
    }
}
