//! The part of PHP's `DOMDocument` API that the XML encoder builds and
//! saves: `createElement()`, `setAttribute()`, text, CDATA, comment and
//! processing-instruction nodes, `importNode()` of a node or of a
//! `SimpleXMLElement`, and `saveXML()` with `formatOutput`,
//! `LIBXML_NOEMPTYTAG`, `xmlVersion`, `encoding` and `xmlStandalone`.
//!
//! Written from PHP 8.4.27's observed output on libxml 2.9.14 (probes
//! of `saveXML()` with each node type, escaping in text and attributes
//! with and without an encoding, invalid characters, `formatOutput`
//! levels and mixed content); no PHP or libxml source is used. Values
//! are bytes, as PHP strings are.
//!
//! A document saved with an `encoding` other than UTF-8 is refused
//! ([`SaveError::UnsupportedEncoding`]): libxml converts the output
//! through iconv, which this port does not do.
//!
//! Upstream: none

use std::sync::{Mutex, PoisonError};

use php_dom::NodeType;
use php_dom::dom::NodeId;
use php_dom::modern::{CreateError, XMLNS_NAMESPACE, XmlDocument, XmlOptions};
use php_value::{PhpArray, PhpObject, Thrown, Value};

/// `XML_ELEMENT_NODE`.
pub const XML_ELEMENT_NODE: i64 = 1;
/// `XML_TEXT_NODE`.
pub const XML_TEXT_NODE: i64 = 3;
/// `XML_CDATA_SECTION_NODE`.
pub const XML_CDATA_SECTION_NODE: i64 = 4;
/// `XML_PI_NODE`.
pub const XML_PI_NODE: i64 = 7;
/// `XML_COMMENT_NODE`.
pub const XML_COMMENT_NODE: i64 = 8;
/// `XML_DOCUMENT_TYPE_NODE`.
pub const XML_DOCUMENT_TYPE_NODE: i64 = 10;
/// `LIBXML_NOEMPTYTAG`.
pub const LIBXML_NOEMPTYTAG: i64 = 4;

/// libxml indents at most this many levels (60 spaces).
const MAX_INDENT_LEVELS: usize = 30;

/// A node of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Element(Element),
    Text(Vec<u8>),
    CData(Vec<u8>),
    Comment(Vec<u8>),
    Pi { target: Vec<u8>, data: Vec<u8> },
}

impl Node {
    /// `$node->nodeType`.
    pub const fn node_type(&self) -> i64 {
        match self {
            Self::Element(_) => XML_ELEMENT_NODE,
            Self::Text(_) => XML_TEXT_NODE,
            Self::CData(_) => XML_CDATA_SECTION_NODE,
            Self::Comment(_) => XML_COMMENT_NODE,
            Self::Pi { .. } => XML_PI_NODE,
        }
    }
}

/// An element: its name, namespace declarations, attributes and
/// children, in the order they are written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    name: Vec<u8>,
    namespaces: Vec<(Vec<u8>, Vec<u8>)>,
    attributes: Vec<(Vec<u8>, Vec<u8>)>,
    children: Vec<Node>,
}

/// Whether `byte` may start an XML name (ASCII rules; libxml accepts the
/// bytes of a non-ASCII name as observed, even invalid UTF-8).
const fn is_name_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte == b':' || byte >= 0x80
}

const fn is_name_char(byte: u8) -> bool {
    is_name_start(byte) || byte.is_ascii_digit() || byte == b'-' || byte == b'.'
}

impl Element {
    /// `$document->createElement($name)`.
    ///
    /// # Errors
    ///
    /// PHP's `DOMException` (`Invalid Character Error`) for a name that is
    /// not an XML name.
    pub fn create(name: &[u8]) -> Result<Self, Thrown> {
        let valid = name.first().is_some_and(|&b| is_name_start(b))
            && name.iter().all(|&b| is_name_char(b));
        if !valid {
            return Err(Thrown::new("DOMException", "Invalid Character Error", 5));
        }
        Ok(Self {
            name: name.to_vec(),
            namespaces: Vec::new(),
            attributes: Vec::new(),
            children: Vec::new(),
        })
    }

