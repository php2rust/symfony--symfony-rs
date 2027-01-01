//! Port of Symfony\Component\Validator\Mapping\Loader\XmlFileLoader.php:
//! loads the metadata of classes from an XML mapping file, validated
//! against `constraint-mapping-1.0.xsd` (kept in this crate's
//! `resources/`).
//!
//! The file is read with symfony/config's `XmlUtils::loadFile()`. Upstream
//! keeps `SimpleXMLElement`s; here the `<class>` elements are copied into
//! an [`Element`] tree that reads as `SimpleXML` does: `$node->child` is the
//! child elements of that name in the node's namespace, `count($node)`
//! their number, `(string) $node` the node's own text.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/Loader/XmlFileLoader.php

use std::path::Path;
use std::sync::{LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::dom::{Document, NodeId, NodeType};
use php2rs_compatibility_tools::value::string::trim;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_config::util::xml_utils::{Validation, XmlUtils};
use symfony_finder::embedded::embed;

use crate::constraints::group_sequence::GroupSequence;
use crate::exception::{Class, Error};
use crate::mapping::class_metadata::ClassMetadata;
use crate::mapping::loader::LoaderInterface;
use crate::mapping::loader::abstract_loader::{AbstractLoader, constraint_argument};
use crate::mapping::loader::file_loader::check_file;
use crate::validator::ConstraintObject;

/// `__DIR__.'/schema/dic/constraint-mapping/constraint-mapping-1.0.xsd'`.
///
/// It is compiled into the program, so that a program without the source
/// files of this crate still finds it.
static SCHEMA: LazyLock<String> = LazyLock::new(|| {
    embed(
        "symfony/validator/Mapping/Loader/schema/dic/constraint-mapping/constraint-mapping-1.0.xsd",
        include_bytes!(
            "../../../resources/schema/dic/constraint-mapping/constraint-mapping-1.0.xsd"
        ),
    )
});

/// An element of the mapping file, as `SimpleXML` shows it.
#[derive(Debug, Clone)]
struct Element {
    local_name: String,
    namespace: Option<String>,
    attributes: Vec<(String, String)>,
    /// The element's own text nodes (and CDATA sections), joined.
    text: String,
    children: Vec<Self>,
}

impl Element {
    fn from_dom(dom: &Document, id: NodeId) -> Self {
        let mut text = String::new();
        let mut children = Vec::new();
        for &child in dom.children(id) {
            match dom.node_type(child) {
                NodeType::Text | NodeType::CData => {
                    text.push_str(dom.node_value(child).unwrap_or(""));
                }
                NodeType::Element => children.push(Self::from_dom(dom, child)),
                _ => {}
            }
        }
        Self {
            local_name: dom.local_name(id).unwrap_or("").to_owned(),
            namespace: dom.namespace_uri(id).map(str::to_owned),
            attributes: dom
                .attributes(id)
                .iter()
                .filter(|a| a.namespace_uri.is_none())
                .map(|a| (a.local_name.clone(), a.value.clone()))
                .collect(),
            text,
            children,
        }
    }

    /// `$node->name`: the child elements `name`.
    fn get(&self, name: &str) -> Vec<&Self> {
        self.children
            .iter()
            .filter(|c| c.local_name == name && c.namespace == self.namespace)
            .collect()
    }

    /// `count($node)`: the child elements.
    fn count(&self) -> usize {
        self.children
            .iter()
            .filter(|c| c.namespace == self.namespace)
            .count()
    }

    /// `(string) $node['name']`.
    fn attribute(&self, name: &str) -> &str {
        self.attributes
            .iter()
            .find(|(n, _)| n == name)
            .map_or("", |(_, v)| v.as_str())
    }

    /// `trim((string) $node)`.
    fn trimmed(&self) -> &[u8] {
        trim(self.text.as_bytes())
    }
}

/// What the loader keeps once it has read the file.
#[derive(Debug)]
struct Loaded {
    loader: AbstractLoader,
    classes: Vec<(String, Element)>,
}

/// `XmlFileLoader`.
#[derive(Debug)]
pub struct XmlFileLoader {
    file: String,
    /// `$classes` and the namespace aliases, once read.
    loaded: RwLock<Option<Loaded>>,
}

impl XmlFileLoader {
    /// `new XmlFileLoader($file)`.
    pub fn new(file: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            loaded: RwLock::new(None),
        }
    }

    /// `getMappedClasses()`.
    ///
    /// # Errors
    ///
    /// What reading the file throws.
    pub fn get_mapped_classes(&self) -> Result<Vec<String>, Error> {
        self.with_loaded(|loaded| Ok(loaded.classes.iter().map(|(c, _)| c.clone()).collect()))
    }

    /// Reads the file if needed (`loadClassesFromXml()`), then runs `f`.
    fn with_loaded<T>(&self, f: impl FnOnce(&Loaded) -> Result<T, Error>) -> Result<T, Error> {
        {
            let loaded = self.loaded.read().unwrap_or_else(PoisonError::into_inner);
            if let Some(loaded) = loaded.as_ref() {
                return f(loaded);
            }
        }
        let mut slot = self.loaded.write().unwrap_or_else(PoisonError::into_inner);
        if slot.is_none() {
            *slot = Some(self.load_classes_from_xml()?);
        }
        match slot.as_ref() {
            Some(loaded) => f(loaded),
            None => unreachable!("the classes were stored above"),
        }
    }

    /// `parseFile($path)`.
    fn parse_file(path: &str) -> Result<Element, Error> {
        let dom = XmlUtils::load_file(
            Path::new(path),
            Some(Validation::Schema(Path::new(&*SCHEMA))),
        )
        .map_err(|e| {
            let message = String::from_utf8_lossy(e.get_message()).into_owned();
            let mut error = Error::new(Class::Mapping, message.clone());
            error.previous = Some(Box::new(Error::php(Thrown::new(
                e.class().name(),
                message,
                e.get_code(),
            ))));
            error
        })?;
        let Some(root) = dom.document_element() else {
            unreachable!("a loaded document has a root element");
        };
        Ok(Element::from_dom(&dom, root))
    }

    /// `loadClassesFromXml()`.
    fn load_classes_from_xml(&self) -> Result<Loaded, Error> {
        check_file(&self.file)?;

        // This method may throw an exception. Do not modify the class'
        // state before it completes
        let xml = Self::parse_file(&self.file)?;

        let mut loader = AbstractLoader::default();
        for namespace in xml.get("namespace") {
            loader.add_namespace_alias(
                namespace.attribute("prefix"),
                &String::from_utf8_lossy(namespace.trimmed()),
            );
        }

        let mut classes: Vec<(String, Element)> = Vec::new();
        for class in xml.get("class") {
            let name = class.attribute("name").to_owned();
            match classes.iter_mut().find(|(c, _)| *c == name) {
                Some((_, existing)) => *existing = class.clone(),
                None => classes.push((name, class.clone())),
            }
        }

        Ok(Loaded { loader, classes })
    }
}

