//! The tree PHP 8.4's `Dom\HTMLDocument` parses: html5ever's WHATWG tree
//! construction (as lexbor, PHP's parser, runs it) into an arena of
//! [`Node`]s.
//!
//! [`parse_document`] is `Dom\HTMLDocument::createFromString()` on a
//! decoded string; [`parse_fragment`] is `$element->innerHTML = $html`
//! on an HTML element. Scripting is off, as in PHP (`<noscript>`
//! content is parsed). A template's contents are kept in a fragment
//! node ([`NodeKind::Element::template_contents`]).
//!
//! Upstream: none

use std::borrow::Cow;
use std::cell::{Cell, RefCell};

use html5ever::interface::{ElemName, ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::tendril::{StrTendril, TendrilSink};
pub use html5ever::{Attribute, LocalName, Namespace, QualName};
use html5ever::{ParseOpts, ns};

/// A node of the parse tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeKind {
    /// The document (node 0).
    Document,
    /// A template's contents.
    Fragment,
    Doctype,
    Element {
        name: QualName,
        /// The attributes in source order, the first of each name.
        attributes: Vec<(QualName, String)>,
        /// The fragment holding a `<template>`'s contents.
        template_contents: Option<usize>,
        /// Whether a `MathML` `annotation-xml` element is an HTML
        /// integration point.
        integration_point: bool,
    },
    Text(String),
    Comment(String),
    ProcessingInstruction(String, String),
}

/// A node and its place in the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub kind: NodeKind,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
}

/// The parse tree: node 0 is the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tree {
    pub nodes: Vec<Node>,
}

impl Tree {
    /// The node `id`.
    pub fn node(&self, id: usize) -> Option<&Node> {
        self.nodes.get(id)
    }

    /// The node's children: for a `<template>`, its contents' children
    /// after its own (lexbor keeps them as the element's children).
    pub fn children(&self, id: usize) -> Vec<usize> {
        let Some(node) = self.nodes.get(id) else {
            return Vec::new();
        };
        let mut children = node.children.clone();
        if let NodeKind::Element {
            template_contents: Some(contents),
            ..
        } = &node.kind
        {
            children.extend(
                self.nodes
                    .get(*contents)
                    .map_or_else(Vec::new, |c| c.children.clone()),
            );
        }
        children
    }

    /// The first element below `id` in document order whose local name is
    /// `name` (`getElementsByTagName($name)->item(0)` for an HTML name).
    pub fn first_element_by_name(&self, id: usize, name: &str) -> Option<usize> {
        for child in self.children(id) {
            if let Some(Node {
                kind: NodeKind::Element { name: qual, .. },
                ..
            }) = self.nodes.get(child)
                && qual.ns == ns!(html)
                && &*qual.local == name
            {
                return Some(child);
            }
            if let Some(found) = self.first_element_by_name(child, name) {
                return Some(found);
            }
        }
        None
    }
}

/// `$name` as `prefix:local` or `local`.
pub fn qualified(name: &QualName) -> String {
    match &name.prefix {
        Some(prefix) => format!("{prefix}:{}", name.local),
        None => name.local.to_string(),
    }
}

/// The parser options: scripting off, as in PHP, and exact parse error
/// messages (the sink reads them).
fn parse_opts() -> ParseOpts {
    let mut opts = ParseOpts::default();
    opts.tree_builder.scripting_enabled = false;
    opts.tree_builder.exact_errors = true;
    opts
}

/// `Dom\HTMLDocument::createFromString($html)`'s tree.
pub fn parse_document(html: &str) -> Tree {
    let nodes = html5ever::parse_document(Sink::new(), parse_opts()).one(StrTendril::from(html));
    Tree { nodes }
}

/// `$element->innerHTML = $html` on an HTML element named `context`
/// (lower case): the tree whose node [`fragment_root`] has the parsed
/// nodes as its children.
pub fn parse_fragment(html: &str, context: &str) -> Tree {
    let name = QualName::new(None, ns!(html), LocalName::from(context));
    let nodes = html5ever::parse_fragment(Sink::new(), parse_opts(), name, Vec::new(), false)
        .one(StrTendril::from(html));
    Tree { nodes }
}

