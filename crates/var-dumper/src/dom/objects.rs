//! The DOM objects: nodes, node lists and maps, token lists,
//! `DOMImplementation` and `DOMXPath`, legacy and modern, with the
//! property values PHP 8.4 gives them (recorded from PHP 8.4.27).
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use super::tree::{Flavor, Kind, NodeData, Tree, XHTML};
use super::{classes, serialize};

pub(crate) type Shared = Arc<Mutex<Tree>>;

pub(crate) fn lock(tree: &Shared) -> MutexGuard<'_, Tree> {
    tree.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `$nodeType` constants.
const XML_ELEMENT_NODE: i64 = 1;
const XML_ATTRIBUTE_NODE: i64 = 2;
const XML_TEXT_NODE: i64 = 3;
const XML_CDATA_SECTION_NODE: i64 = 4;
const XML_PI_NODE: i64 = 7;
const XML_COMMENT_NODE: i64 = 8;
const XML_DOCUMENT_NODE: i64 = 9;
const XML_DOCUMENT_TYPE_NODE: i64 = 10;
const XML_HTML_DOCUMENT_NODE: i64 = 13;

/// The class of the node `id`.
fn class_of(tree: &Tree, id: usize) -> &'static str {
    let Some(node) = tree.node(id) else {
        return "DOMNode";
    };
    match (tree.flavor, &node.kind) {
        (Flavor::Legacy, Kind::Document) => "DOMDocument",
        (Flavor::Legacy, Kind::DocumentType { .. }) => "DOMDocumentType",
        (Flavor::Legacy, Kind::Element { .. }) => "DOMElement",
        (Flavor::Legacy, Kind::Attr) => "DOMAttr",
        (Flavor::Legacy, Kind::Text) => "DOMText",
        (Flavor::Legacy, Kind::CData) => "DOMCdataSection",
        (Flavor::Legacy, Kind::Comment) => "DOMComment",
        (Flavor::Legacy, Kind::ProcessingInstruction) => "DOMProcessingInstruction",
        (Flavor::Modern, Kind::Document) if tree.html => "Dom\\HTMLDocument",
        (Flavor::Modern, Kind::Document) => "Dom\\XMLDocument",
        (Flavor::Modern, Kind::DocumentType { .. }) => "Dom\\DocumentType",
        (Flavor::Modern, Kind::Element { .. })
            if tree.html && node.namespace.as_deref() == Some(XHTML) =>
        {
            "Dom\\HTMLElement"
        }
        (Flavor::Modern, Kind::Element { .. }) => "Dom\\Element",
        (Flavor::Modern, Kind::Attr) => "Dom\\Attr",
        (Flavor::Modern, Kind::Text) => "Dom\\Text",
        (Flavor::Modern, Kind::CData) => "Dom\\CDATASection",
        (Flavor::Modern, Kind::Comment) => "Dom\\Comment",
        (Flavor::Modern, Kind::ProcessingInstruction) => "Dom\\ProcessingInstruction",
    }
}

/// The object of the node `id` (always the same object for one node);
/// null for `None`.
pub(crate) fn node_value(shared: &Shared, tree: &mut Tree, id: Option<usize>) -> Value {
    let Some(id) = id.filter(|id| tree.node(*id).is_some()) else {
        return Value::Null;
    };
    if let Some(node) = tree.objects.get(&id).and_then(std::sync::Weak::upgrade) {
        return Value::Object(node);
    }
    let node = Arc::new(DomNode {
        tree: Arc::clone(shared),
        id,
        class: class_of(tree, id),
    });
    tree.objects.insert(id, Arc::downgrade(&node));
    Value::Object(node)
}

fn string(s: &str) -> Value {
    Value::from(s)
}

fn optional(s: Option<&str>) -> Value {
    s.map_or(Value::Null, string)
}

fn int(n: usize) -> Value {
    Value::Int(i64::try_from(n).unwrap_or(i64::MAX))
}

/// The number of characters of character data.
fn length(s: &str) -> Value {
    int(s.chars().count())
}

/// A DOM node object.
pub struct DomNode {
    tree: Shared,
    id: usize,
    class: &'static str,
}

