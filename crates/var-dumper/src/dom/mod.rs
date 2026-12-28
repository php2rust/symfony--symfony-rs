//! PHP's DOM extension objects, legacy (`DOMNode`, `DOMDocument`, ...) and
//! PHP 8.4's `Dom\` classes, as PHP objects for `DOMCaster`: what a dump
//! of them reads (their declared properties and values, `saveXML()`,
//! `saveHTML()`), recorded from PHP 8.4.27. XML is parsed by php-dom
//! (`loadXML()`, `Dom\XMLDocument::createFromString()`), HTML5 by
//! html5ever. Changing a tree after it is made is not supported.
//!
//! Upstream: none

mod classes;
mod html5;
mod objects;
mod serialize;
mod tree;

use std::sync::{Arc, Mutex};

pub use objects::{DomImplementation, DomList, DomNode, DomXPath, read_property};
use objects::{lock, node_value, xpath};
use php2rs_compatibility_tools::value::Value;
pub use tree::Flavor;
use tree::{Kind, NodeData, Tree};

/// The working directory as libxml makes a document URI of it for a
/// string load: the path with a trailing `/`.
fn string_load_uri() -> String {
    let cwd = std::env::current_dir().map_or_else(
        |_| String::new(),
        |d| {
            String::from_utf8_lossy(&php2rs_compatibility_tools::value::path::from_path(&d))
                .into_owned()
        },
    );
    if cwd.ends_with('/') {
        cwd
    } else {
        format!("{cwd}/")
    }
}

/// The object of the node `id` of a new tree.
#[expect(
    clippy::let_and_return,
    reason = "the lock guard, a temporary, must be dropped before `shared`"
)]
fn object(tree: Tree, id: Option<usize>) -> Value {
    let shared = Arc::new(Mutex::new(tree));
    let value = node_value(&shared, &mut lock(&shared), id);
    value
}

/// The document object of a new tree.
fn document(tree: Tree) -> Value {
    let id = tree.document;
    object(tree, id)
}

fn argument(arguments: &[Value], at: usize) -> Option<String> {
    arguments
        .get(at)
        .filter(|v| !matches!(v, Value::Null))
        .map(|v| String::from_utf8_lossy(&crate::string(v)).into_owned())
}

/// A node made by `new`, without a document.
fn standalone(node: NodeData) -> Value {
    let mut tree = Tree::new(Flavor::Legacy);
    let id = tree.push(node);
    object(tree, Some(id))
}

/// `new $class(...$arguments)` for the DOM classes that can be made
/// directly; `None` for another class.
pub fn new_object(class: &str, arguments: &[Value]) -> Option<Value> {
    let text = |at| argument(arguments, at).unwrap_or_default();
    let value = match class {
        "DOMImplementation" => DomImplementation::value(Flavor::Legacy),
        "Dom\\Implementation" => DomImplementation::value(Flavor::Modern),
        "DOMDocument" => {
            let mut tree = Tree::with_document(Flavor::Legacy);
            if let Some(version) = argument(arguments, 0) {
                tree.xml_version = version;
            }
            tree.encoding = argument(arguments, 1).filter(|e| !e.is_empty());
            document(tree)
        }
        "DOMText" => standalone(NodeData::new(Kind::Text, "#text").with_data(&text(0))),
        "DOMComment" => standalone(NodeData::new(Kind::Comment, "#comment").with_data(&text(0))),
        "DOMCdataSection" => {
            standalone(NodeData::new(Kind::CData, "#cdata-section").with_data(&text(0)))
        }
        "DOMProcessingInstruction" => {
            standalone(NodeData::new(Kind::ProcessingInstruction, &text(0)).with_data(&text(1)))
        }
        "DOMElement" | "DOMAttr" => {
            let mut tree = Tree::new(Flavor::Legacy);
            let kind = if class == "DOMAttr" {
                Kind::Attr
            } else {
                Kind::Element {
                    attributes: Vec::new(),
                }
            };
            let id = tree.push(NodeData::new(kind, &text(0)));
            if let Some(value) = argument(arguments, 1).filter(|v| !v.is_empty()) {
                let child = tree.push(NodeData::new(Kind::Text, "#text").with_data(&value));
                tree.append(id, child);
            }
            object(tree, Some(id))
        }
        "DOMXPath" => xpath(Flavor::Legacy, arguments.first()?.clone()),
        "Dom\\XPath" => xpath(Flavor::Modern, arguments.first()?.clone()),
        _ => return None,
    };
    Some(value)
}

