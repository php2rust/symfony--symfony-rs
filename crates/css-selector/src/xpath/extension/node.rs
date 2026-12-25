//! Port of Symfony\Component\CssSelector\XPath\Extension\NodeExtension.php.
//! The flags are shared with the registered translators, so setting one
//! after registration (as `HtmlExtension` does) takes effect, as upstream's
//! `$this` closures see it.
//!
//! Upstream: symfony/css-selector XPath/Extension/NodeExtension.php

use std::any::Any;
use std::cell::Cell;
#[expect(
    clippy::disallowed_types,
    reason = "translators share their extension, as PHP's [$this, 'method'] callables do"
)]
use std::rc::Rc;

use super::{ExtensionInterface, NodeTranslator, entry, positions_to_siblings, with_condition};
use crate::exception::Exception;
use crate::node::{
    AttributeNode, ClassNode, CombinedSelectorNode, ElementNode, FunctionNode, HashNode,
    MatchingNode, NegationNode, Node, PseudoNode, RelationNode, SelectorNode,
    SpecificityAdjustmentNode,
};
use crate::php::{cat, strtolower, substr, truthy};
use crate::xpath::{Translator, XPathExpr};

#[derive(Debug, Clone, Default)]
#[expect(
    clippy::disallowed_types,
    reason = "translators share their extension, as PHP's [$this, 'method'] callables do"
)]
pub struct NodeExtension {
    flags: Rc<Cell<u32>>,
}

/// `~^[a-zA-Z_][a-zA-Z0-9_.-]*$~`.
fn is_safe_name(name: &[u8]) -> bool {
    match name.split_first() {
        Some((first, rest)) => {
            (first.is_ascii_alphabetic() || *first == b'_')
                && rest
                    .iter()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
        }
        None => false,
    }
}

impl NodeExtension {
    pub const ELEMENT_NAME_IN_LOWER_CASE: u32 = 1;
    pub const ATTRIBUTE_NAME_IN_LOWER_CASE: u32 = 2;
    pub const ATTRIBUTE_VALUE_IN_LOWER_CASE: u32 = 4;

