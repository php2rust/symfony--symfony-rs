//! The mapping metadata, the metadata factories, the loaders and the
//! discriminator resolvers as PHP objects, whose methods are called by
//! name, and objects of an application's own classes in their place.
//!
//! Not there: `ClassMetadata::getReflectionClass()`, and an object of an
//! application's own class as an `AttributeMetadataInterface` or a
//! `ClassMetadataInterface`. A change of the metadata that a factory gave
//! does not reach the factory.
//!
//! Upstream: none

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use php2rs_compatibility_tools::value::deep_clone::{DeepCloner, NotInstantiable};
use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value, ops};
use symfony_property_access::PropertyPath;

use crate::mapping::factory::ClassMetadataFactoryInterface;
use crate::mapping::loader::LoaderInterface;
use crate::mapping::serialization::{
    ATTRIBUTE_METADATA, CLASS_DISCRIMINATOR_MAPPING, CLASS_METADATA, attribute_properties,
    class_metadata_of, class_properties,
};
use crate::mapping::{
    AttributeMetadata, ClassDiscriminatorMapping, ClassDiscriminatorResolverInterface,
    ClassMetadata,
};
use crate::{ClassOrObject, Error, Result};

/// `AttributeMetadataInterface::class`.
pub const ATTRIBUTE_METADATA_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Mapping\\AttributeMetadataInterface";
/// `ClassMetadataInterface::class`.
pub const CLASS_METADATA_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Mapping\\ClassMetadataInterface";
/// `LoaderInterface::class`.
pub const LOADER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Mapping\\Loader\\LoaderInterface";
/// `ClassMetadataFactoryInterface::class`.
pub const CLASS_METADATA_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactoryInterface";
/// `ClassDiscriminatorResolverInterface::class`.
pub const CLASS_DISCRIMINATOR_RESOLVER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Mapping\\ClassDiscriminatorResolverInterface";

/// What a PHP method gives or throws.
type Outcome = std::result::Result<Value, Thrown>;

fn is_one_of(class: &str, names: &[&str]) -> bool {
    let class = class.trim_start_matches('\\');
    names.iter().any(|name| name.eq_ignore_ascii_case(class))
}

fn names(methods: &[&str]) -> Vec<String> {
    methods.iter().map(|&method| method.to_owned()).collect()
}

/// The text of the argument at `index`, `None` for `null`.
fn text(arguments: &[Value], index: usize) -> Option<String> {
    let value = arguments.get(index).filter(|value| !value.is_null())?;
    let text = value.to_php_string()?;
    Some(text.to_string_lossy().into_owned())
}

fn texts(array: &PhpArray) -> Vec<String> {
    let texts = array.values().filter_map(Value::to_php_string);
    texts
        .map(|text| text.to_string_lossy().into_owned())
        .collect()
}

/// `array $groups = []`.
fn groups(arguments: &[Value], index: usize) -> Vec<String> {
    let groups = arguments.get(index).and_then(Value::as_array);
    groups.map_or_default(texts)
}

/// `array $groups = ['*']`.
fn groups_or_every(arguments: &[Value], index: usize) -> Vec<String> {
    if arguments.len() > index {
        groups(arguments, index)
    } else {
        vec!["*".to_owned()]
    }
}

fn array(arguments: &[Value], index: usize) -> PhpArray {
    let array = arguments.get(index).and_then(Value::as_array);
    array.cloned().unwrap_or_default()
}

/// A `TypeError` for the argument at `position` (from 1).
fn wrong_type(method: &str, (position, name): (usize, &str), ty: &str, given: &Value) -> Thrown {
    let given = given
        .as_object()
        .map_or_else(|| given.debug_type(), |object| object.class().to_owned());
    let message =
        format!("{method}(): Argument #{position} (${name}) must be of type {ty}, {given} given");
    Thrown::new("TypeError", message, 0)
}

/// `AttributeMetadata` as a PHP object.
#[derive(Debug)]
pub struct AttributeMetadataObject(RwLock<AttributeMetadata>);

