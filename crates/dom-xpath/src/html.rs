//! [`Tree`] over the HTML tree of `php2rust-dom-html` (what
//! `DOMDocument::loadHTML()` builds, and what dom-crawler's documents
//! are): elements and attributes have no namespace, and every element
//! has the `xml` namespace in scope; `id` attributes are IDs.
//!
//! Upstream: none

use php2rs_compatibility_tools::dom_html::{Document, Kind};

use crate::tree::{AttributeNode, NodeId, NodeType, QName, Tree};

const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";

fn plain(name: &str) -> QName {
    QName {
        local: name.to_owned(),
        prefix: None,
        namespace: None,
    }
}

impl Tree for Document {
    fn root(&self) -> NodeId {
        0
    }

    fn node_type(&self, node: NodeId) -> NodeType {
        match self.kind(node) {
            Kind::Document => NodeType::Document,
            Kind::DocumentType { .. } => NodeType::DocumentType,
            Kind::Element { .. } => NodeType::Element,
            Kind::Text(_) => NodeType::Text,
            Kind::Cdata(_) => NodeType::Cdata,
            Kind::Comment(_) => NodeType::Comment,
            Kind::ProcessingInstruction { .. } => NodeType::ProcessingInstruction,
        }
    }

    fn parent(&self, node: NodeId) -> Option<NodeId> {
        Self::parent(self, node)
    }

    fn children(&self, node: NodeId) -> &[NodeId] {
        Self::children(self, node)
    }

    fn element_name(&self, node: NodeId) -> Option<QName> {
        match self.kind(node) {
            Kind::Element { name, .. } => Some(plain(name)),
            _ => None,
        }
    }

    fn attributes(&self, node: NodeId) -> Vec<AttributeNode> {
        match self.kind(node) {
            Kind::Element { attributes, .. } => attributes
                .iter()
                .map(|a| AttributeNode {
                    name: plain(&a.name),
                    value: String::from_utf8_lossy(a.value()).into_owned(),
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    fn namespaces(&self, node: NodeId) -> Vec<(String, String)> {
        match self.kind(node) {
            Kind::Element { .. } => vec![("xml".to_owned(), XML_NAMESPACE.to_owned())],
            _ => Vec::new(),
        }
    }

    fn character_data(&self, node: NodeId) -> String {
        match self.kind(node) {
            Kind::Text(s) | Kind::Cdata(s) | Kind::Comment(s) => s.clone(),
            Kind::ProcessingInstruction { data, .. } => data.clone().unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// `loadHTML()` makes every `id` attribute an ID.
    fn is_id(&self, _element: NodeId, attribute: &AttributeNode) -> bool {
        attribute.name.local == "id"
    }

    fn pi_target(&self, node: NodeId) -> String {
        match self.kind(node) {
            Kind::ProcessingInstruction { target, .. } => target.clone(),
            _ => String::new(),
        }
    }
}
