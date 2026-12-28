//! Port of Symfony\Component\DomCrawler\Crawler.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Crawler.php
//!
//! PHP's union parameters (`\DOMNodeList|\DOMNode|array|string|null`) are
//! [`CrawlerInput`]; `\DOMNodeList` is a `Vec<DomNode>`. A crawler is
//! [`Clone`]: clones share the namespace cache, as sub-crawlers share
//! upstream's `\ArrayObject`.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use php_dom_xpath::XNode;
use php2rs_compatibility_tools::value::PhpArray;
use symfony_css_selector::CssSelectorConverter;

use crate::abstract_uri_element::UriElement;
use crate::dom::{DomDocument, DomNode, NodeType, XPathValue};
use crate::error::Error;
use crate::form::Form;
use crate::image::Image;
use crate::link::Link;
use crate::markup_declarations::has_markup_declarations;

/// What `Crawler::add()` takes.
#[derive(Debug, Clone)]
pub enum CrawlerInput {
    /// A `\DOMNode` (a `\DOMDocument` adds its document element).
    Node(DomNode),
    /// A `\DOMNodeList`, or an array of inputs.
    Nodes(Vec<Self>),
    /// HTML or XML content.
    Content(Vec<u8>),
}

impl From<DomNode> for CrawlerInput {
    fn from(node: DomNode) -> Self {
        Self::Node(node)
    }
}

impl From<&DomNode> for CrawlerInput {
    fn from(node: &DomNode) -> Self {
        Self::Node(node.clone())
    }
}

impl From<DomDocument> for CrawlerInput {
    fn from(document: DomDocument) -> Self {
        Self::Node(document.node())
    }
}

impl From<Vec<DomNode>> for CrawlerInput {
    fn from(nodes: Vec<DomNode>) -> Self {
        Self::Nodes(nodes.into_iter().map(Self::Node).collect())
    }
}

impl From<&str> for CrawlerInput {
    fn from(content: &str) -> Self {
        Self::Content(content.as_bytes().to_vec())
    }
}

impl From<String> for CrawlerInput {
    fn from(content: String) -> Self {
        Self::Content(content.into_bytes())
    }
}

impl From<&[u8]> for CrawlerInput {
    fn from(content: &[u8]) -> Self {
        Self::Content(content.to_vec())
    }
}

/// What `Crawler::extract()` gives for a node: one value when one
/// attribute was asked for, else one per attribute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Extracted {
    One(String),
    Many(Vec<String>),
}

/// What `Crawler::evaluate()` returns.
#[derive(Debug, Clone)]
pub enum Evaluation {
    /// The expression gave node sets: their nodes.
    Crawler(Crawler),
    /// One value per node (`false` for an invalid expression, as PHP's
    /// `evaluate()` returns it).
    Values(Vec<XPathValue>),
}

/// `Crawler`: eases navigation of a list of `\DOMNode` objects.
#[derive(Debug, Clone)]
pub struct Crawler {
    default_namespace_prefix: String,
    namespaces: Vec<(String, String)>,
    cached_namespaces: Arc<Mutex<HashMap<String, Option<String>>>>,
    base_href: Option<String>,
    document: Option<DomDocument>,
    nodes: Vec<DomNode>,
    node_ids: HashSet<XNode>,
    is_html: bool,
    uri: Option<String>,
}

impl Default for Crawler {
    fn default() -> Self {
        Self::empty(None, None)
    }
}

/// Whether PHP finds a string truthy.
fn truthy(s: &str) -> bool {
    !s.is_empty() && s != "0"
}

/// PHP's `trim()` characters.
const TRIM: &[u8] = b" \t\n\r\0\x0B";

fn php_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_ascii() && TRIM.contains(&(c as u8)))
}

fn strspn(s: &[u8], chars: &[u8], from: usize) -> usize {
    s.get(from..).map_or(0, |rest| {
        rest.iter().take_while(|b| chars.contains(b)).count()
    })
}

fn strcspn(s: &[u8], chars: &[u8], from: usize) -> usize {
    s.get(from..).map_or(0, |rest| {
        rest.iter().take_while(|b| !chars.contains(b)).count()
    })
}

impl Crawler {
    fn empty(uri: Option<&str>, base_href: Option<&str>) -> Self {
        let base_href = match base_href {
            Some(b) if truthy(b) => Some(b.to_owned()),
            _ => uri.map(str::to_owned),
        };
        Self {
            default_namespace_prefix: "default".to_owned(),
            namespaces: Vec::new(),
            cached_namespaces: Arc::new(Mutex::new(HashMap::new())),
            base_href,
            document: None,
            nodes: Vec::new(),
            node_ids: HashSet::new(),
            is_html: true,
            uri: uri.map(str::to_owned),
        }
    }

    /// `new Crawler($node, $uri, $baseHref)`.
    ///
    /// # Errors
    ///
    /// As [`Self::add`].
    pub fn new(
        node: Option<CrawlerInput>,
        uri: Option<&str>,
        base_href: Option<&str>,
    ) -> Result<Self, Error> {
        let mut crawler = Self::empty(uri, base_href);
        crawler.add(node)?;
        Ok(crawler)
    }

    /// `getUri()`: the current URI.
    #[must_use]
    pub fn get_uri(&self) -> Option<&str> {
        self.uri.as_deref()
    }

    /// `getBaseHref()`.
    #[must_use]
    pub fn get_base_href(&self) -> Option<&str> {
        self.base_href.as_deref()
    }