const ATTRIBUTE_METHODS: &[&str] = &[
    "getName",
    "addGroup",
    "getGroups",
    "setMaxDepth",
    "getMaxDepth",
    "setSerializedName",
    "getSerializedName",
    "getSerializedNames",
    "setSerializedPath",
    "getSerializedPath",
    "getSerializedPaths",
    "setIgnore",
    "isIgnored",
    "getNormalizationContexts",
    "getNormalizationContextForGroups",
    "setNormalizationContextForGroups",
    "getDenormalizationContexts",
    "getDenormalizationContextForGroups",
    "setDenormalizationContextForGroups",
    "merge",
];

impl AttributeMetadataObject {
    /// The metadata as a PHP value.
    #[must_use]
    pub fn value(metadata: AttributeMetadata) -> Value {
        Value::new_object(Self(RwLock::new(metadata)))
    }

    /// `new AttributeMetadata($name)`.
    #[must_use]
    pub fn construct(arguments: &[Value]) -> Value {
        Self::value(AttributeMetadata::new(
            &text(arguments, 0).unwrap_or_default(),
        ))
    }

    /// What the object says now.
    #[must_use]
    pub fn metadata(&self) -> AttributeMetadata {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn change(&self, change: impl FnOnce(&mut AttributeMetadata)) {
        change(&mut self.0.write().unwrap_or_else(PoisonError::into_inner));
    }

    /// The methods that change the object.
    fn set(&self, method: &str, arguments: &[Value]) -> Option<std::result::Result<(), Thrown>> {
        let first = arguments.first().unwrap_or(&Value::Null);
        match method {
            "addgroup" => {
                let group = text(arguments, 0).unwrap_or_default();
                self.change(|metadata| metadata.add_group(&group));
            }
            "setmaxdepth" => {
                let depth = (!first.is_null()).then(|| ops::to_int(first));
                self.change(|metadata| metadata.set_max_depth(depth));
            }
            "setserializedname" => {
                let (name, groups) = (text(arguments, 0), groups_or_every(arguments, 1));
                self.change(|metadata| metadata.set_serialized_name_for_groups(name, &groups));
            }
            "setserializedpath" => {
                let object = first.as_object();
                let path = object.and_then(|path| path.downcast_ref::<PropertyPath>());
                let groups = groups_or_every(arguments, 1);
                self.change(|metadata| {
                    metadata.set_serialized_path_for_groups(path.cloned(), &groups);
                });
            }
            "setignore" => {
                let ignore = first.is_truthy();
                self.change(|metadata| metadata.set_ignore(ignore));
            }
            "setnormalizationcontextforgroups" => {
                let (context, groups) = (array(arguments, 0), groups(arguments, 1));
                self.change(|metadata| {
                    metadata.set_normalization_context_for_groups(&context, &groups);
                });
            }
            "setdenormalizationcontextforgroups" => {
                let (context, groups) = (array(arguments, 0), groups(arguments, 1));
                self.change(|metadata| {
                    metadata.set_denormalization_context_for_groups(&context, &groups);
                });
            }
            "merge" => {
                let Some(other) = attribute_metadata_of(first) else {
                    return Some(Err(wrong_type(
                        &format!("{ATTRIBUTE_METADATA}::merge"),
                        (1, "attributeMetadata"),
                        ATTRIBUTE_METADATA_INTERFACE,
                        first,
                    )));
                };
                self.change(|metadata| metadata.merge(&other));
            }
            _ => return None,
        }
        Some(Ok(()))
    }
}

/// What the `AttributeMetadata` object `value` says now.
fn attribute_metadata_of(value: &Value) -> Option<AttributeMetadata> {
    let object = value.as_object()?.downcast_ref::<AttributeMetadataObject>();
    object.map(AttributeMetadataObject::metadata)
}

fn optional(text: Option<&str>) -> Value {
    text.map_or(Value::Null, Value::from)
}

fn list(texts: &[String]) -> Value {
    PhpArray::list(texts.iter().map(|text| text.as_str().into())).into()
}

impl PhpObject for AttributeMetadataObject {
    fn class(&self) -> &'static str {
        ATTRIBUTE_METADATA
    }