/// `XmlUtils::phpize($value)`.
fn phpize(value: &[u8]) -> Value {
    XmlUtils::phpize(value)
}

/// `$values[$key] = $value` or `$values[] = $value`.
fn insert(values: &mut PhpArray, key: Option<&str>, value: Value) -> Result<(), Error> {
    match key {
        Some(key) => {
            values.insert(Key::from_bytes(key.as_bytes()), value);
            Ok(())
        }
        None => values.push(value).map(|_| ()).map_err(|_| {
            Error::php(Thrown::new(
                "Error",
                "Cannot add element to the array as the next element is already occupied",
                0,
            ))
        }),
    }
}

/// `parseConstraints($nodes)`.
fn parse_constraints(loader: &AbstractLoader, nodes: &[&Element]) -> Result<PhpArray, Error> {
    let mut constraints = PhpArray::new();

    for node in nodes {
        let mut options = if node.count() > 0 {
            let constraint = node.get("constraint");
            let option = node.get("option");
            if !constraint.is_empty() {
                Value::Array(parse_constraints(loader, &constraint)?)
            } else if !option.is_empty() {
                Value::Array(parse_options(loader, &option)?)
            } else {
                Value::Array(PhpArray::new())
            }
        } else if !node.text.is_empty() {
            phpize(node.trimmed())
        } else {
            Value::Null
        };

        if let Value::Array(options) = &mut options
            && let Some(groups) = options.get(&Key::from("groups"))
            && !matches!(groups, Value::Null | Value::Array(_))
        {
            let groups = Value::Array(PhpArray::list([groups.clone()]));
            options.insert(Key::from("groups"), groups);
        }

        let constraint = loader.new_constraint(node.attribute("name"), options)?;
        insert(&mut constraints, None, ConstraintObject::value(constraint))?;
    }

    Ok(constraints)
}