/// The node of a [`parse_fragment`] tree whose children are the
/// fragment: the `html` element the fragment algorithm makes.
pub fn fragment_root(tree: &Tree) -> Option<usize> {
    tree.node(0)?.children.iter().copied().find(|c| {
        matches!(
            tree.node(*c).map(|n| &n.kind),
            Some(NodeKind::Element { .. })
        )
    })
}

/// The tree html5ever builds into.
#[derive(Debug)]
struct Sink {
    nodes: RefCell<Vec<Node>>,
    /// Whether the last tree builder step ignored characters in the "in
    /// column group" mode. Lexbor reads a run of text as one token: it
    /// inserts the token's leading whitespace and ignores the rest,
    /// whitespace in it included; html5ever inserts every whitespace run.
    /// Whitespace that follows ignored characters is dropped as lexbor does.
    ignoring_column_group_text: Cell<bool>,
}

/// An element's name, owned.
#[derive(Debug)]
struct Name(QualName);

impl ElemName for Name {
    fn ns(&self) -> &Namespace {
        &self.0.ns
    }

    fn local_name(&self) -> &LocalName {
        &self.0.local
    }
}

impl Sink {
    fn new() -> Self {
        Self {
            nodes: RefCell::new(vec![Node {
                kind: NodeKind::Document,
                parent: None,
                children: Vec::new(),
            }]),
            ignoring_column_group_text: Cell::new(false),
        }
    }

    fn push(&self, kind: NodeKind) -> usize {
        self.ignoring_column_group_text.set(false);
        let mut nodes = self.nodes.borrow_mut();
        nodes.push(Node {
            kind,
            parent: None,
            children: Vec::new(),
        });
        nodes.len() - 1
    }

    fn detach(&self, node: usize) {
        let mut nodes = self.nodes.borrow_mut();
        if let Some(parent) = nodes.get(node).and_then(|n| n.parent) {
            if let Some(p) = nodes.get_mut(parent) {
                p.children.retain(|c| *c != node);
            }
            if let Some(n) = nodes.get_mut(node) {
                n.parent = None;
            }
        }
    }

    /// Inserts `child` into `parent` at `index` (the end when `None`),
    /// merging text into an adjacent text node.
    fn insert(&self, parent: usize, index: Option<usize>, child: NodeOrText<usize>) {
        let mut nodes = self.nodes.borrow_mut();
        let len = nodes.get(parent).map_or(0, |p| p.children.len());
        let at = index.unwrap_or(len);
        match child {
            NodeOrText::AppendText(text) => {
                if self.ignoring_column_group_text.get()
                    && text
                        .chars()
                        .all(|c| matches!(c, '\t' | '\n' | '\x0C' | '\r' | ' '))
                {
                    return;
                }
                let before = at
                    .checked_sub(1)
                    .and_then(|i| nodes.get(parent)?.children.get(i).copied());
                if let Some(prev) = before
                    && let Some(Node {
                        kind: NodeKind::Text(existing),
                        ..
                    }) = nodes.get_mut(prev)
                {
                    existing.push_str(&text);
                    return;
                }
                nodes.push(Node {
                    kind: NodeKind::Text(text.to_string()),
                    parent: Some(parent),
                    children: Vec::new(),
                });
                let id = nodes.len() - 1;
                if let Some(p) = nodes.get_mut(parent) {
                    p.children.insert(at, id);
                }
            }
            NodeOrText::AppendNode(node) => {
                drop(nodes);
                self.detach(node);
                let mut nodes = self.nodes.borrow_mut();
                let len = nodes.get(parent).map_or(0, |p| p.children.len());
                if let Some(p) = nodes.get_mut(parent) {
                    p.children.insert(at.min(len), node);
                }
                if let Some(n) = nodes.get_mut(node) {
                    n.parent = Some(parent);
                }
            }
        }
    }
}

impl TreeSink for Sink {
    type Handle = usize;
    type Output = Vec<Node>;
    type ElemName<'a> = Name;

    fn finish(self) -> Self::Output {
        self.nodes.into_inner()
    }

    /// Notes ignored characters in the "in column group" mode (the
    /// messages are exact, see [`parse_opts`]).
    fn parse_error(&self, msg: Cow<'static, str>) {
        self.ignoring_column_group_text.set(
            msg.starts_with("Unexpected token Characters(")
                && msg.ends_with("in insertion mode InColumnGroup"),
        );
    }