    /// The entries of upstream's `__serialize()`.
    fn properties(&self) -> PhpArray {
        attribute_properties(&self.metadata())
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[ATTRIBUTE_METADATA, ATTRIBUTE_METADATA_INTERFACE])
    }

    fn methods(&self) -> Vec<String> {
        names(ATTRIBUTE_METHODS)
    }

    fn deep_clone(&self, _: &mut DeepCloner) -> std::result::Result<Object, NotInstantiable> {
        Ok(Arc::new(Self(RwLock::new(self.metadata()))))
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Outcome> {
        let method = name.to_ascii_lowercase();
        if let Some(changed) = self.set(&method, arguments) {
            return Some(changed.map(|()| Value::Null));
        }
        let metadata = self.metadata();
        Some(Ok(match method.as_str() {
            "getname" => metadata.get_name().into(),
            "getgroups" => list(metadata.get_groups()),
            "getmaxdepth" => metadata.get_max_depth().map_or(Value::Null, Value::from),
            "getserializedname" => {
                let groups = groups_or_every(arguments, 0);
                optional(metadata.get_serialized_name_for_groups(&groups))
            }
            "getserializednames" => {
                let names = metadata.get_serialized_names().iter();
                PhpArray::from_iter(
                    names.map(|(group, name)| (group.as_str(), Value::from(name.as_str()))),
                )
                .into()
            }
            "getserializedpath" => {
                let groups = groups_or_every(arguments, 0);
                let path = metadata.get_serialized_path_for_groups(&groups);
                path.cloned().map_or(Value::Null, PropertyPath::object)
            }
            "getserializedpaths" => {
                let paths = metadata.get_serialized_paths().iter();
                PhpArray::from_iter(
                    paths.map(|(group, path)| (group.as_str(), path.clone().object())),
                )
                .into()
            }
            "isignored" => metadata.is_ignored().into(),
            "getnormalizationcontexts" => metadata.get_normalization_contexts().clone().into(),
            "getnormalizationcontextforgroups" => metadata
                .get_normalization_context_for_groups(&groups(arguments, 0))
                .into(),
            "getdenormalizationcontexts" => metadata.get_denormalization_contexts().clone().into(),
            "getdenormalizationcontextforgroups" => metadata
                .get_denormalization_context_for_groups(&groups(arguments, 0))
                .into(),
            _ => return None,
        }))
    }
}

/// `ClassMetadata` as a PHP object; its attributes are objects too.
#[derive(Debug)]
pub struct ClassMetadataObject {
    name: String,
    reflection_class: Option<ClassInfo>,
    /// The `AttributeMetadataObject`s in order.
    attributes: RwLock<Vec<(String, Object)>>,
    mapping: RwLock<Option<ClassDiscriminatorMapping>>,
}

const CLASS_METHODS: &[&str] = &[
    "getName",
    "addAttributeMetadata",
    "getAttributesMetadata",
    "merge",
    "getClassDiscriminatorMapping",
    "setClassDiscriminatorMapping",
];

impl ClassMetadataObject {
    /// The object of `metadata`.
    #[must_use]
    pub fn new(metadata: ClassMetadata) -> Self {
        let object = Self {
            name: metadata.name.clone(),
            reflection_class: metadata.reflection_class.clone(),
            attributes: RwLock::default(),
            mapping: RwLock::default(),
        };
        object.replace(metadata);
        object
    }

    /// The metadata as a PHP value.
    #[must_use]
    pub fn value(metadata: ClassMetadata) -> Value {
        Value::new_object(Self::new(metadata))
    }

