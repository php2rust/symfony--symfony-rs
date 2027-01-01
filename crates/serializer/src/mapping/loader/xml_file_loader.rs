//! Port of Symfony\Component\Serializer\Mapping\Loader\XmlFileLoader.php:
//! the mapping of classes in an XML file, validated against
//! `serializer-mapping-1.0.xsd` (kept in this crate's `resources/`).
//!
//! The file is read with symfony/config's `XmlUtils::loadFile()`. Upstream
//! keeps `SimpleXMLElement`s; here the `<class>` elements are copied into
//! an [`Element`] tree that reads as `SimpleXML` does: `$node->child` is the
//! child elements of that name in the node's namespace, `count($node)`
//! their number, `(string) $node` the node's own text.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Mapping/Loader/XmlFileLoader.php

use std::path::Path;
use std::sync::{LazyLock, Mutex, PoisonError};

use php2rs_compatibility_tools::dom::{Document, NodeId, NodeType};
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_config::util::xml_utils::{Validation, XmlUtils};
use symfony_finder::embedded::embed;
use symfony_property_access::PropertyPath;

use crate::Result;
use crate::exception::Error;
use crate::mapping::loader::LoaderInterface;
use crate::mapping::loader::file_loader::check_file;
use crate::mapping::{AttributeMetadata, ClassDiscriminatorMapping, ClassMetadata};