    /// `$element->nodeName`.
    pub fn name(&self) -> &[u8] {
        &self.name
    }

    /// `$element->childNodes`.
    pub fn children(&self) -> &[Node] {
        &self.children
    }

    /// `$element->setAttribute($name, $value)`. An `xmlns` attribute
    /// declares the default namespace, written before the attributes;
    /// once declared, later values are ignored, as observed.
    pub fn set_attribute(&mut self, name: &[u8], value: &[u8]) {
        if name == b"xmlns" {
            if !self.namespaces.iter().any(|(n, _)| n == b"xmlns") {
                self.namespaces.push((name.to_vec(), value.to_vec()));
            }
            return;
        }
        match self.attributes.iter_mut().find(|(n, _)| n == name) {
            Some(attribute) => attribute.1 = value.to_vec(),
            None => self.attributes.push((name.to_vec(), value.to_vec())),
        }
    }

    /// `$element->appendChild($node)`.
    pub fn append(&mut self, node: Node) {
        self.children.push(node);
    }
}

/// A `DOMDocument`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// `$document->xmlVersion`.
    pub version: Vec<u8>,
    /// `$document->encoding`.
    pub encoding: Option<Vec<u8>>,
    /// `$document->xmlStandalone` once set (`None`: never set).
    pub standalone: Option<bool>,
    /// `$document->formatOutput`.
    pub format_output: bool,
    children: Vec<Node>,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

/// Why `saveXML()` gave no string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    /// The warning PHP raises (without its `DOMDocument::saveXML(): `
    /// prefix).
    Warning(String),
    /// An output encoding this port does not convert to.
    UnsupportedEncoding(String),
}

/// How character data is escaped.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Escape {
    /// A document saved without an encoding: non-ASCII characters as
    /// hexadecimal references.
    Ascii,
    /// A node saved on its own (`saveXML($node)`).
    Node,
    /// A document saved in UTF-8: characters as they are.
    Utf8,
}

/// The UTF-8 character at the start of `bytes` and its length.
fn decode_utf8(bytes: &[u8]) -> Option<(u32, usize)> {
    let len = match bytes.first()? {
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return None,
    };
    let s = std::str::from_utf8(bytes.get(..len)?).ok()?;
    s.chars().next().map(|c| (u32::from(c), len))
}

fn invalid_character() -> SaveError {
    SaveError::Warning("invalid character value".to_owned())
}

/// Text content: `<`, `>`, `&` as entities, `\r` as a reference.
fn escape_text(out: &mut Vec<u8>, text: &[u8], escape: Escape) -> Result<(), SaveError> {
    let mut i = 0;
    while let Some(&b) = text.get(i) {
        match b {
            b'<' => out.extend_from_slice(b"&lt;"),
            b'>' => out.extend_from_slice(b"&gt;"),
            b'&' => out.extend_from_slice(b"&amp;"),
            b'\r' if escape == Escape::Ascii => out.extend_from_slice(b"&#xD;"),
            b'\r' => out.extend_from_slice(b"&#13;"),
            b'\n' | b'\t' => out.push(b),
            0..0x20 if escape == Escape::Ascii => {
                return Err(SaveError::Warning(
                    "xmlEscapeEntities : char out of range".to_owned(),
                ));
            }
            0x80.. if escape == Escape::Ascii => {
                let (c, len) = decode_utf8(&text[i..]).ok_or_else(invalid_character)?;
                out.extend_from_slice(format!("&#x{c:X};").as_bytes());
                i += len;
                continue;
            }
            _ => out.push(b),
        }
        i += 1;
    }
    Ok(())
}