    /// `new ClassMetadata($class, $classDiscriminatorMapping)`.
    #[must_use]
    pub fn construct(arguments: &[Value]) -> Value {
        let mapping = arguments.get(1).and_then(mapping_of);
        let class = text(arguments, 0).unwrap_or_default();
        Self::value(ClassMetadata::new(&class, mapping))
    }

    /// What the object says now.
    #[must_use]
    pub fn metadata(&self) -> ClassMetadata {
        let attributes = self
            .attributes
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        let mapping = self.mapping.read().unwrap_or_else(PoisonError::into_inner);
        ClassMetadata {
            name: self.name.clone(),
            attributes_metadata: attributes
                .iter()
                .filter_map(|(_, object)| object.downcast_ref::<AttributeMetadataObject>())
                .map(AttributeMetadataObject::metadata)
                .collect(),
            class_discriminator_mapping: mapping.clone(),
            reflection_class: self.reflection_class.clone(),
        }
    }

    /// Takes the attributes and the mapping of `metadata`; the objects of
    /// the attributes stay the same.
    fn replace(&self, metadata: ClassMetadata) {
        let mut attributes = self
            .attributes
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        for attribute in metadata.attributes_metadata {
            let known = attributes.iter().find(|(name, _)| *name == attribute.name);
            let known = known.and_then(|(_, object)| object.downcast_ref());
            if let Some(AttributeMetadataObject(known)) = known {
                *known.write().unwrap_or_else(PoisonError::into_inner) = attribute;
            } else {
                let name = attribute.name.clone();
                let object = AttributeMetadataObject(RwLock::new(attribute));
                attributes.push((name, Arc::new(object)));
            }
        }
        *self.mapping.write().unwrap_or_else(PoisonError::into_inner) =
            metadata.class_discriminator_mapping;
    }

    fn add_attribute(&self, value: &Value) -> Outcome {
        let attribute = attribute_metadata_of(value).zip(value.as_object());
        let Some((metadata, object)) = attribute else {
            return Err(wrong_type(
                &format!("{CLASS_METADATA}::addAttributeMetadata"),
                (1, "attributeMetadata"),
                ATTRIBUTE_METADATA_INTERFACE,
                value,
            ));
        };
        let mut attributes = self
            .attributes
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        match attributes
            .iter_mut()
            .find(|(name, _)| *name == metadata.name)
        {
            Some((_, known)) => *known = object.clone(),
            None => attributes.push((metadata.name, object.clone())),
        }
        Ok(Value::Null)
    }

    /// `merge()`: an attribute that is only in `value` is the same object
    /// in both.
    fn merge(&self, value: &Value) -> Outcome {
        let other = value.as_object().and_then(|other| other.downcast_ref());
        let Some(Self { attributes, .. }) = other else {
            return Err(wrong_type(
                &format!("{CLASS_METADATA}::merge"),
                (1, "classMetadata"),
                CLASS_METADATA_INTERFACE,
                value,
            ));
        };
        let others = attributes
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let mut attributes = self
            .attributes
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        for (name, object) in others {
            let Some((_, known)) = attributes.iter().find(|(known, _)| *known == name) else {
                attributes.push((name, object));
                continue;
            };
            known
                .call_method("merge", &[Value::Object(object)])
                .transpose()?;
        }
        Ok(Value::Null)
    }
}

