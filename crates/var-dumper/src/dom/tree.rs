//! The node tree behind the DOM objects: one arena per document (or per
//! node made without a document), shared by the objects of its nodes.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::Weak;

use super::objects::DomNode;

/// The HTML namespace.
pub(crate) const XHTML: &str = "http://www.w3.org/1999/xhtml";

/// Which DOM API a tree belongs to: the legacy `DOMNode` classes or PHP
/// 8.4's `Dom\Node` ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flavor {
    Legacy,
    Modern,
}

/// What a node is, with what only that kind holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Document,
    DocumentType {
        public_id: String,
        system_id: String,
    },
    Element {
        attributes: Vec<usize>,
    },
    /// An attribute; its owner element is [`NodeData::parent`] (PHP's
    /// `parentNode` of an attribute is null all the same).
    Attr,
    Text,
    CData,
    Comment,
    ProcessingInstruction,
}

/// One node.
#[derive(Clone, Debug)]
pub(crate) struct NodeData {
    pub(crate) kind: Kind,
    /// The qualified name of an element or attribute, a processing
    /// instruction's target, a doctype's name.
    pub(crate) name: String,
    pub(crate) local_name: String,
    pub(crate) prefix: Option<String>,
    pub(crate) namespace: Option<String>,
    /// The text of character data and processing instructions; the value
    /// of a modern attribute (a legacy one keeps it in text children).
    pub(crate) data: String,
    pub(crate) parent: Option<usize>,
    pub(crate) children: Vec<usize>,
    /// The namespace declarations of a legacy element (prefix, URI); a
    /// modern element has them as `xmlns` attributes.
    pub(crate) namespaces: Vec<(Option<String>, String)>,
}

impl NodeData {
    pub(crate) fn new(kind: Kind, name: &str) -> Self {
        Self {
            kind,
            name: name.to_owned(),
            local_name: name.to_owned(),
            prefix: None,
            namespace: None,
            data: String::new(),
            parent: None,
            children: Vec::new(),
            namespaces: Vec::new(),
        }
    }

    pub(crate) fn with_data(mut self, data: &str) -> Self {
        data.clone_into(&mut self.data);
        self
    }

    pub(crate) fn is_element(&self) -> bool {
        matches!(self.kind, Kind::Element { .. })
    }
}

/// A document's nodes, or the nodes made without one.
#[derive(Debug)]
pub(crate) struct Tree {
    pub(crate) flavor: Flavor,
    pub(crate) nodes: Vec<NodeData>,
    /// The document node, when there is a document.
    pub(crate) document: Option<usize>,
    /// A `Dom\HTMLDocument`.
    pub(crate) html: bool,
    /// `documentURI`.
    pub(crate) uri: Option<String>,
    /// The encoding of the XML declaration (`xmlEncoding`).
    pub(crate) encoding: Option<String>,
    pub(crate) xml_version: String,
    /// The objects of the nodes, so that a node is always the same object.
    pub(crate) objects: HashMap<usize, Weak<DomNode>>,
}

impl Tree {
    pub(crate) fn new(flavor: Flavor) -> Self {
        Self {
            flavor,
            nodes: Vec::new(),
            document: None,
            html: false,
            uri: None,
            encoding: None,
            xml_version: "1.0".to_owned(),
            objects: HashMap::new(),
        }
    }

    /// A tree with a document node.
    pub(crate) fn with_document(flavor: Flavor) -> Self {
        let mut tree = Self::new(flavor);
        tree.document = Some(tree.push(NodeData::new(Kind::Document, "#document")));
        tree
    }