/// An attribute value, between double quotes.
fn escape_attribute(out: &mut Vec<u8>, value: &[u8], escape: Escape) -> Result<(), SaveError> {
    let mut i = 0;
    while let Some(&b) = value.get(i) {
        match b {
            b'<' => out.extend_from_slice(b"&lt;"),
            b'>' => out.extend_from_slice(b"&gt;"),
            b'&' => out.extend_from_slice(b"&amp;"),
            b'"' => out.extend_from_slice(b"&quot;"),
            b'\n' => out.extend_from_slice(b"&#10;"),
            b'\r' => out.extend_from_slice(b"&#13;"),
            b'\t' => out.extend_from_slice(b"&#9;"),
            0x80.. if escape != Escape::Utf8 => {
                let (c, len) = decode_utf8(&value[i..]).ok_or_else(invalid_character)?;
                out.extend_from_slice(format!("&#x{c:X};").as_bytes());
                i += len;
                continue;
            }
            _ => out.push(b),
        }
        i += 1;
    }
    Ok(())
}

/// `<![CDATA[...]]>`; a `]]>` inside is split over two sections.
fn write_cdata(out: &mut Vec<u8>, text: &[u8]) {
    out.extend_from_slice(b"<![CDATA[");
    let mut rest = text;
    while let Some(at) = rest.windows(3).position(|w| w == b"]]>") {
        out.extend_from_slice(&rest[..at + 2]);
        out.extend_from_slice(b"]]><![CDATA[");
        rest = &rest[at + 2..];
    }
    out.extend_from_slice(rest);
    out.extend_from_slice(b"]]>");
}

struct Writer {
    out: Vec<u8>,
    escape: Escape,
    no_empty_tags: bool,
}

impl Writer {
    fn indent(&mut self, level: usize) {
        let spaces = level.min(MAX_INDENT_LEVELS) * 2;
        self.out.resize(self.out.len() + spaces, b' ');
    }

    fn node(&mut self, node: &Node, level: usize, format: bool) -> Result<(), SaveError> {
        match node {
            Node::Element(e) => self.element(e, level, format)?,
            Node::Text(text) => escape_text(&mut self.out, text, self.escape)?,
            Node::CData(text) => write_cdata(&mut self.out, text),
            Node::Comment(text) => {
                self.out.extend_from_slice(b"<!--");
                self.out.extend_from_slice(text);
                self.out.extend_from_slice(b"-->");
            }
            Node::Pi { target, data } => {
                self.out.extend_from_slice(b"<?");
                self.out.extend_from_slice(target);
                if !data.is_empty() {
                    self.out.push(b' ');
                    self.out.extend_from_slice(data);
                }
                self.out.extend_from_slice(b"?>");
            }
        }
        Ok(())
    }

    fn element(&mut self, e: &Element, level: usize, format: bool) -> Result<(), SaveError> {
        self.out.push(b'<');
        self.out.extend_from_slice(&e.name);
        for (name, value) in e.namespaces.iter().chain(&e.attributes) {
            self.out.push(b' ');
            self.out.extend_from_slice(name);
            self.out.extend_from_slice(b"=\"");
            escape_attribute(&mut self.out, value, self.escape)?;
            self.out.push(b'"');
        }
        if e.children.is_empty() {
            if self.no_empty_tags {
                self.out.extend_from_slice(b"></");
                self.out.extend_from_slice(&e.name);
                self.out.push(b'>');
            } else {
                self.out.extend_from_slice(b"/>");
            }
            return Ok(());
        }
        self.out.push(b'>');
        // Text among the children turns indentation off below the element.
        let format = format
            && !e
                .children
                .iter()
                .any(|c| matches!(c, Node::Text(_) | Node::CData(_)));
        if format {
            self.out.push(b'\n');
        }
        for child in &e.children {
            if format {
                self.indent(level + 1);
            }
            self.node(child, level + 1, format)?;
            if format {
                self.out.push(b'\n');
            }
        }
        if format {
            self.indent(level);
        }
        self.out.extend_from_slice(b"</");
        self.out.extend_from_slice(&e.name);
        self.out.push(b'>');
        Ok(())
    }
}