    /// `clear()`: removes all the nodes.
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.node_ids.clear();
        self.document = None;
        self.cached_namespaces = Arc::new(Mutex::new(HashMap::new()));
    }

    /// `add()`: adds a node, a list of nodes or HTML/XML content.
    ///
    /// # Errors
    ///
    /// Nodes from another document than the crawler's, or a `<base>` URL
    /// that the base href cannot resolve.
    pub fn add(&mut self, node: Option<CrawlerInput>) -> Result<(), Error> {
        match node {
            None => Ok(()),
            Some(CrawlerInput::Node(node)) => self.add_node(&node),
            Some(CrawlerInput::Nodes(nodes)) => self.add_nodes(nodes),
            Some(CrawlerInput::Content(content)) => self.add_content(&content, None),
        }
    }

    /// `addContent()`: adds HTML/XML content. A `type` without `xml` or
    /// `html` adds nothing; its charset (`; charset=...`) is ignored, the
    /// content's `<meta charset>` is used instead.
    ///
    /// # Errors
    ///
    /// As [`Self::add_html_content`].
    pub fn add_content(&mut self, content: &[u8], r#type: Option<&str>) -> Result<(), Error> {
        let r#type = match r#type {
            Some(t) if truthy(t) => t.to_owned(),
            _ if content.starts_with(b"<?xml") => "application/xml".to_owned(),
            _ => "text/html".to_owned(),
        };
        // DOM only for HTML/XML content
        let Some(is_xml) = xml_type(r#type.as_bytes()) else {
            return Ok(());
        };
        let mut charset = if std::str::from_utf8(content).is_ok() {
            "UTF-8".to_owned()
        } else {
            "ISO-8859-1".to_owned()
        };
        // http://www.w3.org/TR/encoding/#encodings
        // http://www.w3.org/TR/REC-xml/#NT-EncName
        let content = match meta_charset(content) {
            Some((prefix_end, name_end)) => {
                let name = String::from_utf8_lossy(&content[prefix_end..name_end]).into_owned();
                if converts_ascii(&name) {
                    charset = name;
                }
                let mut replaced = content[..prefix_end].to_vec();
                replaced.extend_from_slice(charset.as_bytes());
                replaced.extend_from_slice(&content[name_end..]);
                replaced
            }
            None => content.to_vec(),
        };
        if is_xml {
            self.add_xml_content(&content, &charset);
            Ok(())
        } else {
            self.add_html_content(&content, &charset)
        }
    }

    /// `addHtmlContent()`: adds an HTML content, parsed as HTML5.
    ///
    /// # Errors
    ///
    /// The content has a `<base href>` that the crawler's base href
    /// cannot resolve (see [`Link::new`]).
    pub fn add_html_content(&mut self, content: &[u8], charset: &str) -> Result<(), Error> {
        let dom = parse_html5(content, charset);
        self.add_document(&dom)?;
        let base = self
            .filter_relative_xpath("descendant-or-self::base")?
            .extract(&["href"]);
        let base_href = match base.first() {
            Some(Extracted::One(href)) => href.clone(),
            _ => String::new(),
        };
        if !base.is_empty() && truthy(&base_href) {
            if let Some(current) = self.base_href.clone().filter(|b| truthy(b)) {
                let link_node = dom.create_element("a")?;
                link_node.set_attribute("href", &base_href)?;
                let link = Link::new(link_node, Some(&current), Some("get"))?;
                self.base_href = Some(link.get_uri()?);
            } else {
                self.base_href = Some(base_href);
            }
        }
        Ok(())
    }

    /// `addXmlContent()`: adds an XML content. A document that is not
    /// well-formed adds nothing.
    pub fn add_xml_content(&mut self, content: &[u8], charset: &str) {
        let _ = charset;
        // remove the default namespace if it's the only namespace to make XPath expressions simpler
        let content = if contains(content, b"xmlns:") {
            content.to_vec()
        } else {
            replace(content, b"xmlns", b"ns")
        };
        let dom = DomDocument::new();
        if !trim_bytes(&content).is_empty() && !has_markup_declarations(&content) {
            dom.load_xml(&content);
        }
        // A new document is never from another one.
        let _ = self.add_document(&dom);
        self.is_html = false;
    }

    /// `addDocument()`: adds the document element.
    ///
    /// # Errors
    ///
    /// As [`Self::add_node`].
    pub fn add_document(&mut self, dom: &DomDocument) -> Result<(), Error> {
        match dom.document_element() {
            Some(element) => self.add_node(&element),
            None => Ok(()),
        }
    }

    /// `addNodeList()`.
    ///
    /// # Errors
    ///
    /// As [`Self::add_node`].
    pub fn add_node_list(&mut self, nodes: &[DomNode]) -> Result<(), Error> {
        for node in nodes {
            self.add_node(node)?;
        }
        Ok(())
    }

    /// `addNodes()`.
    ///
    /// # Errors
    ///
    /// As [`Self::add`].
    pub fn add_nodes(&mut self, nodes: Vec<CrawlerInput>) -> Result<(), Error> {
        for node in nodes {
            self.add(Some(node))?;
        }
        Ok(())
    }

    /// `addNode()`: adds a node, once.
    ///
    /// # Errors
    ///
    /// "Attaching DOM nodes from multiple documents in the same crawler
    /// is forbidden."
    pub fn add_node(&mut self, node: &DomNode) -> Result<(), Error> {
        let node = if node.node_type() == NodeType::Document {
            match node.owner_document().document_element() {
                Some(element) => element,
                None => return Ok(()),
            }
        } else {
            node.clone()
        };
        let owner = node.owner_document();
        if self.document.as_ref().is_some_and(|d| *d != owner) {
            return Err(Error::invalid(
                "Attaching DOM nodes from multiple documents in the same crawler is forbidden.",
            ));
        }
        self.document.get_or_insert(owner);
        // Don't add duplicate nodes in the Crawler
        if self.node_ids.insert(node.xnode()) {
            self.nodes.push(node);
        }
        Ok(())
    }

    /// `eq()`: the node at a position (empty when there is none).
    #[must_use]
    pub fn eq(&self, position: i64) -> Self {
        let node = usize::try_from(position)
            .ok()
            .and_then(|p| self.nodes.get(p))
            .cloned();
        self.create_sub_crawler(node.into_iter().collect())
    }

    /// `each()`: calls `closure` with a crawler of each node and its
    /// position.
    pub fn each<R>(&self, mut closure: impl FnMut(Self, usize) -> R) -> Vec<R> {
        self.nodes
            .iter()
            .enumerate()
            .map(|(i, node)| closure(self.create_sub_crawler(vec![node.clone()]), i))
            .collect()
    }

    /// `slice()`: `array_slice()` of the nodes.
    #[must_use]
    pub fn slice(&self, offset: i64, length: Option<i64>) -> Self {
        let count = i64::try_from(self.nodes.len()).unwrap_or(i64::MAX);
        let start = if offset < 0 {
            (count + offset).max(0)
        } else {
            offset.min(count)
        };
        let end = match length {
            None => count,
            Some(l) if l < 0 => (count + l).max(start),
            Some(l) => start.saturating_add(l).min(count),
        };
        let range = usize::try_from(start).unwrap_or(0)..usize::try_from(end).unwrap_or(0);
        self.create_sub_crawler(self.nodes.get(range).map_or_default(<[DomNode]>::to_vec))
    }

    /// `reduce()`: the nodes for which `closure` does not return `false`.
    #[must_use]
    pub fn reduce(&self, mut closure: impl FnMut(&Self, usize) -> bool) -> Self {
        let nodes = self
            .nodes
            .iter()
            .enumerate()
            .filter(|(i, node)| closure(&self.create_sub_crawler(vec![(*node).clone()]), *i))
            .map(|(_, node)| node.clone())
            .collect();
        self.create_sub_crawler(nodes)
    }

    /// `first()`.
    #[must_use]
    pub fn first(&self) -> Self {
        self.eq(0)
    }

    /// `last()`.
    #[must_use]
    pub fn last(&self) -> Self {
        self.eq(i64::try_from(self.nodes.len()).unwrap_or(i64::MAX) - 1)
    }

    /// `siblings()`: the siblings of the first node.
    ///
    /// # Errors
    ///
    /// The node list is empty.
    pub fn siblings(&self) -> Result<Self, Error> {
        let node = self.nodes.first().ok_or_else(Error::empty_list)?;
        let first = node.parent_node().and_then(|p| p.first_child());
        Ok(self.create_sub_crawler(first.map_or_else(Vec::new, |f| self.sibling(f, true))))
    }

    /// `matches()`: whether the first node matches the CSS selector.
    ///
    /// # Errors
    ///
    /// The selector is not valid CSS.
    pub fn matches(&self, selector: &str) -> Result<bool, Error> {
        let Some(node) = self.nodes.first() else {
            return Ok(false);
        };
        Ok(self
            .matching_nodes(selector, &root_node(node))?
            .iter()
            .any(|c| c.is_same_node(node)))
    }

    /// `closest()`: the first node, or its closest ancestor, that matches
    /// the CSS selector.
    ///
    /// # Errors
    ///
    /// The node list is empty, or the selector is not valid CSS.
    pub fn closest(&self, selector: &str) -> Result<Option<Self>, Error> {
        let mut dom_node = Some(self.nodes.first().ok_or_else(Error::empty_list)?.clone());
        let matching = match &dom_node {
            Some(n) => self.matching_nodes(selector, &root_node(n))?,
            None => Vec::new(),
        };
        while let Some(n) = dom_node.filter(|n| n.node_type() == NodeType::Element) {
            if matching.iter().any(|c| c.is_same_node(&n)) {
                return Ok(Some(self.create_sub_crawler(vec![n])));
            }
            dom_node = n.parent_node();
        }
        Ok(None)
    }

    /// `nextAll()`: the next siblings of the first node.
    ///
    /// # Errors
    ///
    /// The node list is empty.
    pub fn next_all(&self) -> Result<Self, Error> {
        let node = self.nodes.first().ok_or_else(Error::empty_list)?;
        Ok(self.create_sub_crawler(self.sibling(node.clone(), true)))
    }

    /// `previousAll()`: the previous siblings of the first node.
    ///
    /// # Errors
    ///
    /// The node list is empty.
    pub fn previous_all(&self) -> Result<Self, Error> {
        let node = self.nodes.first().ok_or_else(Error::empty_list)?;
        Ok(self.create_sub_crawler(self.sibling(node.clone(), false)))
    }

    /// `ancestors()`: the ancestor elements of the first node.
    ///
    /// # Errors
    ///
    /// The node list is empty.
    pub fn ancestors(&self) -> Result<Self, Error> {
        let mut node = self.nodes.first().ok_or_else(Error::empty_list)?.clone();
        let mut nodes = Vec::new();
        while let Some(parent) = node.parent_node() {
            if parent.node_type() == NodeType::Element {
                nodes.push(parent.clone());
            }
            node = parent;
        }
        Ok(self.create_sub_crawler(nodes))
    }

    /// `children()`: the child elements of the first node, or the
    /// children of any node that match the CSS selector.
    ///
    /// # Errors
    ///
    /// The node list is empty, or the selector is not valid CSS.
    pub fn children(&self, selector: Option<&str>) -> Result<Self, Error> {
        let first = self.nodes.first().ok_or_else(Error::empty_list)?;
        if let Some(selector) = selector {
            let mut roots: Vec<DomNode> = Vec::new();
            for node in &self.nodes {
                let root = root_node(node);
                if !roots.contains(&root) {
                    roots.push(root);
                }
            }
            let mut crawler = self.create_sub_crawler(Vec::new());
            for root in &roots {
                for candidate in self.matching_nodes(selector, root)? {
                    if candidate
                        .parent_node()
                        .is_some_and(|p| self.nodes.contains(&p))
                    {
                        crawler.add_node(&candidate)?;
                    }
                }
            }
            return Ok(crawler);
        }
        let nodes = first
            .first_child()
            .map_or_else(Vec::new, |n| self.sibling(n, true));
        Ok(self.create_sub_crawler(nodes))
    }

    /// `attr()`: the attribute value of the first node, `default` when
    /// it has none.
    ///
    /// # Errors
    ///
    /// The node list is empty and no default was given.
    pub fn attr(&self, attribute: &str, default: Option<&str>) -> Result<Option<String>, Error> {
        let Some(node) = self.nodes.first() else {
            return match default {
                Some(d) => Ok(Some(d.to_owned())),
                None => Err(Error::empty_list()),
            };
        };
        Ok(if node.has_attribute(attribute) {
            Some(node.get_attribute(attribute))
        } else {
            default.map(str::to_owned)
        })
    }

    /// `nodeName()`: the node name of the first node.
    ///
    /// # Errors
    ///
    /// The node list is empty.
    pub fn node_name(&self) -> Result<String, Error> {
        Ok(self
            .nodes
            .first()
            .ok_or_else(Error::empty_list)?
            .node_name())
    }

    /// `text()`: the text of the first node, whitespace normalized when
    /// asked (the default).
    ///
    /// # Errors
    ///
    /// The node list is empty and no default was given.
    pub fn text(&self, default: Option<&str>, normalize_whitespace: bool) -> Result<String, Error> {
        let Some(node) = self.nodes.first() else {
            return default.map(str::to_owned).ok_or_else(Error::empty_list);
        };
        let text = node.node_value().unwrap_or_default();
        Ok(if normalize_whitespace {
            normalize(&text)
        } else {
            text
        })
    }

    /// `innerText()`: the first direct text of the first node (the
    /// first non-blank one when normalizing whitespace).
    #[must_use]
    pub fn inner_text(&self, normalize_whitespace: bool) -> String {
        let Some(node) = self.nodes.first() else {
            return String::new();
        };
        for child in node.child_nodes() {
            if !matches!(child.node_type(), NodeType::Text | NodeType::CdataSection) {
                continue;
            }
            let value = child.node_value().unwrap_or_default();
            if !normalize_whitespace {
                return value;
            }
            if !php_trim(&value).is_empty() {
                return normalize(&value);
            }
        }
        String::new()
    }

    /// `html()`: the HTML of the first node's children.
    ///
    /// # Errors
    ///
    /// The node list is empty and no default was given.
    pub fn html(&self, default: Option<&str>) -> Result<String, Error> {
        let Some(node) = self.nodes.first() else {
            return default.map(str::to_owned).ok_or_else(Error::empty_list);
        };
        let owner = node.owner_document();
        let mut html = Vec::new();
        for child in node.child_nodes() {
            html.extend(owner.save_html(Some(&child)));
        }
        Ok(String::from_utf8_lossy(&html).into_owned())
    }

    /// `outerHtml()`: the HTML of the first node.
    ///
    /// # Errors
    ///
    /// The node list is empty.
    pub fn outer_html(&self) -> Result<String, Error> {
        let node = self.nodes.first().ok_or_else(Error::empty_list)?;
        let html = node.owner_document().save_html(Some(node));
        Ok(String::from_utf8_lossy(&html).into_owned())
    }

    /// `evaluate()`: the XPath expression on each node; a crawler of the
    /// nodes when it gives node sets.
    ///
    /// # Errors
    ///
    /// "Cannot evaluate the expression on an uninitialized crawler.", or
    /// the expression uses a prefix that has no namespace.
    pub fn evaluate(&self, xpath: &str) -> Result<Evaluation, Error> {
        let Some(document) = &self.document else {
            return Err(Error::logic(
                "Cannot evaluate the expression on an uninitialized crawler.",
            ));
        };
        let mut data = Vec::with_capacity(self.nodes.len());
        for (node, namespaces) in self.nodes.iter().zip(self.namespaces_of(document, xpath)) {
            if let Ok(value) = document.xpath_evaluate(xpath.as_bytes(), Some(node), &namespaces) {
                data.push(value);
            } else {
                check_namespace_prefixes(document, xpath, node, &namespaces)?;
                data.push(XPathValue::Boolean(false));
            }
        }
        if matches!(data.first(), Some(XPathValue::NodeList(_))) {
            let mut nodes = Vec::new();
            for value in data {
                if let XPathValue::NodeList(list) = value {
                    nodes.extend(list);
                }
            }
            return Ok(Evaluation::Crawler(self.create_sub_crawler(nodes)));
        }
        Ok(Evaluation::Values(data))
    }

    /// `extract()`: the attribute values of each node (`_text` is the
    /// text, `_name` the node name).
    #[must_use]
    pub fn extract(&self, attributes: &[&str]) -> Vec<Extracted> {
        self.nodes
            .iter()
            .map(|node| {
                let mut elements: Vec<String> = attributes
                    .iter()
                    .map(|&attribute| match attribute {
                        "_text" => node.node_value().unwrap_or_default(),
                        "_name" => node.node_name(),
                        _ => node.get_attribute(attribute),
                    })
                    .collect();
                if attributes.len() == 1 {
                    Extracted::One(elements.remove(0))
                } else {
                    Extracted::Many(elements)
                }
            })
            .collect()
    }

    /// `filterXPath()`: the nodes the XPath expression selects, each
    /// node of the list being the context (as a fake root).
    ///
    /// # Errors
    ///
    /// The expression uses a prefix that has no namespace, or is not valid
    /// XPath.
    pub fn filter_xpath(&self, xpath: &str) -> Result<Self, Error> {
        let xpath = relativize(xpath);
        // If we dropped all expressions in the XPath while preparing it, there would be no match
        if xpath.is_empty() {
            return Ok(self.create_sub_crawler(Vec::new()));
        }
        self.filter_relative_xpath(&xpath)
    }

    /// `filter()`: the nodes the CSS selector selects.
    ///
    /// # Errors
    ///
    /// The selector is not valid CSS, or uses a prefix that has no
    /// namespace.
    pub fn filter(&self, selector: &str) -> Result<Self, Error> {
        let converter = self.create_css_selector_converter();
        // The CssSelector already prefixes the selector with descendant-or-self::
        let xpath = converter.to_xpath(selector.as_bytes())?;
        self.filter_relative_xpath(&String::from_utf8_lossy(&xpath))
    }

    /// `selectLink()`: the links whose text or image alt contains the
    /// value.
    #[must_use]
    pub fn select_link(&self, value: &str) -> Self {
        let literal = Self::xpath_literal(&format!(" {value} "));
        self.select(&format!(
            "descendant-or-self::a[contains(concat(' ', normalize-space(string(.)), ' '), {literal}) or ./img[contains(concat(' ', normalize-space(string(@alt)), ' '), {literal})]]"
        ))
    }

    /// `selectImage()`: the images whose alt contains the value.
    #[must_use]
    pub fn select_image(&self, value: &str) -> Self {
        let xpath = format!(
            "descendant-or-self::img[contains(normalize-space(string(@alt)), {})]",
            Self::xpath_literal(value)
        );
        self.select(&xpath)
    }

    /// `selectButton()`: the buttons whose text, value, alt, id or name
    /// matches.
    #[must_use]
    pub fn select_button(&self, value: &str) -> Self {
        let t = r#"translate(@type, "ABCDEFGHIJKLMNOPQRSTUVWXYZ", "abcdefghijklmnopqrstuvwxyz")"#;
        let spaced = Self::xpath_literal(&format!(" {value} "));
        let exact = Self::xpath_literal(value);
        self.select(&format!(
            "descendant-or-self::input[((contains({t}, \"submit\") or contains({t}, \"button\")) and contains(concat(' ', normalize-space(string(@value)), ' '), {spaced})) or (contains({t}, \"image\") and contains(concat(' ', normalize-space(string(@alt)), ' '), {spaced})) or @id={exact} or @name={exact}] | descendant-or-self::button[contains(concat(' ', normalize-space(string(.)), ' '), {spaced}) or contains(concat(' ', normalize-space(string(@value)), ' '), {spaced}) or @id={exact} or @name={exact}]"
        ))
    }

    fn first_element(&self) -> Result<DomNode, Error> {
        let node = self.nodes.first().ok_or_else(Error::empty_list)?;
        if !node.is_element() {
            return Err(Error::invalid(format!(
                "The selected node should be instance of DOMElement, got \"{}\".",
                node.class_name()
            )));
        }
        Ok(node.clone())
    }

    fn elements(&self) -> Result<Vec<DomNode>, Error> {
        self.nodes
            .iter()
            .map(|node| {
                if node.is_element() {
                    Ok(node.clone())
                } else {
                    Err(Error::invalid(format!(
                        "The current node list should contain only DOMElement instances, \"{}\" found.",
                        node.class_name()
                    )))
                }
            })
            .collect()
    }

    /// `link()`: a Link for the first node.
    ///
    /// # Errors
    ///
    /// The list is empty, the node is not an element, or not a link.
    pub fn link(&self, method: &str) -> Result<Link, Error> {
        Link::new(
            self.first_element()?,
            self.base_href.as_deref(),
            Some(method),
        )
    }

    /// `links()`: a Link for each node.
    ///
    /// # Errors
    ///
    /// A node is not an element, or not a link.
    pub fn links(&self) -> Result<Vec<Link>, Error> {
        self.elements()?
            .into_iter()
            .map(|node| Link::new(node, self.base_href.as_deref(), Some("get")))
            .collect()
    }

    /// `image()`: an Image for the first node.
    ///
    /// # Errors
    ///
    /// The list is empty, the node is not an element, or not an image.
    pub fn image(&self) -> Result<Image, Error> {
        Image::new(self.first_element()?, self.base_href.as_deref())
    }

    /// `images()`: an Image for each node.
    ///
    /// # Errors
    ///
    /// A node is not an element, or not an image.
    pub fn images(&self) -> Result<Vec<Image>, Error> {
        self.elements()?
            .into_iter()
            .map(|node| Image::new(node, self.base_href.as_deref()))
            .collect()
    }

    /// `form()`: a Form for the first node.
    ///
    /// # Errors
    ///
    /// The list is empty, the node is not an element, or no form.
    pub fn form(&self, values: Option<&PhpArray>, method: Option<&str>) -> Result<Form, Error> {
        let mut form = Form::new(
            self.first_element()?,
            self.uri.as_deref(),
            method,
            self.base_href.as_deref(),
        )?;
        if let Some(values) = values {
            form.set_values(values)?;
        }
        Ok(form)
    }

    /// `setDefaultNamespacePrefix()`: the prefix for the default
    /// namespace in XPath expressions.
    pub fn set_default_namespace_prefix(&mut self, prefix: &str) {
        prefix.clone_into(&mut self.default_namespace_prefix);
    }

    /// `registerNamespace()`.
    pub fn register_namespace(&mut self, prefix: &str, namespace: &str) {
        if let Some(entry) = self.namespaces.iter_mut().find(|(p, _)| p == prefix) {
            namespace.clone_into(&mut entry.1);
        } else {
            self.namespaces
                .push((prefix.to_owned(), namespace.to_owned()));
        }
    }

    /// `xpathLiteral()`: an XPath literal for a string, `concat()` when
    /// it has both quote kinds.
    #[must_use]
    pub fn xpath_literal(s: &str) -> String {
        if !s.contains('\'') {
            return format!("'{s}'");
        }
        if !s.contains('"') {
            return format!("\"{s}\"");
        }
        let mut parts = Vec::new();
        let mut string = s;
        loop {
            if let Some(pos) = string.find('\'') {
                parts.push(format!("'{}'", &string[..pos]));
                parts.push("\"'\"".to_owned());
                string = &string[pos + 1..];
            } else {
                parts.push(format!("'{string}'"));
                break;
            }
        }
        format!("concat({})", parts.join(", "))
    }

    /// The nodes an XPath expression selects, without relativizing it.
    fn filter_relative_xpath(&self, xpath: &str) -> Result<Self, Error> {
        let mut crawler = self.create_sub_crawler(Vec::new());
        let Some(document) = &self.document else {
            return Ok(crawler);
        };
        for (node, namespaces) in self.nodes.iter().zip(self.namespaces_of(document, xpath)) {
            let Some(list) = document.xpath_query(xpath.as_bytes(), Some(node), &namespaces) else {
                check_namespace_prefixes(document, xpath, node, &namespaces)?;
                // `add(false)`
                return Err(Error::invalid(
                    "Expecting a DOMNodeList or DOMNode instance, an array, a string, or null, but got \"bool\".",
                ));
            };
            crawler.add_node_list(&list)?;
        }
        Ok(crawler)
    }

    /// [`Self::filter_relative_xpath`] for a valid expression that uses no
    /// prefix.
    fn select(&self, xpath: &str) -> Self {
        self.filter_relative_xpath(xpath)
            .unwrap_or_else(|_| self.create_sub_crawler(Vec::new()))
    }

    /// `getNode()`.
    #[must_use]
    pub fn get_node(&self, position: usize) -> Option<&DomNode> {
        self.nodes.get(position)
    }

    /// `count()`.
    #[must_use]
    pub fn count(&self) -> usize {
        self.nodes.len()
    }

    /// `getIterator()`.
    pub fn iter(&self) -> std::slice::Iter<'_, DomNode> {
        self.nodes.iter()
    }

    /// `sibling()`: the elements from `node` on (next or previous),
    /// the first node of the list left out.
    fn sibling(&self, node: DomNode, next: bool) -> Vec<DomNode> {
        let current = self.nodes.first();
        let mut nodes = Vec::new();
        let mut at = Some(node);
        while let Some(n) = at {
            if Some(&n) != current && n.node_type() == NodeType::Element {
                nodes.push(n.clone());
            }
            at = if next {
                n.next_sibling()
            } else {
                n.previous_sibling()
            };
        }
        nodes
    }

    /// `createDOMXPaths()`: for each node, the namespaces of the prefixes
    /// the expression uses that resolve; the ones in scope of the node take
    /// precedence.
    fn namespaces_of(&self, document: &DomDocument, xpath: &str) -> Vec<Namespaces> {
        self.namespaces_in_scope(document, xpath, &self.nodes)
    }

    fn namespaces_in_scope(
        &self,
        document: &DomDocument,
        xpath: &str,
        nodes: &[DomNode],
    ) -> Vec<Namespaces> {
        let mut namespaces = vec![Namespaces::new(); nodes.len()];
        for prefix in find_namespace_prefixes(xpath) {
            let in_scope = document.lookup_namespace_uris(nodes, &prefix);
            for (namespaces, namespace) in namespaces.iter_mut().zip(in_scope) {
                if let Some(namespace) =
                    namespace.or_else(|| self.discover_namespace(document, &prefix))
                {
                    namespaces.push((prefix.clone(), namespace));
                }
            }
        }
        namespaces
    }

    fn discover_namespace(&self, document: &DomDocument, prefix: &str) -> Option<String> {
        if let Some((_, namespace)) = self.namespaces.iter().find(|(p, _)| p == prefix) {
            return Some(namespace.clone());
        }
        let mut cache = self
            .cached_namespaces
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(cached) = cache.get(prefix) {
            return cached.clone();
        }
        // find the namespace in scope of the last element that has one
        let name = if self.default_namespace_prefix == prefix {
            "xmlns".to_owned()
        } else {
            format!("xmlns:{prefix}")
        };
        let namespace = document.last_declaration(&name);
        cache.insert(prefix.to_owned(), namespace.clone());
        namespace
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "callers build the list for it"
    )]
    fn create_sub_crawler(&self, nodes: Vec<DomNode>) -> Self {
        let mut crawler = Self::empty(self.uri.as_deref(), self.base_href.as_deref());
        // The nodes are from the crawler's document.
        let _ = crawler.add_node_list(&nodes);
        crawler.is_html = self.is_html;
        crawler.document.clone_from(&self.document);
        crawler.namespaces.clone_from(&self.namespaces);
        crawler.cached_namespaces = Arc::clone(&self.cached_namespaces);
        crawler
    }

    fn create_css_selector_converter(&self) -> CssSelectorConverter {
        CssSelectorConverter::new(self.is_html)
    }

    fn matching_nodes(&self, selector: &str, root: &DomNode) -> Result<Vec<DomNode>, Error> {
        let Some(document) = &self.document else {
            return Ok(Vec::new());
        };
        let converter = self.create_css_selector_converter();
        let xpath = String::from_utf8_lossy(&converter.to_xpath(selector.as_bytes())?).into_owned();
        let namespaces = self
            .namespaces_in_scope(document, &xpath, std::slice::from_ref(root))
            .pop()
            .unwrap_or_default();
        if let Some(nodes) = document.xpath_query(xpath.as_bytes(), Some(root), &namespaces) {
            return Ok(nodes);
        }
        check_namespace_prefixes(document, &xpath, root, &namespaces)?;
        Ok(Vec::new())
    }
}

