//! The part of PHP's `DOMDocument` that the XLIFF and Qt dumpers build and
//! write: elements with attributes, text and CDATA, and `saveXML()` with
//! `formatOutput = true`. A copy of symfony-console's `xml_writer` (the
//! translation crate does not depend on the console), with the document's
//! encoding as the dumpers give it (`new \DOMDocument('1.0', 'utf-8')`).
//!
//! Written from the PHP manual and the output upstream's fixtures record
//! (no php-src or libxml source): an XML declaration with the document's
//! version and encoding, each top-level node on its own line; an element
//! without children as `<name/>`; an element whose children are all
//! elements has each child on its own line, indented by two spaces a
//! level; an element with a text child is written as it is, without new
//! lines or indentation inside it. In text `&`, `<`, `>` and CR are
//! escaped; in attribute values also `"`, LF and TAB. A CDATA section is
//! written as it is, but a `]]>` in it is split over two sections. A default namespace declaration (an `xmlns`
//! attribute) is written before the other attributes, as upstream's XLIFF
//! fixtures record it; a prefixed one (`xmlns:mda`) keeps its place.
//!
//! Upstream: none

/// A node of a [`Document`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Element(Element),
    Text(String),
    /// `createCDATASection($data)`.
    CData(String),
}

/// `DOMElement`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<Node>,
}

impl Element {
    /// `createElement($name)`.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            attributes: Vec::new(),
            children: Vec::new(),
        }
    }

    /// `createElement($name, $value)`: an element with a text child.
    pub fn with_text(name: &str, text: &str) -> Self {
        let mut element = Self::new(name);
        element.append_text(text);
        element
    }

    /// `setAttribute($name, $value)`: replaced in place, or appended.
    pub fn set_attribute(&mut self, name: &str, value: &str) {
        match self.attributes.iter_mut().find(|(n, _)| n == name) {
            Some(slot) => value.clone_into(&mut slot.1),
            None => self.attributes.push((name.to_owned(), value.to_owned())),
        }
    }

    /// `appendChild($element)`.
    pub fn append(&mut self, element: Self) {
        self.children.push(Node::Element(element));
    }

    /// `appendChild(createTextNode($text))`.
    pub fn append_text(&mut self, text: &str) {
        self.children.push(Node::Text(text.to_owned()));
    }

    /// `appendChild(createCDATASection($data))`.
    pub fn append_cdata(&mut self, data: &str) {
        self.children.push(Node::CData(data.to_owned()));
    }

    /// The elements among the children, as `childNodes` holds them.
    pub fn child_elements(&self) -> impl Iterator<Item = &Self> {
        self.children.iter().filter_map(|node| match node {
            Node::Element(element) => Some(element),
            Node::Text(_) | Node::CData(_) => None,
        })
    }
}

/// `new \DOMDocument('1.0', $encoding)`: its top-level elements.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Document {
    pub encoding: String,
    pub children: Vec<Element>,
}

impl Document {
    /// `appendChild($element)`.
    pub fn append(&mut self, element: Element) {
        self.children.push(element);
    }

    /// `saveXML()` with `formatOutput = true`.
    pub fn save_xml(&self) -> String {
        let mut out = format!("<?xml version=\"1.0\" encoding=\"{}\"?>\n", self.encoding);
        for element in &self.children {
            write_element(element, 0, true, &mut out);
            out.push('\n');
        }
        out
    }
}

fn write_element(element: &Element, level: usize, format: bool, out: &mut String) {
    out.push('<');
    out.push_str(&element.name);
    // a default namespace declaration (`setAttribute('xmlns', ...)`) is
    // written before the attributes, wherever it was set
    let declarations = element.attributes.iter().filter(|(n, _)| n == "xmlns");
    let attributes = element.attributes.iter().filter(|(n, _)| n != "xmlns");
    for (name, value) in declarations.chain(attributes) {
        out.push(' ');
        out.push_str(name);
        out.push_str("=\"");
        escape_attribute(value, out);
        out.push('"');
    }
    if element.children.is_empty() {
        out.push_str("/>");
        return;
    }
    out.push('>');
    let format = format
        && element
            .children
            .iter()
            .all(|c| matches!(c, Node::Element(_)));
    for child in &element.children {
        match child {
            Node::Element(child) => {
                if format {
                    out.push('\n');
                    out.push_str(&"  ".repeat(level + 1));
                }
                write_element(child, level + 1, format, out);
            }
            Node::Text(text) => escape_text(text, out),
            Node::CData(data) => {
                out.push_str("<![CDATA[");
                out.push_str(&data.replace("]]>", "]]]]><![CDATA[>"));
                out.push_str("]]>");
            }
        }
    }
    if format {
        out.push('\n');
        out.push_str(&"  ".repeat(level));
    }
    out.push_str("</");
    out.push_str(&element.name);
    out.push('>');
}

fn escape_text(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#13;"),
            c => out.push(c),
        }
    }
}

fn escape_attribute(value: &str, out: &mut String) {
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\r' => out.push_str("&#13;"),
            '\n' => out.push_str("&#10;"),
            '\t' => out.push_str("&#9;"),
            c => out.push(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_nested_elements_and_keeps_text_inline() {
        let mut root = Element::new("command");
        root.set_attribute("id", "a\"b");
        let mut usages = Element::new("usages");
        usages.append(Element::with_text("usage", "list [<namespace>]"));
        root.append(usages);
        root.append(Element::with_text("description", ""));
        root.append(Element::new("arguments"));
        let document = Document {
            encoding: "UTF-8".to_owned(),
            children: vec![root],
        };
        assert_eq!(
            document.save_xml(),
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<command id=\"a&quot;b\">\n  <usages>\n    <usage>list [&lt;namespace&gt;]</usage>\n  </usages>\n  <description></description>\n  <arguments/>\n</command>\n"
        );
    }
}