impl Document {
    /// `new DOMDocument()`.
    pub fn new() -> Self {
        Self {
            version: b"1.0".to_vec(),
            encoding: None,
            standalone: None,
            format_output: false,
            children: Vec::new(),
        }
    }

    /// `$document->childNodes`.
    pub fn children(&self) -> &[Node] {
        &self.children
    }

    /// `$document->appendChild($node)`.
    pub fn append(&mut self, node: Node) {
        self.children.push(node);
    }

    /// `$document->documentElement`.
    pub fn document_element(&self) -> Option<&Element> {
        self.children.iter().find_map(|c| match c {
            Node::Element(e) => Some(e),
            _ => None,
        })
    }

    fn writer(&self, node_mode: bool, options: i64) -> Result<Writer, SaveError> {
        let escape = match &self.encoding {
            None if node_mode => Escape::Node,
            None => Escape::Ascii,
            Some(e) if e.eq_ignore_ascii_case(b"utf-8") || e.eq_ignore_ascii_case(b"utf8") => {
                Escape::Utf8
            }
            Some(e) => {
                return Err(SaveError::UnsupportedEncoding(
                    String::from_utf8_lossy(e).into_owned(),
                ));
            }
        };
        Ok(Writer {
            out: Vec::new(),
            escape,
            no_empty_tags: options & LIBXML_NOEMPTYTAG != 0,
        })
    }

    /// `$document->saveXML(null, $options)`: the XML declaration, then
    /// each child of the document on its own line.
    ///
    /// # Errors
    ///
    /// The warning libxml raises for a character it cannot write, and an
    /// encoding this port does not convert to.
    pub fn save_xml(&self, options: i64) -> Result<Vec<u8>, SaveError> {
        let mut w = self.writer(false, options)?;
        w.out.extend_from_slice(b"<?xml version=\"");
        w.out.extend_from_slice(&self.version);
        w.out.push(b'"');
        if let Some(encoding) = &self.encoding {
            w.out.extend_from_slice(b" encoding=\"");
            w.out.extend_from_slice(encoding);
            w.out.push(b'"');
        }
        if let Some(standalone) = self.standalone {
            w.out.extend_from_slice(if standalone {
                b" standalone=\"yes\""
            } else {
                b" standalone=\"no\""
            });
        }
        w.out.extend_from_slice(b"?>\n");
        for child in &self.children {
            w.node(child, 0, self.format_output)?;
            w.out.push(b'\n');
        }
        Ok(w.out)
    }

    /// `$document->saveXML($node, $options)` for a node of this document:
    /// the node alone, without a declaration or a final newline.
    ///
    /// # Errors
    ///
    /// As [`Self::save_xml`].
    pub fn save_node(&self, node: &Node, options: i64) -> Result<Vec<u8>, SaveError> {
        let mut w = self.writer(true, options)?;
        w.node(node, 0, self.format_output)?;
        Ok(w.out)
    }
}

/// What a [`DomObject`] holds.
#[derive(Debug)]
enum Content {
    Document(Mutex<Document>),
    Node(Node),
    SimpleXml(Element),
}

/// A `DOMDocument`, a `DOMNode` or a `SimpleXMLElement` as a PHP value.
#[derive(Debug)]
pub struct DomObject {
    class: &'static str,
    content: Content,
}

impl DomObject {
    /// A `DOMDocument`.
    pub fn document(document: Document) -> Value {
        Value::new_object(Self {
            class: "DOMDocument",
            content: Content::Document(Mutex::new(document)),
        })
    }

