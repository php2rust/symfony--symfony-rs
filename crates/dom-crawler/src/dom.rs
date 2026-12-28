//! The part of PHP's DOM extension that dom-crawler works with:
//! `DOMDocument`, its nodes (`DOMElement`, `DOMText`, `DOMAttr`, ...) and
//! `DOMXPath`, over the tree of `php2rust-dom-html`.
//!
//! A [`DomDocument`] is a handle, as a PHP object is: clones share the
//! document, and a [`DomNode`] is a document and a node in it, so two
//! nodes are the same node (`===`) when both are equal.
//!
//! A document is in one of two modes. An HTML document (`loadHTML()`, or
//! the copy `Crawler::parseHtml5()` makes) has no namespaces, and its
//! `id` attributes are IDs. An XML document (`loadXML()`, or a new
//! `DOMDocument`) keeps namespace declarations as `xmlns` and `xmlns:*`
//! attributes, as `saveHTML()` writes them, and XPath sees its elements
//! and attributes in their namespaces (see [`xml`]).
//!
//! Upstream: none

pub mod xml;

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use php_dom_xpath::{AttributeNode, DomXPath, Tree, Value, XNode, XPathError};
use php2rs_compatibility_tools::dom::{LoadError, Refusal, RefusalReason};
use php2rs_compatibility_tools::dom_html::{Attribute, Document, Kind, NodeId};

use crate::html5;
use crate::markup_declarations::transcode;

/// How XPath and `getElementById()` read the document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// No namespaces; `id` attributes are IDs.
    Html,
    /// Namespaces from the `xmlns` attributes; no IDs.
    Xml,
}

#[derive(Debug)]
struct Data {
    tree: Document,
    mode: Mode,
    detached: xml::Detached,
}

impl Data {
    /// Detaches `child` from its parent; its names stay in their
    /// namespaces.
    fn detach(&mut self, parent: NodeId, child: NodeId) -> bool {
        if self.mode == Mode::Xml && self.tree.parent(child) == Some(parent) {
            let bindings = xml::Namespaced(&self.tree, &self.detached).used_bindings(child);
            self.detached.insert(child, bindings);
        }
        self.tree.remove_child(parent, child)
    }

    /// The tree as XPath sees it.
    fn with_view<R>(&self, f: impl FnOnce(&dyn Tree) -> R) -> R {
        match self.mode {
            Mode::Html => f(&self.tree),
            Mode::Xml => f(&xml::Namespaced(&self.tree, &self.detached)),
        }
    }
}

/// A `DOMException`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomException {
    pub message: String,
    pub code: i64,
}

impl DomException {
    fn invalid_character() -> Self {
        Self {
            message: "Invalid Character Error".to_owned(),
            code: 5,
        }
    }

    fn wrong_document() -> Self {
        Self {
            message: "Wrong Document Error".to_owned(),
            code: 4,
        }
    }

    fn not_found() -> Self {
        Self {
            message: "Not Found Error".to_owned(),
            code: 8,
        }
    }

    fn hierarchy_request() -> Self {
        Self {
            message: "Hierarchy Request Error".to_owned(),
            code: 3,
        }
    }
}

impl fmt::Display for DomException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for DomException {}

/// A `DOMDocument`.
#[derive(Debug, Clone)]
pub struct DomDocument(Arc<RwLock<Data>>);

impl PartialEq for DomDocument {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for DomDocument {}

impl Default for DomDocument {
    fn default() -> Self {
        Self::new()
    }
}

impl DomDocument {
    /// `new \DOMDocument()`: an empty XML document.
    #[must_use]
    pub fn new() -> Self {
        Self::from_tree(Document::new(), Mode::Xml)
    }

    /// A document over a tree.
    #[must_use]
    pub fn from_tree(tree: Document, mode: Mode) -> Self {
        Self(Arc::new(RwLock::new(Data {
            tree,
            mode,
            detached: xml::Detached::new(),
        })))
    }