    fn get_document(&self) -> usize {
        0
    }

    fn elem_name<'a>(&'a self, target: &'a usize) -> Name {
        match self.nodes.borrow().get(*target).map(|n| &n.kind) {
            Some(NodeKind::Element { name, .. }) => Name(name.clone()),
            _ => Name(QualName::new(
                None,
                Namespace::from(""),
                LocalName::from(""),
            )),
        }
    }

    fn create_element(&self, name: QualName, attrs: Vec<Attribute>, flags: ElementFlags) -> usize {
        let template_contents = flags.template.then(|| self.push(NodeKind::Fragment));
        self.push(NodeKind::Element {
            name,
            attributes: attrs
                .into_iter()
                .map(|a| (a.name, a.value.to_string()))
                .collect(),
            template_contents,
            integration_point: flags.mathml_annotation_xml_integration_point,
        })
    }

    fn create_comment(&self, text: StrTendril) -> usize {
        self.push(NodeKind::Comment(text.to_string()))
    }

    fn create_pi(&self, target: StrTendril, data: StrTendril) -> usize {
        self.push(NodeKind::ProcessingInstruction(
            target.to_string(),
            data.to_string(),
        ))
    }

    fn append(&self, parent: &usize, child: NodeOrText<usize>) {
        self.insert(*parent, None, child);
    }

    fn append_based_on_parent_node(
        &self,
        element: &usize,
        prev_element: &usize,
        child: NodeOrText<usize>,
    ) {
        let has_parent = self
            .nodes
            .borrow()
            .get(*element)
            .is_some_and(|n| n.parent.is_some());
        if has_parent {
            self.append_before_sibling(element, child);
        } else {
            self.append(prev_element, child);
        }
    }

    fn append_doctype_to_document(
        &self,
        _name: StrTendril,
        _public: StrTendril,
        _system: StrTendril,
    ) {
        let doctype = self.push(NodeKind::Doctype);
        self.insert(0, None, NodeOrText::AppendNode(doctype));
    }

    fn get_template_contents(&self, target: &usize) -> usize {
        match self.nodes.borrow().get(*target).map(|n| &n.kind) {
            Some(NodeKind::Element {
                template_contents: Some(contents),
                ..
            }) => *contents,
            _ => *target,
        }
    }

    fn is_mathml_annotation_xml_integration_point(&self, handle: &usize) -> bool {
        matches!(
            self.nodes.borrow().get(*handle).map(|n| &n.kind),
            Some(NodeKind::Element {
                integration_point: true,
                ..
            })
        )
    }

    fn same_node(&self, x: &usize, y: &usize) -> bool {
        x == y
    }

    fn set_quirks_mode(&self, _mode: QuirksMode) {}

    fn append_before_sibling(&self, sibling: &usize, new_node: NodeOrText<usize>) {
        let (parent, index) = {
            let nodes = self.nodes.borrow();
            let Some(parent) = nodes.get(*sibling).and_then(|n| n.parent) else {
                return;
            };
            let index = nodes
                .get(parent)
                .and_then(|p| p.children.iter().position(|c| c == sibling));
            (parent, index)
        };
        if let NodeOrText::AppendNode(node) = &new_node {
            self.detach(*node);
        }
        // the sibling's index again: detaching may have moved it
        let index = self
            .nodes
            .borrow()
            .get(parent)
            .and_then(|p| p.children.iter().position(|c| c == sibling))
            .or(index);
        self.insert(parent, index, new_node);
    }

    fn add_attrs_if_missing(&self, target: &usize, attrs: Vec<Attribute>) {
        if let Some(Node {
            kind: NodeKind::Element { attributes, .. },
            ..
        }) = self.nodes.borrow_mut().get_mut(*target)
        {
            for a in attrs {
                if !attributes.iter().any(|(n, _)| *n == a.name) {
                    attributes.push((a.name, a.value.to_string()));
                }
            }
        }
    }

    fn remove_from_parent(&self, target: &usize) {
        self.detach(*target);
    }

    fn reparent_children(&self, node: &usize, new_parent: &usize) {
        let children = self
            .nodes
            .borrow()
            .get(*node)
            .map_or_else(Vec::new, |n| n.children.clone());
        for child in children {
            self.insert(*new_parent, None, NodeOrText::AppendNode(child));
        }
    }
}