    #[expect(
        clippy::disallowed_types,
        reason = "translators share their extension, as PHP's [$this, 'method'] callables do"
    )]
    pub fn new(flags: u32) -> Self {
        Self {
            flags: Rc::new(Cell::new(flags)),
        }
    }

    pub fn set_flag(&self, flag: u32, on: bool) -> &Self {
        if on && !self.has_flag(flag) {
            self.flags.set(self.flags.get().wrapping_add(flag));
        }
        if !on && self.has_flag(flag) {
            self.flags.set(self.flags.get().wrapping_sub(flag));
        }
        self
    }

    pub fn has_flag(&self, flag: u32) -> bool {
        self.flags.get() & flag != 0
    }

    #[expect(
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn translate_selector(
        &self,
        node: &SelectorNode,
        translator: &Translator,
    ) -> Result<XPathExpr, Exception> {
        translator.node_to_xpath(node.get_tree())
    }

    #[expect(
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn translate_combined_selector(
        &self,
        node: &CombinedSelectorNode,
        translator: &Translator,
    ) -> Result<XPathExpr, Exception> {
        translator.add_combination(
            node.get_combinator(),
            node.get_selector(),
            node.get_sub_selector(),
        )
    }

    #[expect(
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn translate_negation(
        &self,
        node: &NegationNode,
        translator: &Translator,
    ) -> Result<XPathExpr, Exception> {
        let xpath = translator.node_to_xpath(node.get_selector())?;
        let sub_selector = node.get_sub_selector();
        let element = of_type_element(sub_selector, element_node(node.get_selector()));
        let condition = element_condition(sub_selector, translator, element)?;
        if !condition.is_empty() {
            let condition = cat(&[b"not(", &condition, b")"]);
            return Ok(with_condition(xpath, &condition));
        }
        Ok(with_condition(xpath, b"0"))
    }

    /// `:is()` and `:where()`.
    #[expect(clippy::unused_self, reason = "a method, as upstream's NodeExtension")]
    fn translate_matching_or_specificity_adjustment(
        &self,
        selector: &Node,
        arguments: &[Node],
        translator: &Translator,
    ) -> Result<XPathExpr, Exception> {
        let mut xpath = translator.node_to_xpath(selector)?;
        let element = element_node(selector);
        let mut conditions = Vec::new();
        for argument in arguments {
            let condition = selector_condition(argument, translator, element)?;
            if condition.is_empty() {
                return Ok(xpath);
            }
            conditions.push(condition);
        }
        xpath.and(&match conditions.as_slice() {
            [] => b"0".to_vec(),
            [condition] => condition.clone(),
            conditions => cat(&[b"(", &conditions.join(&b") or ("[..]), b")"]),
        });
        Ok(xpath)
    }

    #[expect(
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn translate_function(
        &self,
        node: &FunctionNode,
        translator: &Translator,
    ) -> Result<XPathExpr, Exception> {
        let xpath = translator.node_to_xpath(node.get_selector())?;
        translator.add_function(xpath, node)
    }

    #[expect(
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn translate_pseudo(
        &self,
        node: &PseudoNode,
        translator: &Translator,
    ) -> Result<XPathExpr, Exception> {
        let xpath = translator.node_to_xpath(node.get_selector())?;
        translator.add_pseudo_class(xpath, node.get_identifier())
    }

    pub fn translate_attribute(
        &self,
        node: &AttributeNode,
        translator: &Translator,
    ) -> Result<XPathExpr, Exception> {
        let mut name = node.get_attribute().to_vec();
        let mut safe = is_safe_name(&name);
        if self.has_flag(Self::ATTRIBUTE_NAME_IN_LOWER_CASE) {
            name = strtolower(&name);
        }
        if let Some(namespace) = node.get_namespace().filter(|ns| truthy(ns)) {
            name = cat(&[namespace, b":", &name]);
            safe = safe && is_safe_name(namespace);
        }
        let attribute = if safe {
            cat(&[b"@", &name])
        } else {
            cat(&[
                b"attribute::*[name() = ",
                &Translator::get_xpath_literal(&name),
                b"]",
            ])
        };
        let mut value = node.get_value().map(<[u8]>::to_vec);
        let xpath = translator.node_to_xpath(node.get_selector())?;
        if self.has_flag(Self::ATTRIBUTE_VALUE_IN_LOWER_CASE) {
            // strtolower(null) is "" (with a deprecation notice).
            value = Some(strtolower(value.as_deref().unwrap_or_default()));
        }
        translator.add_attribute_matching(xpath, node.get_operator(), &attribute, value.as_deref())
    }

    #[expect(
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn translate_class(
        &self,
        node: &ClassNode,
        translator: &Translator,
    ) -> Result<XPathExpr, Exception> {
        let xpath = translator.node_to_xpath(node.get_selector())?;
        translator.add_attribute_matching(xpath, b"~=", b"@class", Some(node.get_name()))
    }

    #[expect(
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn translate_hash(
        &self,
        node: &HashNode,
        translator: &Translator,
    ) -> Result<XPathExpr, Exception> {
        let xpath = translator.node_to_xpath(node.get_selector())?;
        translator.add_attribute_matching(xpath, b"=", b"@id", Some(node.get_id()))
    }

    pub fn translate_element(&self, node: &ElementNode) -> XPathExpr {
        let mut element = node.get_element().map(<[u8]>::to_vec);
        if let Some(e) = &element
            && truthy(e)
            && self.has_flag(Self::ELEMENT_NAME_IN_LOWER_CASE)
        {
            element = Some(strtolower(e));
        }
        let (mut element, mut safe) = match element {
            Some(e) if truthy(&e) => {
                let safe = is_safe_name(&e);
                (e, safe)
            }
            _ => (b"*".to_vec(), true),
        };
        if let Some(namespace) = node.get_namespace().filter(|ns| truthy(ns)) {
            element = cat(&[namespace, b":", &element]);
            safe = safe && is_safe_name(namespace);
        }
        if !safe && element != b"*" {
            let test = cat(&[b"name() = ", &Translator::get_xpath_literal(&element)]);
            return XPathExpr::new(b"", b"*", &test, false);
        }
        XPathExpr::new(b"", &element, b"", false)
    }

    #[expect(
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn translate_relation(
        &self,
        node: &RelationNode,
        translator: &Translator,
    ) -> Result<XPathExpr, Exception> {
        let arguments = node.get_arguments();
        if let [(combinator, sub_selector)] = arguments {
            return translator.add_relative_combination(
                combinator,
                node.get_selector(),
                sub_selector,
            );
        }
        let mut conditions = Vec::new();
        let any_element = Node::Element(ElementNode::default());
        for (combinator, sub_selector) in arguments {
            let relative = translator
                .add_relative_combination(combinator, &any_element, sub_selector)?
                .to_php_string();
            // substr($relativeXpath, 2, -1)
            conditions.push(substr(&relative, 2, relative.len().saturating_sub(3)).to_vec());
        }
        let mut xpath = translator.node_to_xpath(node.get_selector())?;
        xpath.and(&cat(&[b"(", &conditions.join(&b") or ("[..]), b")"]));
        Ok(xpath)
    }
}

