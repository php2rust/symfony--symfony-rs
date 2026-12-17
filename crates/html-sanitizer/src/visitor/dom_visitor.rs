//! Port of Symfony\Component\HtmlSanitizer\Visitor\DomVisitor.php: walks
//! the parsed DOM and builds the sanitized tree from the elements
//! configuration.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/html-sanitizer Visitor/DomVisitor.php

use std::sync::Arc;

use indexmap::{IndexMap, IndexSet};
use symfony_php_html5::{NodeKind as DomKind, qualified};

use crate::html_sanitizer_config::{HtmlSanitizerAction, HtmlSanitizerConfig};
use crate::parser::ParsedNode;
use crate::text_sanitizer::string_sanitizer::html_lower;
use crate::visitor::attribute_sanitizer::AttributeSanitizer;
use crate::visitor::node::{NodeKind, Tree};

/// An element's configuration: its allowed attributes, or a block or drop
/// action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ElementConfig {
    Allow(IndexSet<String>),
    Action(HtmlSanitizerAction),
}

type SanitizerMap = IndexMap<String, IndexMap<String, Vec<Arc<dyn AttributeSanitizer>>>>;

/// `DomVisitor`.
#[derive(Debug, Clone)]
pub struct DomVisitor {
    config: HtmlSanitizerConfig,
    elements_config: IndexMap<String, ElementConfig>,
    attribute_sanitizers: SanitizerMap,
}

impl DomVisitor {
    pub fn new(
        config: HtmlSanitizerConfig,
        elements_config: IndexMap<String, ElementConfig>,
    ) -> Self {
        let mut attribute_sanitizers = SanitizerMap::new();
        let all = || vec!["*".to_owned()];
        for sanitizer in config.get_attribute_sanitizers() {
            for element in sanitizer.supported_elements().unwrap_or_else(all) {
                for attribute in sanitizer.supported_attributes().unwrap_or_else(all) {
                    attribute_sanitizers
                        .entry(element.clone())
                        .or_default()
                        .entry(attribute)
                        .or_default()
                        .push(Arc::clone(sanitizer));
                }
            }
        }
        Self {
            config,
            elements_config,
            attribute_sanitizers,
        }
    }

    /// `visit()`: the sanitized tree of the node's children.
    pub fn visit(&self, dom: &ParsedNode) -> Tree {
        let mut tree = Tree::new();
        // (DOM node, sanitized parent) pairs, next in document order last.
        let mut stack: Vec<(usize, usize)> = dom
            .tree
            .children(dom.id)
            .into_iter()
            .rev()
            .map(|c| (c, 0))
            .collect();
        while let Some((id, parent)) = stack.pop() {
            let Some(node) = dom.tree.node(id) else {
                continue;
            };
            match &node.kind {
                DomKind::Text(text) => {
                    tree.add_child(parent, NodeKind::Text(text.clone()));
                }
                DomKind::Element {
                    name, attributes, ..
                } => {
                    let name = html_lower(&qualified(name));
                    let attributes: Vec<(String, &str)> = attributes
                        .iter()
                        .map(|(n, v)| (qualified(n), v.as_str()))
                        .collect();
                    if let Some(entered) = self.enter_node(&name, &attributes, &mut tree, parent) {
                        stack.extend(
                            dom.tree
                                .children(id)
                                .into_iter()
                                .rev()
                                .map(|c| (c, entered)),
                        );
                    }
                }
                // Comments are read differently by browsers; processing
                // instructions are comments.
                _ => {}
            }
        }
        tree
    }

    /// `enterNode()`: the sanitized node to add the children to, or
    /// `None` when the element is dropped.
    fn enter_node(
        &self,
        name: &str,
        dom_attributes: &[(String, &str)],
        tree: &mut Tree,
        parent: usize,
    ) -> Option<usize> {
        let empty = IndexSet::new();
        let (action, allowed) = match self.elements_config.get(name) {
            None => (self.config.get_default_action(), &empty),
            Some(ElementConfig::Allow(allowed)) => (HtmlSanitizerAction::Allow, allowed),
            Some(ElementConfig::Action(action)) => (*action, &empty),
        };
        match action {
            HtmlSanitizerAction::Drop => None,
            HtmlSanitizerAction::Block => Some(tree.add_child(parent, NodeKind::Blocked)),
            HtmlSanitizerAction::Allow => {
                let node = tree.add_child(
                    parent,
                    NodeKind::Element {
                        tag_name: name.to_owned(),
                        attributes: IndexMap::new(),
                    },
                );
                self.set_attributes(name, dom_attributes, tree, node, allowed);
                if let Some(forced) = self.config.get_forced_attributes().get(name) {
                    for (attribute, value) in forced {
                        tree.set_attribute(node, attribute, Some(value.clone()), true);
                    }
                }
                Some(node)
            }
        }
    }

    /// `setAttributes()`.
    fn set_attributes(
        &self,
        element: &str,
        dom_attributes: &[(String, &str)],
        tree: &mut Tree,
        node: usize,
        allowed: &IndexSet<String>,
    ) {
        'attributes: for (name, value) in dom_attributes {
            let name = html_lower(name);
            if !allowed.contains(&name) {
                continue;
            }
            let mut value = (*value).to_owned();
            let lookup = |e: &str, a: &str| {
                self.attribute_sanitizers
                    .get(e)
                    .and_then(|m| m.get(a))
                    .into_iter()
                    .flatten()
            };
            let sanitizers = lookup(element, &name)
                .chain(lookup("*", &name))
                .chain(lookup(element, "*"))
                .chain(lookup("*", "*"));
            for sanitizer in sanitizers {
                match sanitizer.sanitize_attribute(element, &name, &value, &self.config) {
                    Some(sanitized) => value = sanitized,
                    None => continue 'attributes,
                }
            }
            tree.set_attribute(node, &name, Some(value), false);
        }
    }
}