    /// The `DOMDocument` that `Crawler::parseHtml5()` builds from decoded
    /// HTML.
    #[must_use]
    pub fn from_html5(html: &str) -> Self {
        Self::from_tree(html5::parse(html), Mode::Html)
    }

    fn read(&self) -> RwLockReadGuard<'_, Data> {
        self.0.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self) -> RwLockWriteGuard<'_, Data> {
        self.0.write().unwrap_or_else(PoisonError::into_inner)
    }

    /// The document's mode.
    #[must_use]
    pub fn mode(&self) -> Mode {
        self.read().mode
    }

    /// `$doc->loadHTML($source)`: `false` (and the document unchanged)
    /// for an empty source.
    pub fn load_html(&self, source: &[u8]) -> bool {
        match php2rs_compatibility_tools::dom_html::load_html(source) {
            Ok(tree) => {
                let mut data = self.write();
                data.tree = tree;
                data.mode = Mode::Html;
                data.detached.clear();
                true
            }
            Err(_) => false,
        }
    }

    /// `$doc->loadXML($source)` (errors silenced, and kept for
    /// [`libxml_get_errors`]): `false` for a source that is not
    /// well-formed, which leaves the document empty.
    pub fn load_xml(&self, source: &[u8]) -> bool {
        let load = |source: &[u8]| {
            php2rs_compatibility_tools::dom::load_xml(
                source,
                php2rs_compatibility_tools::dom::LoadOptions::default(),
            )
        };
        let loaded = match load(source) {
            Err(LoadError::Refused(Refusal {
                reason: RefusalReason::Encoding { name },
                ..
            })) => transcode(source, &name).and_then(|source| load(&source).ok()),
            loaded => loaded.ok(),
        };
        let tree = loaded
            .and_then(|loaded| {
                LIBXML_ERRORS.with_borrow_mut(|errors| errors.extend(loaded.errors));
                loaded.document
            })
            .map(|document| xml::copy(&document));
        let loaded = tree.is_some();
        let mut data = self.write();
        data.tree = tree.unwrap_or_default();
        data.mode = Mode::Xml;
        data.detached.clear();
        loaded
    }

    /// The document node.
    #[must_use]
    pub fn node(&self) -> DomNode {
        DomNode::new(self.clone(), XNode::Node(0))
    }

    /// `$doc->documentElement`.
    #[must_use]
    pub fn document_element(&self) -> Option<DomNode> {
        let element = self.read().tree.document_element();
        element.map(|id| DomNode::new(self.clone(), XNode::Node(id)))
    }

    /// `$doc->createElement($name)`.
    ///
    /// # Errors
    ///
    /// "Invalid Character Error" for a name that is not an XML name.
    pub fn create_element(&self, name: &str) -> Result<DomNode, DomException> {
        if !html5::is_xml_name(name) {
            return Err(DomException::invalid_character());
        }
        let id = self.write().tree.create(Kind::Element {
            name: name.to_owned(),
            attributes: Vec::new(),
        });
        Ok(DomNode::new(self.clone(), XNode::Node(id)))
    }

    /// `$doc->createTextNode($data)`.
    #[must_use]
    pub fn create_text_node(&self, data: &str) -> DomNode {
        let id = self.write().tree.create(Kind::Text(data.to_owned()));
        DomNode::new(self.clone(), XNode::Node(id))
    }

    /// `$doc->getElementById($id)`: the first element in document order
    /// with that ID.
    #[must_use]
    pub fn get_element_by_id(&self, id: &str) -> Option<DomNode> {
        let found = {
            let data = self.read();
            data.with_view(|tree| {
                descendants(tree, tree.root()).into_iter().find(|&n| {
                    tree.attributes(n)
                        .iter()
                        .any(|a| a.value == id && tree.is_id(n, a))
                })
            })
        };
        found.map(|n| DomNode::new(self.clone(), XNode::Node(n)))
    }

    /// `$doc->getElementsByTagName($name)`.
    #[must_use]
    pub fn get_elements_by_tag_name(&self, name: &str) -> Vec<DomNode> {
        self.node().get_elements_by_tag_name(name)
    }

    /// `$doc->saveHTML()` of the document, or `saveHTML($node)` of a node.
    #[must_use]
    pub fn save_html(&self, node: Option<&DomNode>) -> Vec<u8> {
        let data = self.read();
        match node.map(|n| n.node) {
            None => php2rs_compatibility_tools::dom_html::save_html(&data.tree, false)
                .unwrap_or_default(),
            Some(XNode::Node(id)) => {
                php2rs_compatibility_tools::dom_html::save_html_node(&data.tree, id, false)
            }
            Some(XNode::Attribute(id, i)) => {
                // An attribute is written as ` name="value"`.
                let attribute = data.with_view(|tree| tree.attributes(id).into_iter().nth(i));
                attribute.map_or_else(Vec::new, |a| {
                    let mut doc = Document::new();
                    let element = doc.create(Kind::Element {
                        name: "a".to_owned(),
                        attributes: vec![Attribute {
                            name: a.name.qualified(),
                            value: Some(a.value.into_bytes()),
                        }],
                    });
                    doc.append(0, element);
                    let html =
                        php2rs_compatibility_tools::dom_html::save_html_node(&doc, element, false);
                    html.strip_prefix(b"<a")
                        .and_then(|h| h.strip_suffix(b"></a>"))
                        .map_or_else(|| html.clone(), <[u8]>::to_vec)
                })
            }
            Some(XNode::Namespace(..)) => Vec::new(),
        }
    }

    /// `(new \DOMXPath($doc))->evaluate($expression, $context)`, with the
    /// namespaces registered.
    ///
    /// # Errors
    ///
    /// The expression is not valid XPath, or uses an unknown prefix or
    /// function.
    pub fn xpath_evaluate(
        &self,
        expression: &[u8],
        context: Option<&DomNode>,
        namespaces: &[(String, String)],
    ) -> Result<XPathValue, XPathError> {
        let value = {
            let data = self.read();
            data.with_view(|tree| {
                let mut xpath = DomXPath::new(tree);
                for (prefix, uri) in namespaces {
                    xpath.register_namespace(prefix, uri);
                }
                xpath.evaluate(expression, context.map(|c| c.node))
            })
        }?;
        Ok(match value {
            Value::NodeSet(nodes) => XPathValue::NodeList(
                nodes
                    .into_iter()
                    .map(|n| DomNode::new(self.clone(), n))
                    .collect(),
            ),
            Value::Boolean(b) => XPathValue::Boolean(b),
            Value::Number(n) => XPathValue::Number(n),
            Value::String(s) => XPathValue::String(s),
        })
    }

    /// `$xpath->query($expression, $context)`: the nodes (none for an
    /// expression whose value is not a node set), or `None` where PHP warns
    /// and returns `false` (an invalid expression).
    #[must_use]
    pub fn xpath_query(
        &self,
        expression: &[u8],
        context: Option<&DomNode>,
        namespaces: &[(String, String)],
    ) -> Option<Vec<DomNode>> {
        match self.xpath_evaluate(expression, context, namespaces) {
            Ok(XPathValue::NodeList(nodes)) => Some(nodes),
            Ok(_) => Some(Vec::new()),
            Err(_) => None,
        }
    }

    /// `$node->lookupNamespaceURI($prefix)` for each of `nodes`, which are
    /// in this document.
    pub(crate) fn lookup_namespace_uris(
        &self,
        nodes: &[DomNode],
        prefix: &str,
    ) -> Vec<Option<String>> {
        if prefix == "xml" {
            return vec![Some(xml::XML_NAMESPACE.to_owned()); nodes.len()];
        }
        let data = self.read();
        if data.mode == Mode::Html {
            // libxml's HTML parser declares no namespaces
            return vec![None; nodes.len()];
        }
        let view = xml::Namespaced(&data.tree, &data.detached);
        let name = format!("xmlns:{prefix}");
        let mut in_scope = HashMap::new();
        nodes
            .iter()
            .map(|node| view.lookup(node.node, (prefix, &name), &mut in_scope))
            .collect()
    }

    /// The value of the attribute `name` in scope of the last element that
    /// has one in scope, like `(//namespace::*)[last()]` but in linear time.
    pub(crate) fn last_declaration(&self, name: &str) -> Option<String> {
        let data = self.read();
        let tree = &data.tree;
        let last_element = |parent: NodeId, before: usize| {
            tree.children(parent)[..before]
                .iter()
                .rposition(|&c| tree.name(c).is_some())
        };
        let mut declaration = None;
        let mut path: Vec<(NodeId, usize)> = Vec::new();
        let mut node = tree.document_element()?;
        loop {
            if let Some(a) = tree.attribute(node, name) {
                declaration = Some(String::from_utf8_lossy(a.value()).into_owned());
            }
            let mut next = last_element(node, tree.children(node).len()).map(|i| (node, i));
            // walk back in document order until an element declares the prefix, then only follow the last children
            while declaration.is_none() && next.is_none() {
                let (parent, at) = path.pop()?;
                next = last_element(parent, at).map(|i| (parent, i));
            }
            let Some((parent, at)) = next else {
                return declaration.filter(|uri| !uri.is_empty());
            };
            path.push((parent, at));
            node = tree.children(parent)[at];
        }
    }
}