/// Prefixes and the namespaces they are registered for.
type Namespaces = Vec<(String, String)>;

/// `checkNamespacePrefixes()`.
///
/// # Errors
///
/// The expression uses a prefix that has no namespace.
fn check_namespace_prefixes(
    document: &DomDocument,
    xpath: &str,
    node: &DomNode,
    namespaces: &[(String, String)],
) -> Result<(), Error> {
    for prefix in find_namespace_prefixes(xpath) {
        let query = format!("{prefix}:*");
        if document
            .xpath_query(query.as_bytes(), Some(node), namespaces)
            .is_none()
        {
            return Err(Error::invalid(format!(
                "Could not find a namespace for the prefix: \"{prefix}\"."
            )));
        }
    }
    Ok(())
}

impl<'a> IntoIterator for &'a Crawler {
    type Item = &'a DomNode;
    type IntoIter = std::slice::Iter<'a, DomNode>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// `preg_match('/(x|ht)ml/i', $type)`: `Some(true)` when the first match
/// starts with `x` (lower case, as upstream compares it), `Some(false)`
/// for another match.
fn xml_type(r#type: &[u8]) -> Option<bool> {
    (0..r#type.len()).find_map(|i| {
        let rest = &r#type[i..];
        if rest.len() >= 3
            && rest[0].eq_ignore_ascii_case(&b'x')
            && rest[1..3].eq_ignore_ascii_case(b"ml")
        {
            Some(rest[0] == b'x')
        } else if rest.len() >= 4 && rest[..4].eq_ignore_ascii_case(b"html") {
            Some(false)
        } else {
            None
        }
    })
}