    pub(crate) fn push(&mut self, node: NodeData) -> usize {
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    pub(crate) fn node(&self, id: usize) -> Option<&NodeData> {
        self.nodes.get(id)
    }

    /// Appends `child` (not yet attached) to `parent`.
    pub(crate) fn append(&mut self, parent: usize, child: usize) {
        if let Some(c) = self.nodes.get_mut(child) {
            c.parent = Some(parent);
        }
        if let Some(p) = self.nodes.get_mut(parent) {
            p.children.push(child);
        }
    }

    /// Adds the attribute `attr` (not yet attached) to `element`.
    pub(crate) fn add_attribute(&mut self, element: usize, attr: usize) {
        if let Some(a) = self.nodes.get_mut(attr) {
            a.parent = Some(element);
        }
        if let Some(NodeData {
            kind: Kind::Element { attributes },
            ..
        }) = self.nodes.get_mut(element)
        {
            attributes.push(attr);
        }
    }

    pub(crate) fn children(&self, id: usize) -> &[usize] {
        self.node(id).map_or(&[], |n| n.children.as_slice())
    }

    pub(crate) fn attributes(&self, id: usize) -> &[usize] {
        match self.node(id).map(|n| &n.kind) {
            Some(Kind::Element { attributes }) => attributes,
            _ => &[],
        }
    }

    pub(crate) fn kind(&self, id: usize) -> Option<&Kind> {
        self.node(id).map(|n| &n.kind)
    }

    pub(crate) fn is_element(&self, id: usize) -> bool {
        self.node(id).is_some_and(NodeData::is_element)
    }

    /// `parentNode`: a legacy attribute's is its owner element, a modern
    /// one has none.
    pub(crate) fn parent(&self, id: usize) -> Option<usize> {
        let node = self.node(id)?;
        if node.kind == Kind::Attr && self.flavor == Flavor::Modern {
            return None;
        }
        node.parent
    }

    /// The node's siblings, itself included, and its place among them; a
    /// legacy attribute's siblings are its owner's attributes.
    fn siblings(&self, id: usize) -> Option<(&[usize], usize)> {
        let parent = self.parent(id)?;
        let siblings = if self.kind(id) == Some(&Kind::Attr) {
            self.attributes(parent)
        } else {
            self.children(parent)
        };
        let at = siblings.iter().position(|c| *c == id)?;
        Some((siblings, at))
    }

    pub(crate) fn previous_sibling(&self, id: usize) -> Option<usize> {
        let (siblings, at) = self.siblings(id)?;
        siblings.get(at.checked_sub(1)?).copied()
    }

    pub(crate) fn next_sibling(&self, id: usize) -> Option<usize> {
        let (siblings, at) = self.siblings(id)?;
        siblings.get(at + 1).copied()
    }

    pub(crate) fn previous_element_sibling(&self, id: usize) -> Option<usize> {
        let (siblings, at) = self.siblings(id)?;
        siblings
            .get(..at)?
            .iter()
            .rev()
            .copied()
            .find(|s| self.is_element(*s))
    }

    pub(crate) fn next_element_sibling(&self, id: usize) -> Option<usize> {
        let (siblings, at) = self.siblings(id)?;
        siblings
            .get(at + 1..)?
            .iter()
            .copied()
            .find(|s| self.is_element(*s))
    }

    pub(crate) fn element_children(&self, id: usize) -> Vec<usize> {
        self.children(id)
            .iter()
            .copied()
            .filter(|c| self.is_element(*c))
            .collect()
    }

    /// `isConnected`: whether the node's root (through owner elements for
    /// attributes) is the document.
    pub(crate) fn is_connected(&self, id: usize) -> bool {
        let mut at = id;
        while let Some(up) = self.node(at).and_then(|n| n.parent) {
            at = up;
        }
        self.document == Some(at)
    }

    /// The text of the text and CDATA nodes below `id`, in tree order.
    pub(crate) fn descendant_text(&self, id: usize) -> String {
        let mut text = String::new();
        let mut stack: Vec<usize> = self.children(id).iter().rev().copied().collect();
        while let Some(at) = stack.pop() {
            let Some(node) = self.node(at) else {
                continue;
            };
            match node.kind {
                Kind::Text | Kind::CData => text.push_str(&node.data),
                Kind::Element { .. } => stack.extend(node.children.iter().rev()),
                _ => {}
            }
        }
        text
    }

    /// An attribute's value: a modern attribute keeps it, a legacy one
    /// has it as text children.
    pub(crate) fn attr_value(&self, id: usize) -> String {
        match self.flavor {
            Flavor::Legacy => self
                .children(id)
                .iter()
                .filter_map(|c| self.node(*c))
                .map(|n| n.data.as_str())
                .collect(),
            Flavor::Modern => self.node(id).map_or_else(String::new, |n| n.data.clone()),
        }
    }

    /// The value of the attribute named `name` of `element`, if any.
    pub(crate) fn get_attribute(&self, element: usize, name: &str) -> Option<String> {
        self.attributes(element)
            .iter()
            .find(|a| self.node(**a).is_some_and(|n| n.name == name))
            .map(|a| self.attr_value(*a))
    }

    /// `wholeText`: the text of the run of adjacent text nodes around
    /// `id`.
    pub(crate) fn whole_text(&self, id: usize) -> String {
        let is_text = |n: usize| matches!(self.kind(n), Some(Kind::Text | Kind::CData));
        let Some((siblings, at)) = self.siblings(id) else {
            return self.node(id).map_or_else(String::new, |n| n.data.clone());
        };
        let start = siblings
            .get(..at)
            .and_then(|before| before.iter().rposition(|s| !is_text(*s)))
            .map_or(0, |p| p + 1);
        siblings
            .get(start..)
            .unwrap_or_default()
            .iter()
            .take_while(|s| is_text(**s))
            .filter_map(|s| self.node(*s))
            .map(|n| n.data.as_str())
            .collect()
    }

    /// The first element below `id` (tree order) that `matches`.
    pub(crate) fn find_element(
        &self,
        id: usize,
        matches: impl Fn(&NodeData) -> bool,
    ) -> Option<usize> {
        let mut stack: Vec<usize> = self.children(id).iter().rev().copied().collect();
        while let Some(at) = stack.pop() {
            let node = self.node(at)?;
            if node.is_element() {
                if matches(node) {
                    return Some(at);
                }
                stack.extend(node.children.iter().rev());
            }
        }
        None
    }

    /// Whether `id` is an HTML element named `local`.
    pub(crate) fn is_html_element(&self, id: usize, local: &str) -> bool {
        self.node(id).is_some_and(|n| {
            n.is_element() && n.namespace.as_deref() == Some(XHTML) && n.local_name == local
        })
    }
}