/// `$doc = new DOMDocument(); $doc->loadXML($source)`.
///
/// # Errors
///
/// What `loadXML()` refuses.
pub fn load_xml(source: &[u8]) -> Result<Value, php2rs_compatibility_tools::dom::LoadError> {
    let loaded = php2rs_compatibility_tools::dom::load_xml(
        source,
        php2rs_compatibility_tools::dom::LoadOptions::default(),
    )?;
    let mut tree = Tree::with_document(Flavor::Legacy);
    tree.uri = Some(string_load_uri());
    if let Some(parsed) = &loaded.document {
        tree.encoding = parsed.encoding().map(str::to_owned);
        parsed.xml_version().clone_into(&mut tree.xml_version);
        copy_legacy(parsed, &mut tree);
    }
    Ok(document(tree))
}

/// Copies the nodes of a `loadXML()` parse below the tree's document.
fn copy_legacy(parsed: &php2rs_compatibility_tools::dom::Document, tree: &mut Tree) {
    use php2rs_compatibility_tools::dom::NodeType;
    let (Some(root), Some(document)) = (
        parsed.document_element().and_then(|e| parsed.parent(e)),
        tree.document,
    ) else {
        return;
    };
    let prefixes = used_prefixes(parsed, root);
    let mut stack: Vec<_> = parsed
        .children(root)
        .iter()
        .rev()
        .map(|c| (*c, document))
        .collect();
    while let Some((source, parent)) = stack.pop() {
        let node = match parsed.node_type(source) {
            NodeType::Element => {
                let mut node = NodeData::new(
                    Kind::Element {
                        attributes: Vec::new(),
                    },
                    parsed.node_name(source),
                );
                if let Some(local) = parsed.local_name(source) {
                    local.clone_into(&mut node.local_name);
                }
                node.prefix = parsed.prefix(source).map(str::to_owned);
                node.namespace = parsed.namespace_uri(source).map(str::to_owned);
                node.namespaces = declarations(parsed, source, &prefixes);
                node
            }
            NodeType::Text | NodeType::EntityReference => NodeData::new(Kind::Text, "#text")
                .with_data(parsed.node_value(source).unwrap_or_default()),
            NodeType::CData => NodeData::new(Kind::CData, "#cdata-section")
                .with_data(parsed.node_value(source).unwrap_or_default()),
            NodeType::Comment => NodeData::new(Kind::Comment, "#comment")
                .with_data(parsed.node_value(source).unwrap_or_default()),
            NodeType::ProcessingInstruction => {
                let (target, data) = parsed.processing_instruction(source).unwrap_or_default();
                NodeData::new(Kind::ProcessingInstruction, target).with_data(data)
            }
            NodeType::DocumentType => {
                let (name, public_id, system_id) = parsed.document_type(source).unwrap_or_default();
                NodeData::new(
                    Kind::DocumentType {
                        public_id: public_id.to_owned(),
                        system_id: system_id.to_owned(),
                    },
                    name,
                )
            }
            NodeType::Document => continue,
        };
        let id = tree.push(node);
        tree.append(parent, id);
        if parsed.node_type(source) == NodeType::Element {
            for a in parsed.attributes(source) {
                let attr = tree.push(attribute_node(a));
                let text = tree.push(NodeData::new(Kind::Text, "#text").with_data(&a.value));
                tree.append(attr, text);
                tree.add_attribute(id, attr);
            }
            stack.extend(parsed.children(source).iter().rev().map(|c| (*c, id)));
        }
    }
}

/// The prefixes (`None` for the default namespace) the elements and
/// attributes below `root` use, in document order.
fn used_prefixes(
    parsed: &php2rs_compatibility_tools::dom::Document,
    root: php2rs_compatibility_tools::dom::NodeId,
) -> Vec<Option<String>> {
    let mut prefixes: Vec<Option<String>> = Vec::new();
    let mut add = |p: Option<&str>| {
        let p = p.map(str::to_owned);
        if p.as_deref() != Some("xml") && !prefixes.contains(&p) {
            prefixes.push(p);
        }
    };
    let mut stack = vec![root];
    while let Some(at) = stack.pop() {
        if parsed.node_type(at) == php2rs_compatibility_tools::dom::NodeType::Element {
            add(parsed.prefix(at));
            for a in parsed.attributes(at) {
                if a.prefix.is_some() {
                    add(a.prefix.as_deref());
                }
            }
        }
        stack.extend(parsed.children(at).iter().rev());
    }
    prefixes
}