/// The first match of `(<meta[^>]+charset *= *["\']?)([a-zA-Z\-0-9_:.]+)`
/// (case-insensitive): the end of the first group and of the second.
fn meta_charset(content: &[u8]) -> Option<(usize, usize)> {
    let name_char = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':' | b'.');
    let mut from = 0;
    while let Some(at) = find_ci(content, b"<meta", from) {
        from = at + 1;
        let body_start = at + 5;
        let body_end = content[body_start..]
            .iter()
            .position(|&b| b == b'>')
            .map_or(content.len(), |p| body_start + p);
        // `[^>]+` takes as much as it can: the last `charset` that fits.
        let mut candidate = body_end;
        while candidate > body_start + 1 {
            candidate -= 1;
            let Some(word) = content.get(candidate..candidate + 7) else {
                continue;
            };
            if !word.eq_ignore_ascii_case(b"charset") {
                continue;
            }
            let mut i = candidate + 7;
            i += content[i..].iter().take_while(|&&b| b == b' ').count();
            if content.get(i) != Some(&b'=') {
                continue;
            }
            i += 1;
            i += content[i..].iter().take_while(|&&b| b == b' ').count();
            if matches!(content.get(i), Some(b'"' | b'\'')) {
                i += 1;
            }
            let name = content[i..].iter().take_while(|&&b| name_char(b)).count();
            if name > 0 {
                return Some((i, i + name));
            }
        }
    }
    None
}