thread_local! {
    static LIBXML_ERRORS: std::cell::RefCell<Vec<php2rs_compatibility_tools::dom::LibxmlError>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// `libxml_get_errors()`: the errors of the loads on this thread since
/// the last [`libxml_clear_errors`].
#[must_use]
pub fn libxml_get_errors() -> Vec<php2rs_compatibility_tools::dom::LibxmlError> {
    LIBXML_ERRORS.with_borrow(Clone::clone)
}

/// `libxml_clear_errors()`.
pub fn libxml_clear_errors() {
    LIBXML_ERRORS.with_borrow_mut(Vec::clear);
}

/// What `DOMXPath::evaluate()` returns.
#[derive(Debug, Clone, PartialEq)]
pub enum XPathValue {
    /// A `DOMNodeList`.
    NodeList(Vec<DomNode>),
    Boolean(bool),
    Number(f64),
    String(String),
}

/// The nodes under `node`, in document order (`node` left out).
fn descendants(tree: &dyn Tree, node: NodeId) -> Vec<NodeId> {
    let mut out = Vec::new();
    let mut stack: Vec<NodeId> = tree.children(node).iter().rev().copied().collect();
    while let Some(n) = stack.pop() {
        out.push(n);
        stack.extend(tree.children(n).iter().rev());
    }
    out
}

/// PHP's `XML_*_NODE` node types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeType {
    Element,
    Attribute,
    Text,
    CdataSection,
    ProcessingInstruction,
    Comment,
    Document,
    DocumentType,
    /// A `DOMNameSpaceNode` (`XML_NAMESPACE_DECL`).
    Namespace,
}

