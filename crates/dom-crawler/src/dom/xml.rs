//! XML documents in the tree of `php2rust-dom-html`: the copy of what
//! `DOMDocument::loadXML()` parses (by `php2rust-dom`), and the view XPath
//! reads it through, with each element and attribute in the namespace
//! its prefix is bound to.
//!
//! The copy keeps namespace declarations as `xmlns` and `xmlns:*`
//! attributes before the element's own attributes, as libxml writes
//! them. `php2rust-dom` answers only which namespace a prefix is bound to
//! where, so the copy declares, on each element, the prefixes used
//! anywhere in the document (and the default namespace) whose binding
//! differs from the parent's: a declaration of a prefix that no element
//! or attribute uses is not kept.
//!
//! Upstream: none

use std::collections::HashMap;

use php_dom_xpath::{AttributeNode, NodeType, QName, Tree, XNode};
use php2rs_compatibility_tools::dom::NodeType as XmlType;
use php2rs_compatibility_tools::dom_html::{Attribute, Document, Kind, NodeId};

pub(super) const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";

/// Whether an attribute name is a namespace declaration.
pub fn is_declaration(name: &str) -> bool {
    name == "xmlns" || name.starts_with("xmlns:")
}

/// The copy of a parsed XML document.
#[must_use]
pub fn copy(source: &php2rs_compatibility_tools::dom::Document) -> Document {
    let root = source.root();
    let mut prefixes: Vec<Option<String>> = vec![None];
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if source.node_type(n) == XmlType::Element {
            let used = std::iter::once(source.prefix(n))
                .chain(source.attributes(n).iter().map(|a| a.prefix.as_deref()));
            for prefix in used.flatten() {
                if prefix != "xml" && !prefixes.iter().any(|p| p.as_deref() == Some(prefix)) {
                    prefixes.push(Some(prefix.to_owned()));
                }
            }
        }
        stack.extend(source.children(n).iter().rev());
    }

    let mut target = Document::new();
    let mut stack: Vec<(php2rs_compatibility_tools::dom::NodeId, NodeId)> = source
        .children(root)
        .iter()
        .rev()
        .map(|&c| (c, 0))
        .collect();
    while let Some((n, parent)) = stack.pop() {
        let kind = match source.node_type(n) {
            XmlType::Element => {
                let source_parent = source
                    .parent(n)
                    .filter(|&p| source.node_type(p) == XmlType::Element);
                let mut attributes = Vec::new();
                for prefix in &prefixes {
                    let here = source.lookup_namespace_uri(n, prefix.as_deref());
                    let above = source_parent
                        .and_then(|p| source.lookup_namespace_uri(p, prefix.as_deref()));
                    if here != above {
                        attributes.push(Attribute {
                            name: prefix
                                .as_ref()
                                .map_or_else(|| "xmlns".to_owned(), |p| format!("xmlns:{p}")),
                            value: Some(here.unwrap_or_default().as_bytes().to_vec()),
                        });
                    }
                }
                attributes.extend(source.attributes(n).iter().map(|a| Attribute {
                    name: a.name.clone(),
                    value: Some(a.value.as_bytes().to_vec()),
                }));
                Kind::Element {
                    name: source.node_name(n).to_owned(),
                    attributes,
                }
            }
            XmlType::Text | XmlType::EntityReference => {
                let text = if source.node_type(n) == XmlType::Text {
                    source.node_value(n).unwrap_or_default().to_owned()
                } else {
                    source.text_content(n)
                };
                target.append_text(parent, &text);
                continue;
            }
            XmlType::CData => Kind::Cdata(source.node_value(n).unwrap_or_default().to_owned()),
            XmlType::Comment => Kind::Comment(source.node_value(n).unwrap_or_default().to_owned()),
            XmlType::ProcessingInstruction => {
                let (target_name, data) = source.processing_instruction(n).unwrap_or_default();
                Kind::ProcessingInstruction {
                    target: target_name.to_owned(),
                    data: Some(data.to_owned()),
                }
            }
            XmlType::DocumentType => {
                let (name, public_id, system_id) = source.document_type(n).unwrap_or_default();
                let some = |s: &str| (!s.is_empty()).then(|| s.to_owned());
                Kind::DocumentType {
                    name: some(name),
                    public_id: some(public_id),
                    system_id: some(system_id),
                }
            }
            XmlType::Document => continue,
        };
        let id = target.create(kind);
        target.append(parent, id);
        stack.extend(source.children(n).iter().rev().map(|&c| (c, id)));
    }
    target
}