fn find_ci(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|w| w.eq_ignore_ascii_case(needle))
        .map(|p| from + p)
}

/// `'charset=' === convertToHtmlEntities('charset=', $charset)`: the
/// charsets in which those ASCII bytes are not themselves (recorded from
/// PHP 8.4.27's mbstring and iconv, `tests/data/charsets.json`) are not
/// kept; for a charset that neither knows, upstream returns its input.
fn converts_ascii(charset: &str) -> bool {
    const CHANGED: [&str; 21] = [
        "UCS-2",
        "ISO-10646-UCS-2",
        "UCS2",
        "UNICODE",
        "UCS-2BE",
        "BYTE2BE",
        "UCS-2LE",
        "BYTE2LE",
        "UTF-32",
        "UTF32",
        "UTF-32BE",
        "UTF-32LE",
        "UTF-16",
        "UTF16",
        "UTF-16BE",
        "UTF-16LE",
        "UTF-7",
        "UTF7",
        "ISO-2022-KR",
        "UNICODELITTLE",
        "UNICODEBIG",
    ];
    !CHANGED.iter().any(|c| c.eq_ignore_ascii_case(charset))
}

/// `parseHtml5()`: the content decoded from the charset (sniffing a BOM
/// first) and parsed as `Dom\HTMLDocument` does. An unknown charset is
/// ignored, as upstream retries without it.
fn parse_html5(content: &[u8], charset: &str) -> DomDocument {
    let encoding =
        encoding_rs::Encoding::for_label(charset.as_bytes()).unwrap_or(encoding_rs::UTF_8);
    let (decoded, _, _) = encoding.decode(content);
    DomDocument::from_html5(&decoded)
}