impl PhpObject for ClassMetadataObject {
    fn class(&self) -> &'static str {
        CLASS_METADATA
    }

    /// The entries of upstream's `__serialize()`.
    fn properties(&self) -> PhpArray {
        class_properties(&self.metadata())
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[CLASS_METADATA, CLASS_METADATA_INTERFACE])
    }

    fn methods(&self) -> Vec<String> {
        names(CLASS_METHODS)
    }

    fn deep_clone(&self, _: &mut DeepCloner) -> std::result::Result<Object, NotInstantiable> {
        Ok(Arc::new(Self::new(self.metadata())))
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Outcome> {
        let first = arguments.first().unwrap_or(&Value::Null);
        Some(match name.to_ascii_lowercase().as_str() {
            "getname" => Ok(self.name.as_str().into()),
            "addattributemetadata" => self.add_attribute(first),
            "getattributesmetadata" => {
                let attributes = self
                    .attributes
                    .read()
                    .unwrap_or_else(PoisonError::into_inner);
                let attributes = attributes
                    .iter()
                    .map(|(name, object)| (name.as_str(), Value::Object(object.clone())));
                Ok(PhpArray::from_iter(attributes).into())
            }
            "merge" => self.merge(first),
            "getclassdiscriminatormapping" => {
                let mapping = self.mapping.read().unwrap_or_else(PoisonError::into_inner);
                Ok(mapping.clone().map_or(Value::Null, Value::new_object))
            }
            "setclassdiscriminatormapping" => {
                *self.mapping.write().unwrap_or_else(PoisonError::into_inner) = mapping_of(first);
                Ok(Value::Null)
            }
            _ => return None,
        })
    }
}

fn mapping_of(value: &Value) -> Option<ClassDiscriminatorMapping> {
    value
        .as_object()?
        .downcast_ref::<ClassDiscriminatorMapping>()
        .cloned()
}

fn type_key(name: &str) -> Key {
    Key::from(name)
}

impl ClassDiscriminatorMapping {
    /// `new ClassDiscriminatorMapping($typeProperty, $typesMapping,
    /// $defaultType)`.
    #[must_use]
    pub fn construct(arguments: &[Value]) -> Value {
        let types = array(arguments, 1);
        let types = types.iter().filter_map(|(ty, class)| {
            let ty = String::from_utf8_lossy(&ty.bytes()).into_owned();
            Some((ty, class.to_php_string()?.to_string_lossy().into_owned()))
        });
        Value::new_object(Self::new(
            &text(arguments, 0).unwrap_or_default(),
            types.collect(),
            text(arguments, 2),
        ))
    }
}

impl PhpObject for ClassDiscriminatorMapping {
    fn class(&self) -> &'static str {
        CLASS_DISCRIMINATOR_MAPPING
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        names(&[
            "getTypeProperty",
            "getClassForType",
            "getMappedObjectType",
            "getTypesMapping",
            "getDefaultType",
        ])
    }

    fn deep_clone(&self, _: &mut DeepCloner) -> std::result::Result<Object, NotInstantiable> {
        Ok(Arc::new(self.clone()))
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Outcome> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "gettypeproperty" => self.get_type_property().into(),
            "getclassfortype" => {
                let ty = text(arguments, 0).unwrap_or_default();
                optional(self.get_class_for_type(&ty))
            }
            "getmappedobjecttype" => with_class_or_object(arguments, |object| {
                optional(object.and_then(|object| self.get_mapped_object_type(object)))
            }),
            "gettypesmapping" => {
                let types = self.get_types_mapping().iter();
                PhpArray::from_iter(
                    types.map(|(ty, class)| (type_key(ty), Value::from(class.as_str()))),
                )
                .into()
            }
            "getdefaulttype" => optional(self.get_default_type()),
            _ => return None,
        }))
    }
}

/// Runs `run` with the first argument, a class name or an object.
fn with_class_or_object<T>(
    arguments: &[Value],
    run: impl FnOnce(Option<ClassOrObject<'_>>) -> T,
) -> T {
    match arguments.first() {
        Some(Value::Object(object)) => run(Some(ClassOrObject::Object(object))),
        Some(Value::String(class)) => run(Some(ClassOrObject::Class(&class.to_string_lossy()))),
        _ => run(None),
    }
}

/// The objects that a factory already gave, by class name: a factory gives
/// the same object again.
pub type GivenObjects = Mutex<HashMap<String, (Arc<ClassMetadata>, Value)>>;

/// A service of the component whose methods are called by name.
pub trait ObjectMethods: Send + Sync {
    /// The names of the methods.
    const METHODS: &'static [&'static str];

    /// `$this->$method(...$arguments)`, with the name in lower case.
    fn call(&self, method: &str, arguments: &[Value], given: &GivenObjects) -> Option<Outcome>;

    /// An object of an application's own class.
    fn own(object: &Object) -> Option<Arc<Self>>;
}