/// The namespaces that the prefixes used in a detached subtree were bound
/// to before, by the subtree's root (`""`: the default namespace).
pub type Detached = HashMap<NodeId, Vec<(String, String)>>;

/// The tree with namespaces, as XPath reads an XML document.
#[derive(Debug, Clone, Copy)]
pub struct Namespaced<'a>(pub &'a Document, pub &'a Detached);

impl Namespaced<'_> {
    /// The bindings outside `node` that the names in its subtree use: a
    /// node stays in its namespace when it is detached.
    #[must_use]
    pub fn used_bindings(self, node: NodeId) -> Vec<(String, String)> {
        let mut prefixes: Vec<&str> = Vec::new();
        let mut stack = vec![node];
        while let Some(n) = stack.pop() {
            if let Some(name) = self.0.name(n) {
                let prefix = |name: &'_ str| name.split_once(':').map_or(0, |(p, _)| p.len());
                let used = std::iter::once(&name[..prefix(name)]).chain(
                    self.0
                        .attributes(n)
                        .iter()
                        .filter(|a| !is_declaration(&a.name) && a.name.contains(':'))
                        .map(|a| &a.name[..prefix(&a.name)]),
                );
                for prefix in used {
                    if !prefixes.contains(&prefix) {
                        prefixes.push(prefix);
                    }
                }
            }
            stack.extend(self.0.children(n));
        }
        prefixes
            .into_iter()
            .filter_map(|prefix| {
                self.resolve(node, Some(prefix).filter(|p| !p.is_empty()))
                    .map(|uri| (prefix.to_owned(), uri))
            })
            .collect()
    }

    /// `$node->lookupNamespaceURI($prefix)`, for a prefix whose
    /// declaration is named `name`. The namespaces in scope of the
    /// ancestors are kept in `in_scope`, so that nodes that share
    /// ancestors take linear time.
    pub(super) fn lookup(
        self,
        node: XNode,
        (prefix, name): (&str, &str),
        in_scope: &mut HashMap<NodeId, Option<String>>,
    ) -> Option<String> {
        let declared = |n| {
            self.0
                .attribute(n, name)
                .map(|a| String::from_utf8_lossy(a.value()).into_owned())
                .filter(|uri| !uri.is_empty())
        };
        let mut at = match node {
            XNode::Node(n) => {
                if let Some(uri) = declared(n) {
                    return Some(uri);
                }
                self.0.parent(n)
            }
            XNode::Attribute(n, _) | XNode::Namespace(n, _) => Some(n),
        };
        let mut ancestors = Vec::new();
        let mut namespace = None;
        while let Some(n) = at
            && let Some(element) = self.0.name(n)
        {
            if let Some(known) = in_scope.get(&n) {
                namespace.clone_from(known);
                break;
            }
            ancestors.push(n);
            namespace = declared(n).or_else(|| {
                // the namespace of an ancestor, even if no element declares it anymore
                element
                    .split_once(':')
                    .filter(|(p, _)| *p == prefix)
                    .and_then(|_| self.resolve(n, Some(prefix)))
            });
            if namespace.is_some() {
                break;
            }
            at = self.0.parent(n);
        }
        for ancestor in ancestors {
            in_scope.insert(ancestor, namespace.clone());
        }
        namespace
    }

    /// The namespace `prefix` (`None`: the default namespace) is bound to
    /// at `node`.
    fn resolve(self, node: NodeId, prefix: Option<&str>) -> Option<String> {
        if prefix == Some("xml") {
            return Some(XML_NAMESPACE.to_owned());
        }
        let name = prefix.map_or_else(|| "xmlns".to_owned(), |p| format!("xmlns:{p}"));
        let mut at = Some(node);
        while let Some(n) = at {
            if let Some(a) = self.0.attribute(n, &name) {
                let uri = String::from_utf8_lossy(a.value()).into_owned();
                return (!uri.is_empty()).then_some(uri);
            }
            if let Some((_, uri)) = self.1.get(&n).and_then(|bindings| {
                bindings
                    .iter()
                    .find(|(p, _)| p == prefix.unwrap_or_default())
            }) {
                return Some(uri.clone());
            }
            at = self.0.parent(n);
        }
        None
    }

    /// A name in the namespace its prefix is bound to; an unbound prefix
    /// stays part of the local name.
    fn qname(self, node: NodeId, name: &str, default: bool) -> QName {
        if let Some((prefix, local)) = name.split_once(':')
            && let Some(namespace) = self.resolve(node, Some(prefix))
        {
            return QName {
                local: local.to_owned(),
                prefix: Some(prefix.to_owned()),
                namespace: Some(namespace),
            };
        }
        QName {
            local: name.to_owned(),
            prefix: None,
            namespace: if default && !name.contains(':') {
                self.resolve(node, None)
            } else {
                None
            },
        }
    }
}