/// The selector a compound selector's part applies to.
fn inner_selector(node: &Node) -> Option<&Node> {
    Some(match node {
        Node::Function(n) => n.get_selector(),
        Node::Pseudo(n) => n.get_selector(),
        Node::Class(n) => n.get_selector(),
        Node::Hash(n) => n.get_selector(),
        Node::Attribute(n) => n.get_selector(),
        Node::Negation(n) => n.get_selector(),
        Node::Matching(n) => &n.selector,
        Node::SpecificityAdjustment(n) => &n.selector,
        Node::Relation(n) => n.get_selector(),
        _ => return None,
    })
}

/// `hasUntypedOfType()`: a `*-of-type` pseudo-class on an element without
/// a type.
fn has_untyped_of_type(node: &Node) -> bool {
    let mut of_type = false;
    let mut node = node;
    while let Some(inner) = inner_selector(node) {
        of_type = of_type
            || match node {
                Node::Function(n) => n.get_name().ends_with(b"-of-type"),
                Node::Pseudo(n) => n.get_identifier().ends_with(b"-of-type"),
                Node::Negation(n) => has_untyped_of_type(n.get_sub_selector()),
                Node::Matching(MatchingNode { arguments, .. })
                | Node::SpecificityAdjustment(SpecificityAdjustmentNode { arguments, .. }) => {
                    arguments.iter().any(|argument| {
                        let mut argument = match argument {
                            Node::Selector(selector) => selector.get_tree(),
                            argument => argument,
                        };
                        // only the subject of the selector is the element
                        while let Node::CombinedSelector(combined) = argument {
                            argument = combined.get_sub_selector();
                        }
                        has_untyped_of_type(argument)
                    })
                }
                _ => false,
            };
        node = inner;
    }
    of_type
        && matches!(node, Node::Element(e) if e.get_element().is_none() && e.get_namespace().is_none())
}

/// `getElementNode()`. The parser allows 512 parts, so no result is kept.
fn element_node(node: &Node) -> Option<&ElementNode> {
    let mut node = node;
    while let Some(inner) = inner_selector(node) {
        node = inner;
    }
    match node {
        Node::Element(element) => Some(element),
        _ => None,
    }
}

/// `withElement()`: `node` with `element` as its element.
fn with_element(node: &Node, element: &ElementNode) -> Node {
    let Some(inner) = inner_selector(node) else {
        return element.clone().into();
    };
    let inner = with_element(inner, element);
    match node {
        Node::Function(n) => {
            FunctionNode::new(inner, n.get_name(), n.get_arguments().to_vec()).into()
        }
        Node::Pseudo(n) => PseudoNode::new(inner, n.get_identifier()).into(),
        Node::Class(n) => ClassNode::new(inner, n.get_name()).into(),
        Node::Hash(n) => HashNode::new(inner, n.get_id()).into(),
        Node::Attribute(n) => AttributeNode::new(
            inner,
            n.get_namespace(),
            n.get_attribute(),
            n.get_operator(),
            n.get_value(),
        )
        .into(),
        Node::Negation(n) => NegationNode::new(inner, n.get_sub_selector().clone()).into(),
        Node::Matching(n) => MatchingNode::new(inner, n.arguments.clone()).into(),
        Node::SpecificityAdjustment(n) => {
            SpecificityAdjustmentNode::new(inner, n.arguments.clone()).into()
        }
        Node::Relation(n) => RelationNode::new(inner, n.get_arguments().to_vec()).into(),
        _ => inner,
    }
}

/// `element` when it has a type that `node` needs: without a type,
/// `*-of-type` pseudo-classes refer to the siblings that have the type of
/// the element.
fn of_type_element<'a>(node: &Node, element: Option<&'a ElementNode>) -> Option<&'a ElementNode> {
    element.filter(|element| element.get_element().is_some() && has_untyped_of_type(node))
}

/// The condition of `node` on the element itself; `element` is what
/// [`of_type_element`] gives.
fn element_condition(
    node: &Node,
    translator: &Translator,
    element: Option<&ElementNode>,
) -> Result<Vec<u8>, Exception> {
    let xpath = match element {
        Some(element) => translator.node_to_xpath(&with_element(node, element))?,
        None => translator.node_to_xpath(node)?,
    };
    // position() and last() are relative to the step of the inner selector, which is not the step of the element
    let mut xpath = positions_to_siblings(xpath);
    if element.is_some() {
        // the type is already tested on the element
        return Ok(xpath.get_condition());
    }
    Ok(xpath.add_name_test().get_condition())
}

/// `selectorCondition()`: the condition an element meets when the selector
/// matches it, empty when it always does.
fn selector_condition(
    node: &Node,
    translator: &Translator,
    element: Option<&ElementNode>,
) -> Result<Vec<u8>, Exception> {
    let node = match node {
        Node::Selector(selector) => selector.get_tree(),
        node => node,
    };
    if let Node::CombinedSelector(combined) = node {
        return combined_selector_condition(combined, translator, element);
    }
    element_condition(node, translator, of_type_element(node, element))
}