impl fmt::Debug for DomNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DomNode")
            .field("class", &self.class)
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl DomNode {
    fn list(&self, tree: &mut Tree, class: &'static str, ids: &[usize]) -> Value {
        let items = ids
            .iter()
            .enumerate()
            .map(|(i, id)| (int(i), node_value(&self.tree, tree, Some(*id))))
            .collect();
        DomList::value(class, items, None)
    }

    /// `$node->$name`; `None` for a property the class does not have.
    #[expect(
        clippy::too_many_lines,
        reason = "one match over PHP's node properties reads best in one place"
    )]
    pub fn read(&self, name: &str) -> Option<Value> {
        let mut guard = lock(&self.tree);
        let tree = &mut *guard;
        let id = self.id;
        let node = tree.node(id)?.clone();
        let legacy = tree.flavor == Flavor::Legacy;
        let modern = !legacy;
        let is_document = node.kind == Kind::Document;
        let is_element = node.is_element();
        let is_attr = node.kind == Kind::Attr;
        let is_char_data = matches!(node.kind, Kind::Text | Kind::CData | Kind::Comment)
            || (modern && node.kind == Kind::ProcessingInstruction);
        let is_text = matches!(node.kind, Kind::Text | Kind::CData);
        let is_doctype = matches!(node.kind, Kind::DocumentType { .. });
        let is_pi = node.kind == Kind::ProcessingInstruction;
        if !classes::class_info(self.class)?
            .properties
            .iter()
            .any(|p| p.name == name)
        {
            return None;
        }
        let value = match name {
            "nodeName" | "tagName" => string(&node_name(tree, &node)),
            "nodeValue" => match node.kind {
                Kind::Element { .. } if legacy => string(&tree.descendant_text(id)),
                Kind::Attr => string(&tree.attr_value(id)),
                Kind::Text | Kind::CData | Kind::Comment | Kind::ProcessingInstruction => {
                    string(&node.data)
                }
                _ => Value::Null,
            },
            "nodeType" => Value::Int(match node.kind {
                Kind::Element { .. } => XML_ELEMENT_NODE,
                Kind::Attr => XML_ATTRIBUTE_NODE,
                Kind::Text => XML_TEXT_NODE,
                Kind::CData => XML_CDATA_SECTION_NODE,
                Kind::ProcessingInstruction => XML_PI_NODE,
                Kind::Comment => XML_COMMENT_NODE,
                Kind::Document if modern && tree.html => XML_HTML_DOCUMENT_NODE,
                Kind::Document => XML_DOCUMENT_NODE,
                Kind::DocumentType { .. } => XML_DOCUMENT_TYPE_NODE,
            }),
            "parentNode" => {
                let parent = tree.parent(id);
                node_value(&self.tree, tree, parent)
            }
            "parentElement" => {
                let parent = tree.parent(id).filter(|p| tree.is_element(*p));
                node_value(&self.tree, tree, parent)
            }
            "childNodes" => {
                let class = if legacy {
                    "DOMNodeList"
                } else {
                    "Dom\\NodeList"
                };
                self.list(tree, class, &node.children)
            }
            "firstChild" => node_value(&self.tree, tree, node.children.first().copied()),
            "lastChild" => node_value(&self.tree, tree, node.children.last().copied()),
            "previousSibling" => {
                let sibling = tree.previous_sibling(id);
                node_value(&self.tree, tree, sibling)
            }
            "nextSibling" => {
                let sibling = tree.next_sibling(id);
                node_value(&self.tree, tree, sibling)
            }
            "attributes" if is_element => {
                let class = if legacy {
                    "DOMNamedNodeMap"
                } else {
                    "Dom\\NamedNodeMap"
                };
                let attributes = tree.attributes(id).to_vec();
                if legacy {
                    // a legacy map is keyed by the attributes' local names
                    let items = attributes
                        .iter()
                        .map(|a| {
                            let key = tree
                                .node(*a)
                                .map_or_else(String::new, |n| n.local_name.clone());
                            (string(&key), node_value(&self.tree, tree, Some(*a)))
                        })
                        .collect();
                    DomList::value(class, items, None)
                } else {
                    self.list(tree, class, &attributes)
                }
            }
            "attributes" | "schemaTypeInfo" | "internalSubset" => Value::Null,
            "isConnected" => Value::Bool(tree.is_connected(id)),
            "ownerDocument" => {
                let document = tree.document.filter(|_| !is_document);
                node_value(&self.tree, tree, document)
            }
            "namespaceURI" => optional(node.namespace.as_deref()),
            "prefix" if legacy => string(node.prefix.as_deref().unwrap_or("")),
            "prefix" => optional(node.prefix.as_deref()),
            "localName" if legacy && !(is_element || is_attr) => Value::Null,
            "localName" => string(&node.local_name),
            "baseURI" => match (&tree.uri, tree.flavor) {
                (Some(uri), _) if tree.document.is_some() => string(uri),
                (_, Flavor::Modern) => string("about:blank"),
                _ => Value::Null,
            },
            "textContent" => match node.kind {
                Kind::Document if modern => Value::Null,
                Kind::Document | Kind::Element { .. } => string(&tree.descendant_text(id)),
                Kind::Attr => string(&tree.attr_value(id)),
                Kind::DocumentType { .. } => string(""),
                _ => string(&node.data),
            },
            "className" => string(&tree.get_attribute(id, "class").unwrap_or_default()),
            "id" => string(&tree.get_attribute(id, "id").unwrap_or_default()),
            "classList" => {
                let value = tree.get_attribute(id, "class").unwrap_or_default();
                let mut tokens: Vec<&str> = Vec::new();
                for token in value.split_ascii_whitespace() {
                    if !tokens.contains(&token) {
                        tokens.push(token);
                    }
                }
                let items = tokens
                    .iter()
                    .enumerate()
                    .map(|(i, t)| (int(i), string(t)))
                    .collect();
                DomList::value("Dom\\TokenList", items, Some(value.clone()))
            }
            "firstElementChild" | "documentElement" => {
                let child = tree.element_children(id).first().copied();
                node_value(&self.tree, tree, child)
            }
            "lastElementChild" => {
                let child = tree.element_children(id).last().copied();
                node_value(&self.tree, tree, child)
            }
            "childElementCount" => int(tree.element_children(id).len()),
            "previousElementSibling" => {
                let sibling = tree.previous_element_sibling(id);
                node_value(&self.tree, tree, sibling)
            }
            "nextElementSibling" => {
                let sibling = tree.next_element_sibling(id);
                node_value(&self.tree, tree, sibling)
            }
            "innerHTML" => string(&serialize::inner(tree, id)),
            "substitutedNodeValue" => string(&tree.descendant_text(id)),
            "data" if is_char_data || is_pi => string(&node.data),
            "length" if is_char_data => length(&node.data),
            "wholeText" if is_text => string(&tree.whole_text(id)),
            "name" if is_attr && legacy => string(&node.local_name),
            "target" | "name" => string(&node.name),
            "value" => string(&tree.attr_value(id)),
            "ownerElement" => {
                let owner = node.parent.filter(|_| is_attr);
                node_value(&self.tree, tree, owner)
            }
            "entities" | "notations" if is_doctype => {
                let class = if legacy {
                    "DOMNamedNodeMap"
                } else {
                    "Dom\\DtdNamedNodeMap"
                };
                DomList::value(class, Vec::new(), None)
            }
            "publicId" | "systemId" => match &node.kind {
                Kind::DocumentType {
                    public_id,
                    system_id,
                } => string(if name == "publicId" {
                    public_id
                } else {
                    system_id
                }),
                _ => string(""),
            },
            // documents
            "doctype" => {
                let doctype = node
                    .children
                    .iter()
                    .copied()
                    .find(|c| matches!(tree.kind(*c), Some(Kind::DocumentType { .. })));
                node_value(&self.tree, tree, doctype)
            }
            "implementation" => DomImplementation::value(tree.flavor),
            "encoding" | "xmlEncoding" if legacy => optional(tree.encoding.as_deref()),
            "xmlEncoding" | "characterSet" | "charset" | "inputEncoding" => string("UTF-8"),
            "xmlStandalone" | "formatOutput" | "validateOnParse" | "resolveExternals"
            | "recover" | "substituteEntities" => Value::Bool(false),
            "specified" | "strictErrorChecking" | "preserveWhiteSpace" => Value::Bool(true),
            "xmlVersion" => string(&tree.xml_version),
            "documentURI" | "URL" => match (&tree.uri, tree.flavor) {
                (Some(uri), _) => string(uri),
                (None, Flavor::Modern) => string("about:blank"),
                (None, Flavor::Legacy) => Value::Null,
            },
            "body" | "head" => {
                let root = tree.element_children(id).first().copied();
                let found = root
                    .filter(|r| tree.is_html_element(*r, "html"))
                    .and_then(|r| {
                        tree.element_children(r).into_iter().find(|c| {
                            tree.is_html_element(*c, name)
                                || (name == "body" && tree.is_html_element(*c, "frameset"))
                        })
                    });
                node_value(&self.tree, tree, found)
            }
            "title" => {
                let title = tree.find_element(id, |n| {
                    n.namespace.as_deref() == Some(XHTML) && n.local_name == "title"
                });
                let text = title.map_or_else(String::new, |t| tree.descendant_text(t));
                string(&text.split_ascii_whitespace().collect::<Vec<_>>().join(" "))
            }
            // the deprecated properties, which castDom() does not read
            _ => return None,
        };
        Some(value)
    }

    /// The tree's document object.
    fn document(&self) -> Option<(Shared, usize)> {
        let document = lock(&self.tree).document?;
        Some((Arc::clone(&self.tree), document))
    }

    /// `createElement()` and the other node factories of a document.
    fn create(&self, node: NodeData) -> Value {
        let mut tree = lock(&self.tree);
        let id = tree.push(node);
        node_value(&self.tree, &mut tree, Some(id))
    }
}