    /// A node of `DOMDocument` (`createTextNode()`, `createElement()`,
    /// ...), of its class.
    pub fn node(node: Node) -> Value {
        let class = match node {
            Node::Element(_) => "DOMElement",
            Node::Text(_) => "DOMText",
            Node::CData(_) => "DOMCdataSection",
            Node::Comment(_) => "DOMComment",
            Node::Pi { .. } => "DOMProcessingInstruction",
        };
        Value::new_object(Self {
            class,
            content: Content::Node(node),
        })
    }

    /// `simplexml_load_string($data)` of a document whose element is
    /// `element`.
    pub fn simple_xml(element: Element) -> Value {
        Value::new_object(Self {
            class: "SimpleXMLElement",
            content: Content::SimpleXml(element),
        })
    }

    /// The document of a `DOMDocument` value.
    pub fn document_of(value: &Value) -> Option<Document> {
        match &value.as_object()?.downcast_ref::<Self>()?.content {
            Content::Document(d) => Some(d.lock().unwrap_or_else(PoisonError::into_inner).clone()),
            _ => None,
        }
    }

    /// `$document->importNode($node, true)` of a `DOMNode` value, or of
    /// `dom_import_simplexml($value)` for a `SimpleXMLElement`.
    pub fn imported_node(value: &Value) -> Option<Node> {
        match &value.as_object()?.downcast_ref::<Self>()?.content {
            Content::Node(node) => Some(node.clone()),
            Content::SimpleXml(e) => Some(Node::Element(e.clone())),
            Content::Document(_) => None,
        }
    }
}

impl PhpObject for DomObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.class)
            || (matches!(self.content, Content::Document(_) | Content::Node(_))
                && class.eq_ignore_ascii_case("DOMNode"))
            || (self.class == "DOMText" && class.eq_ignore_ascii_case("DOMCharacterData"))
            || (self.class == "DOMComment" && class.eq_ignore_ascii_case("DOMCharacterData"))
            || (self.class == "DOMCdataSection"
                && ["DOMText", "DOMCharacterData"]
                    .iter()
                    .any(|c| c.eq_ignore_ascii_case(class)))
    }
}

impl Element {
    /// The element `id` of a parsed document and what is below it, as
    /// `$document->importNode($element, true)` copies it: namespace
    /// declarations first, then the attributes.
    pub fn import(document: &XmlDocument, id: NodeId) -> Self {
        let mut element = Self {
            name: document.node_name(id).as_bytes().to_vec(),
            namespaces: Vec::new(),
            attributes: Vec::new(),
            children: Vec::new(),
        };
        for attribute in document.attributes(id) {
            let pair = (
                attribute.name.as_bytes().to_vec(),
                attribute.value.as_bytes().to_vec(),
            );
            if attribute.namespace_uri.as_deref() == Some(XMLNS_NAMESPACE) {
                element.namespaces.push(pair);
            } else {
                element.attributes.push(pair);
            }
        }
        for &child in document.children(id) {
            let data = || document.data(child).unwrap_or_default().as_bytes().to_vec();
            element.children.push(match document.node_type(child) {
                NodeType::Element => Node::Element(Self::import(document, child)),
                NodeType::Text => Node::Text(data()),
                NodeType::CData => Node::CData(data()),
                NodeType::Comment => Node::Comment(data()),
                NodeType::ProcessingInstruction => Node::Pi {
                    target: document.node_name(child).as_bytes().to_vec(),
                    data: data(),
                },
                _ => continue,
            });
        }
        element
    }
}

/// `simplexml_load_string($data)`: the document's element as a
/// `SimpleXMLElement`.
///
/// # Errors
///
/// Why the document was not parsed (`simplexml_load_string()` warns and
/// returns `false` for a malformed document).
pub fn simplexml_load_string(data: &[u8]) -> Result<Value, CreateError> {
    let document = XmlDocument::create_from_string(data, XmlOptions::default())?;
    let root = document
        .document_element()
        .ok_or(CreateError::NotWellFormed)?;
    Ok(DomObject::simple_xml(Element::import(&document, root)))
}