/// `combinedSelectorCondition()`: the nested conditions of the steps, from
/// the outside in, so that long chains of combinators take linear time.
fn combined_selector_condition(
    node: &CombinedSelectorNode,
    translator: &Translator,
    element: Option<&ElementNode>,
) -> Result<Vec<u8>, Exception> {
    let mut steps = vec![node];
    let mut first = node.get_selector();
    while let Node::CombinedSelector(step) = first {
        steps.push(step);
        first = step.get_selector();
    }

    let innermost = selector_condition(first, translator, None)?;
    let mut conditions = Vec::with_capacity(steps.len());
    for (i, step) in steps.iter().enumerate().rev() {
        let element = element.filter(|_| i == 0);
        conditions.push(selector_condition(
            step.get_sub_selector(),
            translator,
            element,
        )?);
    }
    conditions.reverse();

    let mut opening = Vec::new();
    let mut closing = Vec::new();
    for (i, (step, condition)) in steps.iter().zip(conditions).enumerate() {
        let predicate = i + 1 < steps.len() || !innermost.is_empty();

        // a predicate on a sibling axis is evaluated on every sibling unless [1] is the last one
        let (open, close): (&[u8], &[u8]) = match (step.get_combinator(), predicate) {
            (b">", true) => (b"parent::*[", b"]"),
            (b">", false) => (b"parent::*", b""),
            (b" ", true) => (b"ancestor::*[", b"]"),
            (b" ", false) => (b"ancestor::*", b""),
            (b"+", true) => (b"preceding-sibling::*[1]/self::*[", b"]"),
            (b"~", true) => (b"preceding-sibling::*[", b"][1]"),
            (b"+" | b"~", false) => (b"preceding-sibling::*[1]", b""),
            (combinator, _) => {
                return Err(Exception::expression(cat(&[
                    b"Combiner \"",
                    combinator,
                    b"\" not supported.",
                ])));
            }
        };

        if condition.is_empty() {
            opening.extend_from_slice(open);
            closing.push(close.to_vec());
        } else {
            opening.extend(cat(&[b"(", &condition, b") and (", open]));
            closing.push(cat(&[close, b")"]));
        }
    }
    closing.reverse();

    Ok(cat(&[&opening, &innermost, &closing.concat()]))
}

/// The node translator for `variant`, given the node its name selects.
macro_rules! node_translator {
    ($ext:expr, $variant:ident, $method:ident) => {{
        let ext = $ext.clone();
        let translate: NodeTranslator =
            Rc::new(move |node: &Node, translator: &Translator| match node {
                Node::$variant(n) => ext.$method(n, translator),
                other => Err(Exception::expression(format!(
                    "Node \"{}\" not supported.",
                    other.get_node_name()
                ))),
            });
        entry(stringify!($variant), translate)
    }};
}

impl ExtensionInterface for NodeExtension {
    #[expect(
        clippy::disallowed_types,
        reason = "translators share their extension, as PHP's [$this, 'method'] callables do"
    )]
    fn get_node_translators(&self) -> Vec<(Vec<u8>, NodeTranslator)> {
        let matching = {
            let ext = self.clone();
            let translate: NodeTranslator =
                Rc::new(move |node: &Node, translator: &Translator| match node {
                    Node::Matching(n) => ext.translate_matching_or_specificity_adjustment(
                        &n.selector,
                        &n.arguments,
                        translator,
                    ),
                    Node::SpecificityAdjustment(n) => ext
                        .translate_matching_or_specificity_adjustment(
                            &n.selector,
                            &n.arguments,
                            translator,
                        ),
                    other => Err(Exception::expression(format!(
                        "Node \"{}\" not supported.",
                        other.get_node_name()
                    ))),
                });
            translate
        };
        let element = {
            let ext = self.clone();
            let translate: NodeTranslator =
                Rc::new(move |node: &Node, _: &Translator| match node {
                    Node::Element(n) => Ok(ext.translate_element(n)),
                    other => Err(Exception::expression(format!(
                        "Node \"{}\" not supported.",
                        other.get_node_name()
                    ))),
                });
            translate
        };
        vec![
            node_translator!(self, Selector, translate_selector),
            node_translator!(self, CombinedSelector, translate_combined_selector),
            node_translator!(self, Negation, translate_negation),
            entry("Matching", matching.clone()),
            entry("SpecificityAdjustment", matching),
            node_translator!(self, Function, translate_function),
            node_translator!(self, Pseudo, translate_pseudo),
            node_translator!(self, Attribute, translate_attribute),
            node_translator!(self, Class, translate_class),
            node_translator!(self, Hash, translate_hash),
            entry("Element", element),
            node_translator!(self, Relation, translate_relation),
        ]
    }

    fn get_name(&self) -> String {
        "node".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