/// `nodeName` (`tagName` of an element).
fn node_name(tree: &Tree, node: &NodeData) -> String {
    match node.kind {
        Kind::Document => "#document".to_owned(),
        Kind::Text => "#text".to_owned(),
        Kind::CData => "#cdata-section".to_owned(),
        Kind::Comment => "#comment".to_owned(),
        Kind::Element { .. }
            if tree.flavor == Flavor::Modern
                && tree.html
                && node.namespace.as_deref() == Some(XHTML) =>
        {
            node.name.to_ascii_uppercase()
        }
        _ => node.name.clone(),
    }
}

fn string_argument(arguments: &[Value], at: usize) -> String {
    arguments.get(at).map_or_else(String::new, |v| {
        String::from_utf8_lossy(&crate::string(v)).into_owned()
    })
}

impl PhpObject for DomNode {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        classes::instance_of(self.class, class)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        classes::class_info(self.class)
    }

    fn property(&self, name: &[u8]) -> Option<Value> {
        self.read(&String::from_utf8_lossy(name))
            .filter(|v| !matches!(v, Value::Null))
    }

    fn methods(&self) -> Vec<String> {
        match self.class {
            "DOMDocument" | "Dom\\XMLDocument" => vec!["saveXML".to_owned()],
            "Dom\\HTMLDocument" => [
                "saveHTML",
                "createElement",
                "createTextNode",
                "createAttribute",
                "createProcessingInstruction",
            ]
            .map(str::to_owned)
            .to_vec(),
            _ => Vec::new(),
        }
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !self.methods().iter().any(|m| m.eq_ignore_ascii_case(name)) {
            return None;
        }
        let (shared, document) = self.document()?;
        let value = match name.to_ascii_lowercase().as_str() {
            "savexml" => Value::from(serialize::save_xml(&lock(&shared), document, true)),
            "savehtml" => Value::from(serialize::save_html(&lock(&shared), document)),
            "createelement" => {
                let local = string_argument(arguments, 0).to_ascii_lowercase();
                let mut node = NodeData::new(
                    Kind::Element {
                        attributes: Vec::new(),
                    },
                    &local,
                );
                node.namespace = Some(XHTML.to_owned());
                self.create(node)
            }
            "createtextnode" => self.create(
                NodeData::new(Kind::Text, "#text").with_data(&string_argument(arguments, 0)),
            ),
            "createattribute" => {
                let local = string_argument(arguments, 0).to_ascii_lowercase();
                self.create(NodeData::new(Kind::Attr, &local))
            }
            "createprocessinginstruction" => self.create(
                NodeData::new(Kind::ProcessingInstruction, &string_argument(arguments, 0))
                    .with_data(&string_argument(arguments, 1)),
            ),
            _ => return None,
        };
        Some(Ok(value))
    }
}