/// An object of an application's class.
struct Own(Object);

impl fmt::Debug for Own {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Own").field(&self.0.class()).finish()
    }
}

impl Own {
    fn call(&self, method: &str, arguments: &[Value]) -> Result<Value> {
        let object = &self.0;
        let result = object.call_method(method, arguments).unwrap_or_else(|| {
            let message = format!("Call to undefined method {}::{method}()", object.class());
            Err(Thrown::new("Error", message, 0))
        });
        result.map_err(Error::php)
    }
}

fn class_or_object(value: ClassOrObject<'_>) -> Value {
    match value {
        ClassOrObject::Class(class) => class.into(),
        ClassOrObject::Object(object) => Value::Object(object.clone()),
    }
}

impl LoaderInterface for Own {
    fn load_class_metadata(&self, class_metadata: &mut ClassMetadata) -> Result<bool> {
        let object: Object = Arc::new(ClassMetadataObject::new(class_metadata.clone()));
        let found = self.call("loadClassMetadata", &[Value::Object(object.clone())])?;
        if let Some(object) = object.downcast_ref::<ClassMetadataObject>() {
            *class_metadata = object.metadata();
        }
        Ok(found.is_truthy())
    }

    fn mapped_classes(&self) -> Option<Result<Vec<String>>> {
        let classes = self.0.call_method("getMappedClasses", &[])?;
        Some(
            classes
                .map(|classes| classes.as_array().map_or_default(texts))
                .map_err(Error::php),
        )
    }
}

impl ObjectMethods for dyn LoaderInterface {
    const METHODS: &'static [&'static str] = &["loadClassMetadata", "getMappedClasses"];

    fn call(&self, method: &str, arguments: &[Value], _: &GivenObjects) -> Option<Outcome> {
        if method == "getmappedclasses" {
            let classes = self.mapped_classes()?;
            return Some(
                classes
                    .map(|classes| list(&classes))
                    .map_err(|error| error.to_thrown()),
            );
        }
        if method != "loadclassmetadata" {
            return None;
        }
        let given = arguments.first().unwrap_or(&Value::Null);
        let object = given.as_object().and_then(|object| object.downcast_ref());
        let Some(object) = object else {
            return Some(Err(wrong_type(
                "loadClassMetadata",
                (1, "classMetadata"),
                CLASS_METADATA_INTERFACE,
                given,
            )));
        };
        let mut metadata = ClassMetadataObject::metadata(object);
        let found = self.load_class_metadata(&mut metadata);
        object.replace(metadata);
        Some(found.map(Value::from).map_err(|error| error.to_thrown()))
    }

    fn own(object: &Object) -> Option<Arc<Self>> {
        object
            .instance_of(LOADER_INTERFACE)
            .then(|| Arc::new(Own(object.clone())) as Arc<_>)
    }
}

/// A metadata factory of an application's class, with the metadata of the
/// objects that it gave.
struct OwnFactory {
    own: Own,
    given: Mutex<HashMap<String, (Object, Arc<ClassMetadata>)>>,
}

impl ClassMetadataFactoryInterface for OwnFactory {
    fn get_metadata_for(&self, value: ClassOrObject<'_>) -> Result<Arc<ClassMetadata>> {
        let metadata = self.own.call("getMetadataFor", &[class_or_object(value)])?;
        let Some(object) = metadata.as_object() else {
            return Ok(Arc::new(class_metadata_of(&metadata)?));
        };
        let mut given = self.given.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((known, metadata)) = given.get(value.class())
            && Arc::ptr_eq(known, object)
        {
            return Ok(Arc::clone(metadata));
        }
        let class_metadata = Arc::new(class_metadata_of(&metadata)?);
        given.insert(
            value.class().to_owned(),
            (object.clone(), Arc::clone(&class_metadata)),
        );
        Ok(class_metadata)
    }