/// The namespace declarations of the element `id`: the bindings of the
/// used `prefixes` that it has and its parent element has not. php-dom
/// does not list the declarations themselves, so one whose prefix no
/// node uses is lost.
fn declarations(
    parsed: &php2rs_compatibility_tools::dom::Document,
    id: php2rs_compatibility_tools::dom::NodeId,
    prefixes: &[Option<String>],
) -> Vec<(Option<String>, String)> {
    let parent = parsed
        .parent(id)
        .filter(|p| parsed.node_type(*p) == php2rs_compatibility_tools::dom::NodeType::Element);
    prefixes
        .iter()
        .filter_map(|prefix| {
            let uri = parsed.lookup_namespace_uri(id, prefix.as_deref())?;
            let inherited = parent.and_then(|p| parsed.lookup_namespace_uri(p, prefix.as_deref()));
            (inherited != Some(uri)).then(|| (prefix.clone(), uri.to_owned()))
        })
        .collect()
}

fn attribute_node(a: &php2rs_compatibility_tools::dom::Attribute) -> NodeData {
    let mut node = NodeData::new(Kind::Attr, &a.name);
    a.local_name.clone_into(&mut node.local_name);
    node.prefix.clone_from(&a.prefix);
    node.namespace.clone_from(&a.namespace_uri);
    node
}

/// `Dom\XMLDocument::createFromString($source)`.
///
/// # Errors
///
/// What `createFromString()` refuses.
pub fn xml_document_from_string(
    source: &[u8],
) -> Result<Value, php2rs_compatibility_tools::dom::modern::CreateError> {
    use php2rs_compatibility_tools::dom::NodeType;
    let parsed = php2rs_compatibility_tools::dom::modern::XmlDocument::create_from_string(
        source,
        php2rs_compatibility_tools::dom::modern::XmlOptions::default(),
    )?;
    let mut tree = Tree::with_document(Flavor::Modern);
    tree.uri = Some(string_load_uri());
    tree.encoding = Some("UTF-8".to_owned());
    let (Some(root), Some(document)) = (
        parsed.document_element().and_then(|e| parsed.parent(e)),
        tree.document,
    ) else {
        return Ok(self::document(tree));
    };
    let mut stack: Vec<_> = parsed
        .children(root)
        .iter()
        .rev()
        .map(|c| (*c, document))
        .collect();
    while let Some((source, parent)) = stack.pop() {
        let data = parsed.data(source).unwrap_or_default();
        let node = match parsed.node_type(source) {
            NodeType::Element => {
                let mut node = NodeData::new(
                    Kind::Element {
                        attributes: Vec::new(),
                    },
                    parsed.node_name(source),
                );
                if let Some(local) = parsed.local_name(source) {
                    local.clone_into(&mut node.local_name);
                }
                node.prefix = parsed.prefix(source).map(str::to_owned);
                node.namespace = parsed.namespace_uri(source).map(str::to_owned);
                node
            }
            NodeType::Text | NodeType::EntityReference => {
                NodeData::new(Kind::Text, "#text").with_data(data)
            }
            NodeType::CData => NodeData::new(Kind::CData, "#cdata-section").with_data(data),
            NodeType::Comment => NodeData::new(Kind::Comment, "#comment").with_data(data),
            NodeType::ProcessingInstruction => {
                NodeData::new(Kind::ProcessingInstruction, parsed.node_name(source)).with_data(data)
            }
            NodeType::DocumentType => NodeData::new(
                Kind::DocumentType {
                    public_id: String::new(),
                    system_id: String::new(),
                },
                parsed.node_name(source),
            ),
            NodeType::Document => continue,
        };
        let id = tree.push(node);
        tree.append(parent, id);
        if parsed.node_type(source) == NodeType::Element {
            for a in parsed.attributes(source) {
                let attr = tree.push(attribute_node(a).with_data(&a.value));
                tree.add_attribute(id, attr);
            }
            stack.extend(parsed.children(source).iter().rev().map(|c| (*c, id)));
        }
    }
    Ok(self::document(tree))
}

/// `Dom\HTMLDocument::createFromString($source)`.
pub fn html_document_from_string(source: &str) -> Value {
    document(html5::parse(source))
}

/// `Dom\HTMLDocument::createEmpty()`.
pub fn html_document_create_empty() -> Value {
    let mut tree = Tree::with_document(Flavor::Modern);
    tree.html = true;
    tree.uri = Some("about:blank".to_owned());
    tree.encoding = Some("UTF-8".to_owned());
    document(tree)
}