impl Tree for Namespaced<'_> {
    fn root(&self) -> usize {
        0
    }

    fn node_type(&self, node: usize) -> NodeType {
        Tree::node_type(self.0, node)
    }

    fn parent(&self, node: usize) -> Option<usize> {
        self.0.parent(node)
    }

    fn children(&self, node: usize) -> &[usize] {
        self.0.children(node)
    }

    fn element_name(&self, node: usize) -> Option<QName> {
        self.0.name(node).map(|name| self.qname(node, name, true))
    }

    fn attributes(&self, node: usize) -> Vec<AttributeNode> {
        self.0
            .attributes(node)
            .iter()
            .filter(|a| !is_declaration(&a.name))
            .map(|a| AttributeNode {
                name: self.qname(node, &a.name, false),
                value: String::from_utf8_lossy(a.value()).into_owned(),
            })
            .collect()
    }

    /// `xml`, then the declarations in scope in the reverse of the order
    /// libxml's `xmlGetNsList()` gives them (the element's own, then its
    /// ancestors'), as libxml's namespace axis returns them.
    fn namespaces(&self, node: usize) -> Vec<(String, String)> {
        if self.0.name(node).is_none() {
            return Vec::new();
        }
        let mut seen: Vec<(String, String)> = Vec::new();
        let mut at = Some(node);
        while let Some(n) = at {
            for a in self.0.attributes(n) {
                let prefix = match a.name.as_str() {
                    "xmlns" => "",
                    name => match name.strip_prefix("xmlns:") {
                        Some(p) => p,
                        None => continue,
                    },
                };
                if seen.iter().any(|(p, _)| p == prefix) {
                    continue;
                }
                seen.push((
                    prefix.to_owned(),
                    String::from_utf8_lossy(a.value()).into_owned(),
                ));
            }
            at = self.0.parent(n);
        }
        let mut out = vec![("xml".to_owned(), XML_NAMESPACE.to_owned())];
        out.extend(seen.into_iter().rev().filter(|(_, uri)| !uri.is_empty()));
        out
    }

    fn character_data(&self, node: usize) -> String {
        Tree::character_data(self.0, node)
    }

    fn pi_target(&self, node: usize) -> String {
        Tree::pi_target(self.0, node)
    }
}