/// `__DIR__.'/schema/dic/serializer-mapping/serializer-mapping-1.0.xsd'`.
///
/// It is compiled into the program, so that a program without the source
/// files of this crate still finds it.
static SCHEMA: LazyLock<String> = LazyLock::new(|| {
    embed(
        "symfony/serializer/Mapping/Loader/schema/dic/serializer-mapping/serializer-mapping-1.0.xsd",
        include_bytes!(
            "../../../resources/schema/dic/serializer-mapping/serializer-mapping-1.0.xsd"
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

    /// `$node['name']`, `None` when not set.
    fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

/// `(array) $node->group`: the text of each `<group>`.
fn groups(node: &Element) -> Vec<String> {
    node.get("group").iter().map(|g| g.text.clone()).collect()
}

/// `parseContext($nodes)`.
fn parse_context(nodes: &[&Element]) -> PhpArray {
    let mut context = PhpArray::new();
    for node in nodes {
        let value = if node.count() > 0 {
            let entries = node.get("entry");
            if entries.is_empty() {
                Value::Array(PhpArray::new())
            } else {
                Value::Array(parse_context(&entries))
            }
        } else {
            XmlUtils::phpize(node.text.as_bytes())
        };
        match node.attribute("name") {
            Some(name) => context.insert(Key::from(name), value),
            None => {
                let _ = context.push(value);
            }
        }
    }
    context
}

/// `XmlFileLoader`.
#[derive(Debug)]
pub struct XmlFileLoader {
    file: String,
    /// `$classes`: class name => `<class>`, once read.
    classes: Mutex<Option<Vec<(String, Element)>>>,
}

impl XmlFileLoader {
    /// `new XmlFileLoader($file)`.
    ///
    /// # Errors
    ///
    /// `MappingException` when the file does not exist or is not readable.
    pub fn new(file: impl Into<String>) -> Result<Self> {
        let file = file.into();
        check_file(&file)?;
        Ok(Self {
            file,
            classes: Mutex::new(None),
        })
    }

    /// `$this->classes ??= $this->getClassesFromXml()`.
    fn classes(&self) -> Result<Vec<(String, Element)>> {
        let mut classes = self.classes.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(classes) = &*classes {
            return Ok(classes.clone());
        }
        let read = self.get_classes_from_xml()?;
        *classes = Some(read.clone());
        Ok(read)
    }

    /// `getMappedClasses()`: the names of the classes mapped in the file.
    ///
    /// # Errors
    ///
    /// What reading the file throws.
    pub fn get_mapped_classes(&self) -> Result<Vec<String>> {
        Ok(self.classes()?.into_iter().map(|(name, _)| name).collect())
    }

    /// `parseFile($file)`.
    fn parse_file(file: &str) -> Result<Element> {
        let dom = XmlUtils::load_file(
            Path::new(file),
            Some(Validation::Schema(Path::new(&*SCHEMA))),
        )
        .map_err(|e| {
            let message = String::from_utf8_lossy(e.get_message()).into_owned();
            Error::mapping(message.clone())
                .with_code(e.get_code())
                .with_previous(Error::php(Thrown::new(
                    e.class().name(),
                    message,
                    e.get_code(),
                )))
        })?;
        let Some(root) = dom.document_element() else {
            unreachable!("a loaded document has a root element");
        };
        Ok(Element::from_dom(&dom, root))
    }

    /// `getClassesFromXml()`.
    fn get_classes_from_xml(&self) -> Result<Vec<(String, Element)>> {
        let xml = Self::parse_file(&self.file)?;
        let mut classes: Vec<(String, Element)> = Vec::new();
        for class in xml.get("class") {
            let name = class.attribute("name").unwrap_or("").to_owned();
            match classes.iter_mut().find(|(c, _)| *c == name) {
                Some((_, existing)) => *existing = class.clone(),
                None => classes.push((name, class.clone())),
            }
        }
        Ok(classes)
    }

    /// The mapping of one `<attribute>`.
    fn load_attribute(
        class: &str,
        attribute: &Element,
        metadata: &mut AttributeMetadata,
    ) -> Result<()> {
        for group in attribute.get("group") {
            metadata.add_group(&group.text);
        }

        if let Some(max_depth) = attribute.attribute("max-depth") {
            metadata.set_max_depth(Some(php2rs_compatibility_tools::value::ops::to_int(
                &Value::from(max_depth),
            )));
        }

        if let Some(serialized_name) = attribute.attribute("serialized-name") {
            metadata.set_serialized_name(Some(serialized_name.to_owned()));
        }

        if let Some(serialized_path) = attribute.attribute("serialized-path") {
            let path = PropertyPath::new(serialized_path).map_err(|_| {
                Error::mapping(format!(
                    "The \"serialized-path\" value must be a valid property path for the attribute \"{}\" of the class \"{class}\".",
                    metadata.get_name()
                ))
            })?;
            metadata.set_serialized_path(Some(path));
        }

        if let Some(ignore) = attribute.attribute("ignore") {
            metadata.set_ignore(XmlUtils::phpize(ignore.as_bytes()).is_truthy());
        }

        for mapping in attribute.get("serialized") {
            let mut groups = groups(mapping);
            if groups.is_empty() {
                groups.push("*".to_owned());
            }

            if let Some(name) = mapping.attribute("name") {
                metadata.set_serialized_name_for_groups(Some(name.to_owned()), &groups);
            }

            if let Some(path) = mapping.attribute("path") {
                let path = PropertyPath::new(path).map_err(|_| {
                    Error::mapping(format!(
                        "The \"path\" value must be a valid property path for the attribute \"{}\" of the class \"{class}\".",
                        metadata.get_name()
                    ))
                })?;
                metadata.set_serialized_path_for_groups(Some(path), &groups);
            }
        }

        for node in attribute.get("context") {
            let groups = groups(node);
            let context = parse_context(&node.get("entry"));
            metadata.set_normalization_context_for_groups(&context, &groups);
            metadata.set_denormalization_context_for_groups(&context, &groups);
        }

        for node in attribute.get("normalization_context") {
            let groups = groups(node);
            let context = parse_context(&node.get("entry"));
            metadata.set_normalization_context_for_groups(&context, &groups);
        }

        for node in attribute.get("denormalization_context") {
            let groups = groups(node);
            let context = parse_context(&node.get("entry"));
            metadata.set_denormalization_context_for_groups(&context, &groups);
        }
        Ok(())
    }
}

impl LoaderInterface for XmlFileLoader {
    fn mapped_classes(&self) -> Option<Result<Vec<String>>> {
        Some(self.get_mapped_classes())
    }

    fn load_class_metadata(&self, class_metadata: &mut ClassMetadata) -> Result<bool> {
        let classes = self.classes()?;
        if classes.is_empty() {
            return Ok(false);
        }
        let class = class_metadata.get_name().to_owned();
        let Some((_, xml)) = classes.iter().find(|(name, _)| *name == class) else {
            return Ok(false);
        };

        for attribute in xml.get("attribute") {
            let name = attribute.attribute("name").unwrap_or("").to_owned();
            if class_metadata.attribute(&name).is_none() {
                class_metadata.add_attribute_metadata(AttributeMetadata::new(&name));
            }
            if let Some(metadata) = class_metadata.attribute_mut(&name) {
                Self::load_attribute(&class, attribute, metadata)?;
            }
        }

        if let Some(map) = xml.get("discriminator-map").first() {
            let mapping = map
                .get("mapping")
                .iter()
                .map(|element| {
                    (
                        element.attribute("type").unwrap_or("").to_owned(),
                        element.attribute("class").unwrap_or("").to_owned(),
                    )
                })
                .collect();
            class_metadata.set_class_discriminator_mapping(Some(ClassDiscriminatorMapping::new(
                map.attribute("type-property").unwrap_or(""),
                mapping,
                map.attribute("default-type").map(str::to_owned),
            )));
        }

        Ok(true)
    }
}