/// `rootNode()`.
pub(crate) fn root_node(node: &DomNode) -> DomNode {
    let mut node = node.clone();
    while let Some(parent) = node.parent_node() {
        node = parent;
    }
    node
}

/// `normalizeWhitespace()`: each run of spaces, tabs, line breaks and
/// form feeds becomes one space, and the ends are trimmed.
pub(crate) fn normalize(string: &str) -> String {
    let ws = |c: char| matches!(c, ' ' | '\n' | '\r' | '\t' | '\x0C');
    let mut out = String::with_capacity(string.len());
    let mut in_run = false;
    for c in string.chars() {
        if ws(c) {
            if !in_run {
                out.push(' ');
            }
            in_run = true;
        } else {
            out.push(c);
            in_run = false;
        }
    }
    out.trim_matches(ws).to_owned()
}

/// `findNamespacePrefixes()`: the prefixes
/// `/(?P<prefix>[a-z_\x80-\xFF][a-z_0-9\-\.\x80-\xFF]*+):[^"\/:]/i` finds
/// outside of string literals, once each.
fn find_namespace_prefixes(xpath: &str) -> Vec<String> {
    let xpath = without_literals(xpath);
    let x = xpath.as_bytes();
    let rest =
        |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.') || !b.is_ascii();
    let mut prefixes: Vec<String> = Vec::new();
    let mut i = 0;
    while i < x.len() {
        if !(x[i].is_ascii_alphabetic() || x[i] == b'_' || !x[i].is_ascii()) {
            i += 1;
            continue;
        }
        let end = i + 1 + x[i + 1..].iter().take_while(|&&b| rest(b)).count();
        if x.get(end) == Some(&b':')
            && x.get(end + 1)
                .is_some_and(|b| !matches!(b, b'"' | b'/' | b':'))
        {
            let prefix = String::from_utf8_lossy(&x[i..end]).into_owned();
            if !prefixes.contains(&prefix) {
                prefixes.push(prefix);
            }
            i = end + 2;
        } else {
            i += 1;
        }
    }
    prefixes
}