/// A `DOMNodeList`, `DOMNamedNodeMap`, `Dom\TokenList` or another list
/// object: a snapshot of its items.
#[derive(Debug)]
pub struct DomList {
    class: &'static str,
    items: Vec<(Value, Value)>,
    /// A token list's `value`.
    value: Option<String>,
}

impl DomList {
    fn value(class: &'static str, items: Vec<(Value, Value)>, value: Option<String>) -> Value {
        Value::Object(Arc::new(Self {
            class,
            items,
            value,
        }))
    }

    /// `$list->$name`.
    pub fn read(&self, name: &str) -> Option<Value> {
        match name {
            "length" => Some(int(self.items.len())),
            "value" => self.value.as_deref().map(string),
            _ => None,
        }
    }
}

impl PhpObject for DomList {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        classes::instance_of(self.class, class)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        classes::class_info(self.class)
    }

    fn property(&self, name: &[u8]) -> Option<Value> {
        self.read(&String::from_utf8_lossy(name))
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        Some(Ok(i64::try_from(self.items.len()).unwrap_or(i64::MAX)))
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(Ok(self.items.clone()))
    }
}

/// `new DOMImplementation()` or `new Dom\Implementation()`.
#[derive(Debug)]
pub struct DomImplementation {
    flavor: Flavor,
}

