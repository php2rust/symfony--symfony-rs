//! The part of PHP's `DOMDocument` that `XmlDescriptor` builds and writes:
//! elements with attributes and text, and `saveXML()` with
//! `formatOutput = true`.
//!
//! Written from the PHP manual and the output upstream's descriptor
//! fixtures record (no php-src or libxml source): an XML declaration with
//! the document's version and encoding, each top-level node on its own
//! line; an element without children as `<name/>`; an element whose
//! children are all elements has each child on its own line, indented by
//! two spaces a level; an element with a text child is written as it is,
//! without new lines or indentation inside it. In text `&`, `<`, `>` and
//! CR are escaped; in attribute values also `"`, LF and TAB. A CDATA
//! section is written as it is, but a `]]>` in it is split over two sections.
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

/// `new \DOMDocument('1.0', 'UTF-8')`: its top-level elements.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Document {
    pub children: Vec<Element>,
}

impl Document {
    /// `appendChild($element)`.
    pub fn append(&mut self, element: Element) {
        self.children.push(element);
    }

    /// The first element of that name, in document order
    /// (`getElementsByTagName($name)->item(0)`).
    pub fn element_by_tag_name(&self, name: &str) -> Option<&Element> {
        fn find<'a>(element: &'a Element, name: &str) -> Option<&'a Element> {
            if element.name == name {
                return Some(element);
            }
            element.child_elements().find_map(|child| find(child, name))
        }
        self.children.iter().find_map(|child| find(child, name))
    }

    /// `saveXML()` with `formatOutput = true`.
    pub fn save_xml(&self) -> String {
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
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
    for (name, value) in &element.attributes {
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
            children: vec![root],
        };
        assert_eq!(
            document.save_xml(),
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<command id=\"a&quot;b\">\n  <usages>\n    <usage>list [&lt;namespace&gt;]</usage>\n  </usages>\n  <description></description>\n  <arguments/>\n</command>\n"
        );
    }
}