impl NodeType {
    /// `$node->nodeType`.
    #[must_use]
    pub const fn as_int(self) -> i64 {
        match self {
            Self::Element => 1,
            Self::Attribute => 2,
            Self::Text => 3,
            Self::CdataSection => 4,
            Self::ProcessingInstruction => 7,
            Self::Comment => 8,
            Self::Document => 9,
            Self::DocumentType => 10,
            Self::Namespace => 18,
        }
    }
}

/// A node of a [`DomDocument`].
#[derive(Debug, Clone)]
pub struct DomNode {
    document: DomDocument,
    node: XNode,
}

impl PartialEq for DomNode {
    fn eq(&self, other: &Self) -> bool {
        self.document == other.document && self.node == other.node
    }
}

impl Eq for DomNode {}

impl DomNode {
    const fn new(document: DomDocument, node: XNode) -> Self {
        Self { document, node }
    }

    /// The node in the XPath data model.
    #[must_use]
    pub const fn xnode(&self) -> XNode {
        self.node
    }

    /// `$node->ownerDocument` (for the document node, itself).
    #[must_use]
    pub fn owner_document(&self) -> DomDocument {
        self.document.clone()
    }

    fn at(&self, node: XNode) -> Self {
        Self::new(self.document.clone(), node)
    }