    fn has_metadata_for(&self, value: ClassOrObject<'_>) -> bool {
        self.own
            .call("hasMetadataFor", &[class_or_object(value)])
            .is_ok_and(|has| has.is_truthy())
    }
}

impl ObjectMethods for dyn ClassMetadataFactoryInterface {
    const METHODS: &'static [&'static str] = &["getMetadataFor", "hasMetadataFor"];

    fn call(&self, method: &str, arguments: &[Value], given: &GivenObjects) -> Option<Outcome> {
        match method {
            "hasmetadatafor" => Some(Ok(with_class_or_object(arguments, |value| {
                value.is_some_and(|value| self.has_metadata_for(value))
            })
            .into())),
            "getmetadatafor" => {
                let metadata = with_class_or_object(arguments, |value| {
                    self.get_metadata_for(value.unwrap_or(ClassOrObject::Class("")))
                });
                let metadata = match metadata {
                    Ok(metadata) => metadata,
                    Err(error) => return Some(Err(error.to_thrown())),
                };
                let mut given = given.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some((known, object)) = given.get(metadata.get_name())
                    && Arc::ptr_eq(known, &metadata)
                {
                    return Some(Ok(object.clone()));
                }
                let object = ClassMetadataObject::value((*metadata).clone());
                let name = metadata.get_name().to_owned();
                given.insert(name, (metadata, object.clone()));
                Some(Ok(object))
            }
            _ => None,
        }
    }

    fn own(object: &Object) -> Option<Arc<Self>> {
        object
            .instance_of(CLASS_METADATA_FACTORY_INTERFACE)
            .then(|| {
                let own = Own(object.clone());
                let given = Mutex::default();
                Arc::new(OwnFactory { own, given }) as Arc<_>
            })
    }
}

impl ClassDiscriminatorResolverInterface for Own {
    fn get_mapping_for_class(&self, class: &str) -> Result<Option<ClassDiscriminatorMapping>> {
        let mapping = self.call("getMappingForClass", &[class.into()])?;
        Ok(mapping_of(&mapping))
    }

    fn get_mapping_for_mapped_object(
        &self,
        object: ClassOrObject<'_>,
    ) -> Result<Option<ClassDiscriminatorMapping>> {
        let mapping = self.call("getMappingForMappedObject", &[class_or_object(object)])?;
        Ok(mapping_of(&mapping))
    }

    fn get_type_for_mapped_object(&self, object: ClassOrObject<'_>) -> Result<Option<String>> {
        let ty = self.call("getTypeForMappedObject", &[class_or_object(object)])?;
        Ok(text(&[ty], 0))
    }
}

impl ObjectMethods for dyn ClassDiscriminatorResolverInterface {
    const METHODS: &'static [&'static str] = &[
        "getMappingForClass",
        "getMappingForMappedObject",
        "getTypeForMappedObject",
    ];

    fn call(&self, method: &str, arguments: &[Value], _: &GivenObjects) -> Option<Outcome> {
        let object = |mapping: Option<_>| mapping.map_or(Value::Null, Value::new_object);
        let found = with_class_or_object(arguments, |value| {
            let value = value.unwrap_or(ClassOrObject::Class(""));
            Some(match method {
                "getmappingforclass" => self.get_mapping_for_class(value.class()).map(object),
                "getmappingformappedobject" => {
                    self.get_mapping_for_mapped_object(value).map(object)
                }
                "gettypeformappedobject" => self
                    .get_type_for_mapped_object(value)
                    .map(|ty| optional(ty.as_deref())),
                _ => return None,
            })
        });
        Some(found?.map_err(|error| error.to_thrown()))
    }

    fn own(object: &Object) -> Option<Arc<Self>> {
        object
            .instance_of(CLASS_DISCRIMINATOR_RESOLVER_INTERFACE)
            .then(|| Arc::new(Own(object.clone())) as Arc<_>)
    }
}
