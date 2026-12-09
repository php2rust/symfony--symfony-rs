//! `Dom\HTMLDocument::createFromString($html, Dom\HTML_NO_DEFAULT_NS)`
//! and Crawler's `copyFromHtml5ToDom()`: the HTML5 parse (WHATWG tree
//! construction, by html5ever, as PHP 8.4's lexbor does it) of a decoded
//! string, copied into a `DOMDocument` from its document element down.
//!
//! The copy keeps what `copyFromHtml5ToDom()` keeps: elements whose tag
//! name `createElement()` accepts, the attributes `setAttribute()`
//! accepts, text, comments, CDATA sections and processing instructions,
//! and a template's contents as its children (lexbor keeps them there).
//! The doctype and the nodes outside the document element are left out.
//! Scripting is off, as in PHP (`<noscript>` content is parsed). Elements and attributes are in no namespace,
//! as `HTML_NO_DEFAULT_NS` leaves HTML ones; foreign ones keep their
//! adjusted names (`foreignObject`, `xlink:href`).
//!
//! Upstream: none

use std::borrow::Cow;
use std::cell::RefCell;

use html5ever::interface::{ElemName, ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::tendril::{StrTendril, TendrilSink};
use html5ever::{Attribute, LocalName, Namespace, ParseOpts, QualName, parse_document};
use php2rust_dom_html::{Attribute as DomAttribute, Document, Kind};

/// A node of the parse tree.
#[derive(Debug)]
enum Html5Kind {
    Document,
    Fragment,
    Doctype,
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
        _name: StrTendril,
        _public: StrTendril,
        _system: StrTendril,
    ) {
        let doctype = self.push(Html5Kind::Doctype);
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

/// `$name` as `prefix:local` or `local`.
fn qualified(name: &QualName) -> String {
    match &name.prefix {
        Some(prefix) => format!("{prefix}:{}", name.local),
        None => name.local.to_string(),
    }
}

/// Whether `createElement()` and `setAttribute()` accept a name: XML's
/// `Name` production.
pub fn is_xml_name(name: &str) -> bool {
    let start = |c: char| {
        c == ':'
            || c == '_'
            || c.is_ascii_alphabetic()
            || matches!(c,
                '\u{C0}'..='\u{D6}' | '\u{D8}'..='\u{F6}' | '\u{F8}'..='\u{2FF}'
                | '\u{370}'..='\u{37D}' | '\u{37F}'..='\u{1FFF}' | '\u{200C}'..='\u{200D}'
                | '\u{2070}'..='\u{218F}' | '\u{2C00}'..='\u{2FEF}' | '\u{3001}'..='\u{D7FF}'
                | '\u{F900}'..='\u{FDCF}' | '\u{FDF0}'..='\u{FFFD}' | '\u{10000}'..='\u{EFFFF}')
    };
    let rest = |c: char| {
        start(c)
            || c == '-'
            || c == '.'
            || c.is_ascii_digit()
            || c == '\u{B7}'
            || matches!(c, '\u{300}'..='\u{36F}' | '\u{203F}'..='\u{2040}')
    };
    let mut chars = name.chars();
    chars.next().is_some_and(start) && chars.all(rest)
}

/// The `DOMDocument` that `Crawler::parseHtml5()` builds from decoded
/// HTML.
pub fn parse(html: &str) -> Document {
    let mut opts = ParseOpts::default();
    opts.tree_builder.scripting_enabled = false;
    let nodes = parse_document(Sink::new(), opts).one(StrTendril::from(html));
    let mut target = Document::new();
    let root = nodes.first().and_then(|d| {
        d.children.iter().copied().find(|c| {
            matches!(
                nodes.get(*c).map(|n| &n.kind),
                Some(Html5Kind::Element { .. })
            )
        })
    });
    let mut stack: Vec<(Vec<usize>, usize)> = vec![(root.into_iter().collect(), 0)];
    while let Some((children, parent)) = stack.pop() {
        for source in children {
            let Some(node) = nodes.get(source) else {
                continue;
            };
            let kind = match &node.kind {
                Html5Kind::Text(t) => {
                    target.append_text(parent, t);
                    continue;
                }
                Html5Kind::Comment(c) => Kind::Comment(c.clone()),
                Html5Kind::ProcessingInstruction(t, d) => Kind::ProcessingInstruction {
                    target: t.clone(),
                    data: Some(d.clone()),
                },
                Html5Kind::Element {
                    name, attributes, ..
                } => {
                    let tag = qualified(name);
                    if !is_xml_name(&tag) {
                        continue;
                    }
                    let mut kept: Vec<DomAttribute> = Vec::new();
                    for (n, v) in attributes {
                        let n = qualified(n);
                        if !is_xml_name(&n) {
                            continue;
                        }
                        if let Some(existing) = kept.iter_mut().find(|a| a.name == n) {
                            existing.value = Some(v.clone().into_bytes());
                        } else {
                            kept.push(DomAttribute {
                                name: n,
                                value: Some(v.clone().into_bytes()),
                            });
                        }
                    }
                    let element = target.create(Kind::Element {
                        name: tag,
                        attributes: kept,
                    });
                    target.append(parent, element);
                    let mut children = node.children.clone();
                    if let Html5Kind::Element {
                        template_contents: Some(contents),
                        ..
                    } = &node.kind
                    {
                        children.extend(
                            nodes
                                .get(*contents)
                                .map_or_else(Vec::new, |c| c.children.clone()),
                        );
                    }
                    stack.push((children, element));
                    continue;
                }
                _ => continue,
            };
            let id = target.create(kind);
            target.append(parent, id);
        }
    }
    target
}