    /// The attribute or namespace this node is, as XPath sees it.
    fn named(&self) -> Option<(String, String)> {
        let data = self.document.read();
        match self.node {
            XNode::Node(_) => None,
            XNode::Attribute(n, i) => data.with_view(|tree| {
                tree.attributes(n)
                    .into_iter()
                    .nth(i)
                    .map(|a: AttributeNode| (a.name.qualified(), a.value))
            }),
            XNode::Namespace(n, i) => data.with_view(|tree| {
                tree.namespaces(n).into_iter().nth(i).map(|(prefix, uri)| {
                    let name = if prefix.is_empty() {
                        "xmlns".to_owned()
                    } else {
                        format!("xmlns:{prefix}")
                    };
                    (name, uri)
                })
            }),
        }
    }

    /// `$node->nodeType`.
    #[must_use]
    pub fn node_type(&self) -> NodeType {
        match self.node {
            XNode::Attribute(..) => NodeType::Attribute,
            XNode::Namespace(..) => NodeType::Namespace,
            XNode::Node(id) => match self.document.read().tree.kind(id) {
                Kind::Document => NodeType::Document,
                Kind::DocumentType { .. } => NodeType::DocumentType,
                Kind::Element { .. } => NodeType::Element,
                Kind::Text(_) => NodeType::Text,
                Kind::Cdata(_) => NodeType::CdataSection,
                Kind::Comment(_) => NodeType::Comment,
                Kind::ProcessingInstruction { .. } => NodeType::ProcessingInstruction,
            },
        }
    }

    /// `$node instanceof \DOMElement`.
    #[must_use]
    pub fn is_element(&self) -> bool {
        self.node_type() == NodeType::Element
    }

