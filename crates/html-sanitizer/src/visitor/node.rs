//! Port of Symfony\Component\HtmlSanitizer\Visitor\Node and Model\Cursor: the sanitized
//! tree (document, blocked, element and text nodes) and its rendering.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/html-sanitizer Visitor/Node/Node.php Visitor/Node/NodeInterface.php Visitor/Node/BlockedNode.php Visitor/Node/DocumentNode.php Visitor/Node/TextNode.php Visitor/Model/Cursor.php

use indexmap::IndexMap;

use crate::text_sanitizer::string_sanitizer::encode_html_entities;

/// HTML5 elements which are self-closing (`Node::VOID_ELEMENTS`).
const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "keygen", "link", "meta", "param",
    "source", "track", "wbr",
];

/// A node of the sanitized tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeKind {
    /// `DocumentNode`: the root; renders its children.
    Document,
    /// `BlockedNode`: renders its children only.
    Blocked,
    /// `Node`: an element with its attributes (`None`: removed by a
    /// sanitizer).
    Element {
        tag_name: String,
        attributes: IndexMap<String, Option<String>>,
    },
    /// `TextNode`: encoded text.
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    kind: NodeKind,
    parent: Option<usize>,
    children: Vec<usize>,
}

/// The sanitized tree; node 0 is the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tree {
    nodes: Vec<Entry>,
}

impl Default for Tree {
    fn default() -> Self {
        Self::new()
    }
}

impl Tree {
    /// A tree with only the document node.
    pub fn new() -> Self {
        Self {
            nodes: vec![Entry {
                kind: NodeKind::Document,
                parent: None,
                children: Vec::new(),
            }],
        }
    }

    /// `addChild()`: adds `kind` as the last child of `parent`.
    ///
    /// # Panics
    ///
    /// When `parent` is a text node (`LogicException`: text nodes cannot
    /// have children) or not a node of this tree.
    pub fn add_child(&mut self, parent: usize, kind: NodeKind) -> usize {
        assert!(
            !matches!(self.nodes[parent].kind, NodeKind::Text(_)),
            "Text nodes cannot have children."
        );
        let id = self.nodes.len();
        self.nodes.push(Entry {
            kind,
            parent: Some(parent),
            children: Vec::new(),
        });
        self.nodes[parent].children.push(id);
        id
    }

    /// `getParent()`.
    pub fn parent(&self, id: usize) -> Option<usize> {
        self.nodes.get(id).and_then(|n| n.parent)
    }

    /// The node `id`.
    pub fn kind(&self, id: usize) -> Option<&NodeKind> {
        self.nodes.get(id).map(|n| &n.kind)
    }

    /// `Node::setAttribute()`: keeps the first declaration unless
    /// `override_value` is set.
    pub fn set_attribute(
        &mut self,
        id: usize,
        name: &str,
        value: Option<String>,
        override_value: bool,
    ) {
        if let Some(Entry {
            kind: NodeKind::Element { attributes, .. },
            ..
        }) = self.nodes.get_mut(id)
            && (override_value || !attributes.contains_key(name))
        {
            attributes.insert(name.to_owned(), value);
        }
    }

    /// `render()` of the document.
    pub fn render(&self) -> String {
        self.render_node(0)
    }

    /// `render()` of the node `id` (iterative, for deep trees); empty when
    /// the tree has no such node.
    pub fn render_node(&self, id: usize) -> String {
        enum Step {
            Open(usize),
            Close(usize),
        }
        let mut out = String::new();
        let mut stack = vec![Step::Open(id)];
        while let Some(step) = stack.pop() {
            match step {
                Step::Open(id) => {
                    let Some(entry) = self.nodes.get(id) else {
                        continue;
                    };
                    match &entry.kind {
                        NodeKind::Text(text) => {
                            out.push_str(&encode_html_entities(text.as_bytes()));
                            continue;
                        }
                        NodeKind::Element {
                            tag_name,
                            attributes,
                        } => {
                            out.push('<');
                            out.push_str(tag_name);
                            render_attributes(attributes, &mut out);
                            if VOID_ELEMENTS.contains(&tag_name.as_str()) {
                                out.push_str(" />");
                                continue;
                            }
                            out.push('>');
                            stack.push(Step::Close(id));
                        }
                        NodeKind::Document | NodeKind::Blocked => {}
                    }
                    stack.extend(entry.children.iter().rev().map(|&c| Step::Open(c)));
                }
                Step::Close(id) => {
                    if let NodeKind::Element { tag_name, .. } = &self.nodes[id].kind {
                        out.push_str("</");
                        out.push_str(tag_name);
                        out.push('>');
                    }
                }
            }
        }
        out
    }
}

/// `renderAttributes()`.
fn render_attributes(attributes: &IndexMap<String, Option<String>>, out: &mut String) {
    for (name, value) in attributes {
        let Some(value) = value else {
            // A sanitizer found suspect data inside.
            continue;
        };
        out.push(' ');
        out.push_str(&encode_html_entities(name.as_bytes()));
        if !value.is_empty() {
            // IE8 reads `` as a blank attribute value; a trailing space
            // makes it quote the value.
            let value = if value.contains('`') {
                format!("{value} ")
            } else {
                value.clone()
            };
            out.push_str("=\"");
            out.push_str(&encode_html_entities(value.as_bytes()));
            out.push('"');
        }
    }
}