impl DomImplementation {
    pub(crate) fn value(flavor: Flavor) -> Value {
        Value::Object(Arc::new(Self { flavor }))
    }
}

impl PhpObject for DomImplementation {
    fn class(&self) -> &str {
        match self.flavor {
            Flavor::Legacy => "DOMImplementation",
            Flavor::Modern => "Dom\\Implementation",
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        classes::instance_of(self.class(), class)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        classes::class_info(self.class())
    }

    fn methods(&self) -> Vec<String> {
        vec!["createDocumentType".to_owned()]
    }

    /// `createDocumentType($qualifiedName, $publicId, $systemId)`: a
    /// doctype without a document.
    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("createDocumentType") {
            return None;
        }
        let mut tree = Tree::new(self.flavor);
        let id = tree.push(NodeData::new(
            Kind::DocumentType {
                public_id: string_argument(arguments, 1),
                system_id: string_argument(arguments, 2),
            },
            &string_argument(arguments, 0),
        ));
        let shared = Arc::new(Mutex::new(tree));
        let value = node_value(&shared, &mut lock(&shared), Some(id));
        Some(Ok(value))
    }
}

/// `new DOMXPath($document)` or `new Dom\XPath($document)`.
#[derive(Debug)]
pub struct DomXPath {
    flavor: Flavor,
    document: Value,
}

impl DomXPath {
    /// `$xpath->$name`.
    pub fn read(&self, name: &str) -> Option<Value> {
        match name {
            "document" => Some(self.document.clone()),
            "registerNodeNamespaces" => Some(Value::Bool(true)),
            _ => None,
        }
    }
}

impl PhpObject for DomXPath {
    fn class(&self) -> &str {
        match self.flavor {
            Flavor::Legacy => "DOMXPath",
            Flavor::Modern => "Dom\\XPath",
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        classes::instance_of(self.class(), class)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        classes::class_info(self.class())
    }

    fn property(&self, name: &[u8]) -> Option<Value> {
        self.read(&String::from_utf8_lossy(name))
    }
}

/// `$object->$name` for a DOM object; `None` for another object or a
/// property it does not have.
pub fn read_property(object: &php_value::Object, name: &str) -> Option<Value> {
    if let Some(node) = object.downcast_ref::<DomNode>() {
        return node.read(name);
    }
    if let Some(list) = object.downcast_ref::<DomList>() {
        return list.read(name);
    }
    object.downcast_ref::<DomXPath>()?.read(name)
}

/// A new XPath object over `document`.
pub(crate) fn xpath(flavor: Flavor, document: Value) -> Value {
    Value::Object(Arc::new(DomXPath { flavor, document }))
}