    /// `get_debug_type($node)`.
    #[must_use]
    pub fn class_name(&self) -> &'static str {
        match self.node_type() {
            NodeType::Element => "DOMElement",
            NodeType::Attribute => "DOMAttr",
            NodeType::Text => "DOMText",
            NodeType::CdataSection => "DOMCdataSection",
            NodeType::ProcessingInstruction => "DOMProcessingInstruction",
            NodeType::Comment => "DOMComment",
            NodeType::Document => "DOMDocument",
            NodeType::DocumentType => "DOMDocumentType",
            NodeType::Namespace => "DOMNameSpaceNode",
        }
    }

    /// `$node->nodeName`.
    #[must_use]
    pub fn node_name(&self) -> String {
        let XNode::Node(id) = self.node else {
            return self.named().map_or_default(|(name, _)| name);
        };
        match self.document.read().tree.kind(id) {
            Kind::Document => "#document".to_owned(),
            Kind::DocumentType { name, .. } => name.clone().unwrap_or_default(),
            Kind::Element { name, .. } => name.clone(),
            Kind::Text(_) => "#text".to_owned(),
            Kind::Cdata(_) => "#cdata-section".to_owned(),
            Kind::Comment(_) => "#comment".to_owned(),
            Kind::ProcessingInstruction { target, .. } => target.clone(),
        }
    }

    /// `$node->nodeValue`: the text content of an element, the value of
    /// an attribute, the data of character data; `None` for the document
    /// and the doctype.
    #[must_use]
    pub fn node_value(&self) -> Option<String> {
        let XNode::Node(id) = self.node else {
            return self.named().map(|(_, value)| value);
        };
        let data = self.document.read();
        match data.tree.kind(id) {
            Kind::Document | Kind::DocumentType { .. } => None,
            Kind::Element { .. } => Some(text_content(&data.tree, id)),
            Kind::Text(s) | Kind::Cdata(s) | Kind::Comment(s) => Some(s.clone()),
            Kind::ProcessingInstruction { data, .. } => Some(data.clone().unwrap_or_default()),
        }
    }

    /// `$node->textContent`.
    #[must_use]
    pub fn text_content(&self) -> String {
        match self.node {
            XNode::Node(id) => {
                let data = self.document.read();
                match data.tree.kind(id) {
                    Kind::Document => data
                        .tree
                        .document_element()
                        .map_or_else(String::new, |e| text_content(&data.tree, e)),
                    Kind::DocumentType { .. } => String::new(),
                    _ => {
                        drop(data);
                        self.node_value().unwrap_or_default()
                    }
                }
            }
            _ => self.node_value().unwrap_or_default(),
        }
    }

    /// `$node->parentNode` (`null` for an attribute, as in PHP).
    #[must_use]
    pub fn parent_node(&self) -> Option<Self> {
        match self.node {
            XNode::Node(id) => {
                let parent = self.document.read().tree.parent(id);
                parent.map(|p| self.at(XNode::Node(p)))
            }
            XNode::Attribute(..) => None,
            XNode::Namespace(n, _) => Some(self.at(XNode::Node(n))),
        }
    }

    /// `$node->childNodes`.
    #[must_use]
    pub fn child_nodes(&self) -> Vec<Self> {
        let XNode::Node(id) = self.node else {
            return Vec::new();
        };
        let children = self.document.read().tree.children(id).to_vec();
        children
            .into_iter()
            .map(|c| self.at(XNode::Node(c)))
            .collect()
    }

    /// `$node->firstChild`.
    #[must_use]
    pub fn first_child(&self) -> Option<Self> {
        self.child_nodes().into_iter().next()
    }

    fn sibling(&self, offset: isize) -> Option<Self> {
        let XNode::Node(id) = self.node else {
            return None;
        };
        let data = self.document.read();
        let parent = data.tree.parent(id)?;
        let siblings = data.tree.children(parent);
        let at = siblings.iter().position(|&c| c == id)?;
        let next = siblings.get(at.checked_add_signed(offset)?).copied()?;
        drop(data);
        Some(self.at(XNode::Node(next)))
    }

    /// `$node->nextSibling`.
    #[must_use]
    pub fn next_sibling(&self) -> Option<Self> {
        self.sibling(1)
    }

    /// `$node->previousSibling`.
    #[must_use]
    pub fn previous_sibling(&self) -> Option<Self> {
        self.sibling(-1)
    }

    /// `$element->attributes`: (name, value), in document order. In an
    /// XML document, namespace declarations are left out.
    #[must_use]
    pub fn attributes(&self) -> Vec<(String, String)> {
        let XNode::Node(id) = self.node else {
            return Vec::new();
        };
        let data = self.document.read();
        data.tree
            .attributes(id)
            .iter()
            .filter(|a| data.mode == Mode::Html || !xml::is_declaration(&a.name))
            .map(|a| {
                (
                    a.name.clone(),
                    String::from_utf8_lossy(a.value()).into_owned(),
                )
            })
            .collect()
    }

    /// `$element->localName` and `$element->namespaceURI`.
    pub(crate) fn local_name(&self) -> Option<(String, Option<String>)> {
        let XNode::Node(id) = self.node else {
            return None;
        };
        self.document
            .read()
            .with_view(|tree| tree.element_name(id))
            .map(|name| (name.local, name.namespace))
    }

    /// `$element->hasAttribute($name)`.
    #[must_use]
    pub fn has_attribute(&self, name: &str) -> bool {
        let XNode::Node(id) = self.node else {
            return false;
        };
        self.document.read().tree.attribute(id, name).is_some()
    }

    /// `$element->getAttribute($name)`: `''` when it has none.
    #[must_use]
    pub fn get_attribute(&self, name: &str) -> String {
        let XNode::Node(id) = self.node else {
            return String::new();
        };
        self.document
            .read()
            .tree
            .attribute(id, name)
            .map_or_default(|a| String::from_utf8_lossy(a.value()).into_owned())
    }

    /// `$element->setAttribute($name, $value)`.
    ///
    /// # Errors
    ///
    /// "Invalid Character Error" for a name that is not an XML name.
    pub fn set_attribute(&self, name: &str, value: &str) -> Result<(), DomException> {
        if !html5::is_xml_name(name) {
            return Err(DomException::invalid_character());
        }
        if let XNode::Node(id) = self.node {
            self.document.write().tree.set_attribute(
                id,
                Attribute {
                    name: name.to_owned(),
                    value: Some(value.as_bytes().to_vec()),
                },
            );
        }
        Ok(())
    }

    /// `$node->appendChild($child)`: moves `child` to the end of this
    /// node's children.
    ///
    /// # Errors
    ///
    /// "Wrong Document Error" for a node of another document; "Hierarchy
    /// Request Error" for an attribute, or this node or an ancestor.
    pub fn append_child(&self, child: &Self) -> Result<(), DomException> {
        if self.document != child.document {
            return Err(DomException::wrong_document());
        }
        let (XNode::Node(parent), XNode::Node(child)) = (self.node, child.node) else {
            return Err(DomException::hierarchy_request());
        };
        let mut data = self.document.write();
        let mut at = Some(parent);
        while let Some(n) = at {
            if n == child {
                return Err(DomException::hierarchy_request());
            }
            at = data.tree.parent(n);
        }
        if let Some(old) = data.tree.parent(child) {
            data.detach(old, child);
        }
        data.tree.append(parent, child);
        Ok(())
    }

    /// `$node->removeChild($child)`: detaches the child.
    ///
    /// # Errors
    ///
    /// "Not Found Error" when it is not a child of this node.
    pub fn remove_child(&self, child: &Self) -> Result<(), DomException> {
        let (XNode::Node(parent), XNode::Node(child_id)) = (self.node, child.node) else {
            return Err(DomException::not_found());
        };
        if self.document != child.document || !self.document.write().detach(parent, child_id) {
            return Err(DomException::not_found());
        }
        Ok(())
    }

    /// `$node->replaceChild($new, $old)`: `new` takes the place of `old`,
    /// which is detached.
    ///
    /// # Errors
    ///
    /// "Wrong Document Error" for a node of another document, "Not Found
    /// Error" when `old` is not a child of this node.
    pub fn replace_child(&self, new: &Self, old: &Self) -> Result<(), DomException> {
        if self.document != new.document {
            return Err(DomException::wrong_document());
        }
        let (XNode::Node(parent), XNode::Node(new_id), XNode::Node(old_id)) =
            (self.node, new.node, old.node)
        else {
            return Err(DomException::hierarchy_request());
        };
        let mut data = self.document.write();
        let Some(at) = data.tree.children(parent).iter().position(|&c| c == old_id) else {
            return Err(DomException::not_found());
        };
        if let Some(previous) = data.tree.parent(new_id) {
            data.detach(previous, new_id);
        }
        let at = data
            .tree
            .children(parent)
            .iter()
            .position(|&c| c == old_id)
            .unwrap_or(at);
        data.detach(parent, old_id);
        data.tree.nodes[parent].children.insert(at, new_id);
        data.tree.nodes[new_id].parent = Some(parent);
        Ok(())
    }

    /// `$node->getElementsByTagName($name)`: the descendant elements
    /// named `name` (`*`: all), in document order.
    #[must_use]
    pub fn get_elements_by_tag_name(&self, name: &str) -> Vec<Self> {
        let XNode::Node(id) = self.node else {
            return Vec::new();
        };
        let found: Vec<NodeId> = {
            let data = self.document.read();
            descendants(&data.tree, id)
                .into_iter()
                .filter(|&n| data.tree.name(n).is_some_and(|n| name == "*" || n == name))
                .collect()
        };
        found.into_iter().map(|n| self.at(XNode::Node(n))).collect()
    }

    /// `$node->isSameNode($other)`.
    #[must_use]
    pub fn is_same_node(&self, other: &Self) -> bool {
        self == other
    }
}

/// The text of the text and CDATA nodes under `node`.
fn text_content(tree: &Document, node: NodeId) -> String {
    let mut out = String::new();
    for n in descendants(tree, node) {
        if let Kind::Text(s) | Kind::Cdata(s) = tree.kind(n) {
            out.push_str(s);
        }
    }
    out
}
