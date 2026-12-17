//! `Dom\HTMLDocument::createFromString()`: the HTML5 parse (WHATWG tree
//! construction, by html5ever, as PHP 8.4's lexbor does it; PLAN.md stack
//! row "HTML5 parsing for `DomCrawler`") copied into a modern DOM tree, the
//! doctype and namespaces kept. Scripting is off, as in PHP. A template's
//! contents become its children.
//!
//! The tree sink is symfony-dom-crawler's (`html5.rs`), which keeps no
//! doctype or namespace.
//!
//! Upstream: none

use std::borrow::Cow;
use std::cell::RefCell;

use html5ever::interface::{ElemName, ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::tendril::{StrTendril, TendrilSink};
use html5ever::{Attribute, LocalName, Namespace, ParseOpts, QualName, parse_document};

use super::tree::{Flavor, Kind, NodeData, Tree};

/// A node of the parse tree.
#[derive(Debug)]
enum Html5Kind {
    Document,
    Fragment,
    Doctype {
        name: String,
        public_id: String,
        system_id: String,
    },
    Element {
        name: QualName,
        attributes: Vec<(QualName, String)>,
        template_contents: Option<usize>,
        integration_point: bool,
    },
    Text(String),
    Comment(String),
    ProcessingInstruction(String, String),
}

#[derive(Debug)]
struct Html5Node {
    kind: Html5Kind,
    parent: Option<usize>,
    children: Vec<usize>,
}

/// The tree html5ever builds into.
#[derive(Debug, Default)]
struct Sink {
    nodes: RefCell<Vec<Html5Node>>,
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
            nodes: RefCell::new(vec![Html5Node {
                kind: Html5Kind::Document,
                parent: None,
                children: Vec::new(),
            }]),
        }
    }

    fn push(&self, kind: Html5Kind) -> usize {
        let mut nodes = self.nodes.borrow_mut();
        nodes.push(Html5Node {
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
                let before = at
                    .checked_sub(1)
                    .and_then(|i| nodes.get(parent)?.children.get(i).copied());
                if let Some(prev) = before
                    && let Some(Html5Node {
                        kind: Html5Kind::Text(existing),
                        ..
                    }) = nodes.get_mut(prev)
                {
                    existing.push_str(&text);
                    return;
                }
                nodes.push(Html5Node {
                    kind: Html5Kind::Text(text.to_string()),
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
    type Output = Vec<Html5Node>;
    type ElemName<'a> = Name;

    fn finish(self) -> Self::Output {
        self.nodes.into_inner()
    }

    fn parse_error(&self, _msg: Cow<'static, str>) {}

    fn get_document(&self) -> usize {
        0
    }

    fn elem_name<'a>(&'a self, target: &'a usize) -> Name {
        match self.nodes.borrow().get(*target).map(|n| &n.kind) {
            Some(Html5Kind::Element { name, .. }) => Name(name.clone()),
            _ => Name(QualName::new(
                None,
                Namespace::from(""),
                LocalName::from(""),
            )),
        }
    }

    fn create_element(&self, name: QualName, attrs: Vec<Attribute>, flags: ElementFlags) -> usize {
        let template_contents = flags.template.then(|| self.push(Html5Kind::Fragment));
        self.push(Html5Kind::Element {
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
        self.push(Html5Kind::Comment(text.to_string()))
    }

    fn create_pi(&self, target: StrTendril, data: StrTendril) -> usize {
        self.push(Html5Kind::ProcessingInstruction(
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
        name: StrTendril,
        public_id: StrTendril,
        system_id: StrTendril,
    ) {
        let doctype = self.push(Html5Kind::Doctype {
            name: name.to_string(),
            public_id: public_id.to_string(),
            system_id: system_id.to_string(),
        });
        self.insert(0, None, NodeOrText::AppendNode(doctype));
    }

    fn get_template_contents(&self, target: &usize) -> usize {
        match self.nodes.borrow().get(*target).map(|n| &n.kind) {
            Some(Html5Kind::Element {
                template_contents: Some(contents),
                ..
            }) => *contents,
            _ => *target,
        }
    }

    fn is_mathml_annotation_xml_integration_point(&self, handle: &usize) -> bool {
        matches!(
            self.nodes.borrow().get(*handle).map(|n| &n.kind),
            Some(Html5Kind::Element {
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
        if let Some(Html5Node {
            kind: Html5Kind::Element { attributes, .. },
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

/// The namespace of a parsed name; `None` for no namespace.
fn namespace(name: &QualName) -> Option<String> {
    let ns: &str = &name.ns;
    (!ns.is_empty()).then(|| ns.to_owned())
}

/// `name` as a DOM node's names.
fn named(kind: Kind, name: &QualName) -> NodeData {
    let mut node = NodeData::new(kind, &name.local);
    if let Some(prefix) = &name.prefix {
        node.name = format!("{prefix}:{}", name.local);
        node.prefix = Some(prefix.to_string());
    }
    node.namespace = namespace(name);
    node
}

/// The tree of `Dom\HTMLDocument::createFromString($html)`.
pub(crate) fn parse(html: &str) -> Tree {
    let mut opts = ParseOpts::default();
    opts.tree_builder.scripting_enabled = false;
    let nodes = parse_document(Sink::new(), opts).one(StrTendril::from(html));
    let mut tree = Tree::with_document(Flavor::Modern);
    tree.html = true;
    tree.uri = Some("about:blank".to_owned());
    tree.encoding = Some("UTF-8".to_owned());
    let Some(document) = tree.document else {
        return tree;
    };
    let mut stack: Vec<(usize, usize)> = nodes.first().map_or_else(Vec::new, |d| {
        d.children.iter().rev().map(|c| (*c, document)).collect()
    });
    while let Some((source, parent)) = stack.pop() {
        let Some(node) = nodes.get(source) else {
            continue;
        };
        let data = match &node.kind {
            Html5Kind::Document | Html5Kind::Fragment => continue,
            Html5Kind::Doctype {
                name,
                public_id,
                system_id,
            } => NodeData::new(
                Kind::DocumentType {
                    public_id: public_id.clone(),
                    system_id: system_id.clone(),
                },
                name,
            ),
            Html5Kind::Text(text) => NodeData::new(Kind::Text, "#text").with_data(text),
            Html5Kind::Comment(text) => NodeData::new(Kind::Comment, "#comment").with_data(text),
            Html5Kind::ProcessingInstruction(target, data) => {
                NodeData::new(Kind::ProcessingInstruction, target).with_data(data)
            }
            Html5Kind::Element { name, .. } => named(
                Kind::Element {
                    attributes: Vec::new(),
                },
                name,
            ),
        };
        let id = tree.push(data);
        tree.append(parent, id);
        if let Html5Kind::Element {
            attributes,
            template_contents,
            ..
        } = &node.kind
        {
            for (name, value) in attributes {
                let attr = tree.push(named(Kind::Attr, name).with_data(value));
                tree.add_attribute(id, attr);
            }
            let contents = template_contents
                .and_then(|c| nodes.get(c))
                .map_or(&[][..], |c| c.children.as_slice());
            for child in node.children.iter().chain(contents).rev() {
                stack.push((*child, id));
            }
        }
    }
    tree
}