/// The value of a `<value>` or `<option>` node with child nodes.
fn parse_children(loader: &AbstractLoader, node: &Element) -> Result<Value, Error> {
    let value = node.get("value");
    let constraint = node.get("constraint");
    Ok(Value::Array(if !value.is_empty() {
        parse_values(loader, &value)?
    } else if !constraint.is_empty() {
        parse_constraints(loader, &constraint)?
    } else {
        PhpArray::new()
    }))
}

/// `parseValues($nodes)`.
fn parse_values(loader: &AbstractLoader, nodes: &[&Element]) -> Result<PhpArray, Error> {
    let mut values = PhpArray::new();

    for node in nodes {
        let value = if node.count() > 0 {
            parse_children(loader, node)?
        } else {
            Value::String(PhpString::from(node.trimmed()))
        };

        let key = node
            .attributes
            .iter()
            .find(|(n, _)| n == "key")
            .map(|(_, v)| v.as_str());
        insert(&mut values, key, value)?;
    }

    Ok(values)
}

/// `parseOptions($nodes)`.
fn parse_options(loader: &AbstractLoader, nodes: &[&Element]) -> Result<PhpArray, Error> {
    let mut options = PhpArray::new();

    for node in nodes {
        let value = if node.count() > 0 {
            parse_children(loader, node)?
        } else {
            match phpize(node.text.as_bytes()) {
                Value::String(value) => Value::String(PhpString::from(trim(value.as_bytes()))),
                value => value,
            }
        };

        insert(&mut options, Some(node.attribute("name")), value)?;
    }

    Ok(options)
}

/// `loadClassMetadataFromXml($metadata, $classDescription)`.
fn load_class_metadata_from_xml(
    loader: &AbstractLoader,
    metadata: &mut ClassMetadata,
    class_description: &Element,
) -> Result<(), Error> {
    if let Some(provider) = class_description.get("group-sequence-provider").first() {
        // `$provider->value ?: null`: the first `<value>`'s text, as the
        // `?string` parameter coerces the element.
        let value = provider
            .get("value")
            .first()
            .map(|value| value.text.clone())
            .filter(|value| !value.is_empty());
        metadata.set_group_provider(value);
        metadata.set_group_sequence_provider(true)?;
    }

    for group_sequence in class_description.get("group-sequence") {
        let value = group_sequence.get("value");
        if !value.is_empty() {
            let groups = Value::Array(parse_values(loader, &value)?);
            let Some(sequence) = GroupSequence::from_value(&groups) else {
                unreachable!("parseValues() gives strings and arrays");
            };
            // `XmlUtils::phpize($groupSequence['cascade-current-group'] ?? 'false')`
            let cascade_current_group = group_sequence.attributes.iter().any(|(name, value)| {
                name == "cascade-current-group" && XmlUtils::phpize(value.as_bytes()).is_truthy()
            });
            metadata
                .set_group_sequence(sequence.with_cascade_current_group(cascade_current_group))?;
        }
    }

    for (_, constraint) in parse_constraints(loader, &class_description.get("constraint"))?.iter() {
        metadata.add_constraint(constraint_argument(constraint, "addConstraint")?)?;
    }

    for property in class_description.get("property") {
        for (_, constraint) in parse_constraints(loader, &property.get("constraint"))?.iter() {
            metadata.add_property_constraint(
                property.attribute("name"),
                constraint_argument(constraint, "addPropertyConstraint")?,
            )?;
        }
    }

    for getter in class_description.get("getter") {
        for (_, constraint) in parse_constraints(loader, &getter.get("constraint"))?.iter() {
            metadata.add_getter_constraint(
                getter.attribute("property"),
                constraint_argument(constraint, "addGetterConstraint")?,
            )?;
        }
    }

    Ok(())
}

impl LoaderInterface for XmlFileLoader {
    fn mapped_classes(&self) -> Option<Result<Vec<String>, Error>> {
        Some(self.get_mapped_classes())
    }

    fn load_class_metadata(&self, metadata: &mut ClassMetadata) -> Result<bool, Error> {
        self.with_loaded(|loaded| {
            let class_name = metadata.get_class_name().to_owned();
            match loaded.classes.iter().find(|(c, _)| *c == class_name) {
                Some((_, class_description)) => {
                    load_class_metadata_from_xml(&loaded.loader, metadata, class_description)?;
                    Ok(true)
                }
                None => Ok(false),
            }
        })
    }
}
