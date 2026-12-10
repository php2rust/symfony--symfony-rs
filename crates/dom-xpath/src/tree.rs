//! The document tree the XPath engine reads: the XPath 1.0 data model
//! (root, element, attribute, namespace, processing instruction, comment
//! and text nodes) over a DOM.
//!
//! Upstream: none

/// A node of the DOM tree, by index.
pub type NodeId = usize;

/// The DOM node types the engine tells apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeType {
    Document,
    Element,
    /// A text node.
    Text,
    /// A CDATA section, which XPath reads as text.
    Cdata,
    Comment,
    ProcessingInstruction,
    /// A document type node, which no XPath axis returns.
    DocumentType,
}

/// A qualified name: the local part, the prefix and the namespace URI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QName {
    pub local: String,
    pub prefix: Option<String>,
    pub namespace: Option<String>,
}

impl QName {
    /// `name()`: `prefix:local`, or `local`.
    pub fn qualified(&self) -> String {
        match &self.prefix {
            Some(p) if !p.is_empty() => format!("{p}:{}", self.local),
            _ => self.local.clone(),
        }
    }
}

/// An attribute of an element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeNode {
    pub name: QName,
    pub value: String,
}

/// What the engine needs from a DOM.
pub trait Tree {
    /// The document node.
    fn root(&self) -> NodeId;

    /// The node's type.
    fn node_type(&self, node: NodeId) -> NodeType;

    /// The node's parent.
    fn parent(&self, node: NodeId) -> Option<NodeId>;

    /// The node's children, in document order.
    fn children(&self, node: NodeId) -> &[NodeId];

    /// An element's name; `None` for another node.
    fn element_name(&self, node: NodeId) -> Option<QName>;

    /// An element's attributes, in document order (namespace declarations
    /// left out).
    fn attributes(&self, node: NodeId) -> Vec<AttributeNode>;

    /// The namespaces in scope on an element, as (prefix, URI), the
    /// `xml` prefix included.
    fn namespaces(&self, node: NodeId) -> Vec<(String, String)>;

    /// The data of a text, CDATA, comment or processing instruction
    /// node.
    fn character_data(&self, node: NodeId) -> String;

    /// A processing instruction's target.
    fn pi_target(&self, node: NodeId) -> String;

    /// Whether an attribute is of type ID (for `id()`).
    fn is_id(&self, element: NodeId, attribute: &AttributeNode) -> bool {
        let _ = (element, attribute);
        false
    }
}

/// An XPath node: a DOM node, or an element's attribute or namespace by
/// position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum XNode {
    Node(NodeId),
    Attribute(NodeId, usize),
    Namespace(NodeId, usize),
}

impl XNode {
    /// The element of an attribute or namespace node, or the node.
    pub const fn owner(self) -> NodeId {
        match self {
            Self::Node(n) | Self::Attribute(n, _) | Self::Namespace(n, _) => n,
        }
    }
}