/// `preg_replace('/"[^"]*+"|\'[^\']*+\'/', '""', $xpath)`.
fn without_literals(xpath: &str) -> String {
    let mut out = String::with_capacity(xpath.len());
    let mut rest = xpath;
    while let Some(start) = rest.find(['"', '\'']) {
        let (before, literal) = rest.split_at(start);
        out.push_str(before);
        let quote = &literal[..1];
        if let Some(length) = literal[1..].find(quote) {
            out.push_str("\"\"");
            rest = &literal[length + 2..];
        } else {
            out.push_str(quote);
            rest = &literal[1..];
        }
    }
    out.push_str(rest);
    out
}

/// `relativize()`: makes the XPath relative to the crawler's nodes, as
/// if each were the child of a fake root.
fn relativize(xpath: &str) -> String {
    const WS: &[u8] = b" \t\n\r\0\x0B";
    let x = xpath.as_bytes();
    let len = x.len();
    let mut expressions: Vec<String> = Vec::new();
    // An expression which will never match to replace expressions which cannot match in the crawler
    // We cannot drop
    let non_matching = "a[name() = \"b\"]";
    let mut opened_brackets: i64 = 0;
    let mut start = strspn(x, WS, 0);
    let mut i = start;
    while i <= len {
        i += strcspn(x, b"\"'[]|", i);
        if i < len {
            match x[i] {
                quote @ (b'"' | b'\'') => {
                    match x[i + 1..].iter().position(|&b| b == quote) {
                        // The XPath expression is invalid
                        None => return xpath.to_owned(),
                        Some(p) => i += 1 + p,
                    }
                    i += 1;
                    continue;
                }
                b'[' => {
                    opened_brackets += 1;
                    i += 1;
                    continue;
                }
                b']' => {
                    opened_brackets -= 1;
                    i += 1;
                    continue;
                }
                _ => {}
            }
        }
        if opened_brackets != 0 {
            i += 1;
            continue;
        }
        let parenthesis = if start < len && x[start] == b'(' {
            // If the union is inside some braces, we need to preserve the opening braces and apply
            // the change only inside it.
            let j = 1 + strspn(x, b"( \t\n\r\0\x0B", start + 1);
            let p = String::from_utf8_lossy(&x[start..(start + j).min(len)]).into_owned();
            start += j;
            p
        } else {
            String::new()
        };
        let raw = x.get(start..i.max(start).min(len)).unwrap_or_default();
        let trimmed_len = raw.len() - raw.iter().rev().take_while(|b| WS.contains(b)).count();
        let mut expression = String::from_utf8_lossy(&raw[..trimmed_len]).into_owned();
        if let Some(rest) = expression.strip_prefix("self::*/") {
            expression = format!("./{rest}");
        }
        // add prefix before absolute element selector
        expression = if expression.is_empty() {
            non_matching.to_owned()
        } else if let Some(rest) = expression.strip_prefix("//") {
            format!("descendant-or-self::{rest}")
        } else if let Some(rest) = expression.strip_prefix(".//") {
            format!("descendant-or-self::{rest}")
        } else if let Some(rest) = expression.strip_prefix("./") {
            format!("self::{rest}")
        } else if let Some(rest) = expression.strip_prefix("child::") {
            format!("self::{rest}")
        } else if expression.starts_with(['/', '.']) || expression.starts_with("self::") {
            non_matching.to_owned()
        } else if let Some(rest) = expression.strip_prefix("descendant::") {
            format!("descendant-or-self::{rest}")
        } else if [
            "ancestor",
            "ancestor-or-self",
            "attribute",
            "following",
            "following-sibling",
            "namespace",
            "parent",
            "preceding",
            "preceding-sibling",
        ]
        .iter()
        .any(|axis| expression.starts_with(&format!("{axis}::")))
        {
            // the fake root has no parent, preceding or following nodes and also no attributes (even no namespace attributes)
            non_matching.to_owned()
        } else if !expression.starts_with("descendant-or-self::") {
            format!("self::{expression}")
        } else {
            expression
        };
        expressions.push(format!("{parenthesis}{expression}"));
        if i == len {
            return expressions.join(" | ");
        }
        i += strspn(x, WS, i + 1);
        start = i + 1;
        i += 1;
    }
    // The XPath expression is invalid
    xpath.to_owned()
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn replace(haystack: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(haystack.len());
    let mut i = 0;
    while i < haystack.len() {
        if haystack[i..].starts_with(from) {
            out.extend_from_slice(to);
            i += from.len();
        } else {
            out.push(haystack[i]);
            i += 1;
        }
    }
    out
}

fn trim_bytes(s: &[u8]) -> &[u8] {
    let start = s.iter().take_while(|b| TRIM.contains(b)).count();
    let end = s.len()
        - s[start..]
            .iter()
            .rev()
            .take_while(|b| TRIM.contains(b))
            .count();
    &s[start..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relativize_keeps_unions() {
        assert_eq!(
            relativize("//a | .//b"),
            "descendant-or-self::a | descendant-or-self::b"
        );
    }

    #[test]
    fn kept_charsets_as_php() {
        let recorded: Vec<(String, bool)> =
            serde_json::from_str(include_str!("../tests/data/charsets.json")).unwrap_or_default();
        assert_ne!(recorded, [] as [(std::string::String, bool); 0]);
        for (name, kept) in recorded {
            assert_eq!(converts_ascii(&name), kept, "{name}");
        }
    }

    #[test]
    fn namespace_prefixes() {
        assert_eq!(
            find_namespace_prefixes("//media:group/yt:aspectRatio"),
            ["media", "yt"]
        );
    }
}
