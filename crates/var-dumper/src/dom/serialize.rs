//! `saveXML()` and `saveHTML()` of the DOM trees: libxml's XML output
//! (with `formatOutput`, children on their own indented lines unless an
//! element holds text), and the HTML5 fragment serialization of
//! `Dom\HTMLDocument` (behaviour recorded from PHP 8.4.27).
//!
//! Upstream: none

use super::tree::{Flavor, Kind, NodeData, Tree, XHTML};

/// The namespace of `xmlns` attributes.
const XMLNS: &str = "http://www.w3.org/2000/xmlns/";

/// `$document->saveXML()` with `formatOutput` as given.
pub(crate) fn save_xml(tree: &Tree, document: usize, format: bool) -> String {
    let mut out = String::new();
    match tree.flavor {
        Flavor::Legacy => {
            out.push_str("<?xml version=\"");
            out.push_str(&tree.xml_version);
            out.push('"');
            if let Some(encoding) = &tree.encoding {
                out.push_str(" encoding=\"");
                out.push_str(encoding);
                out.push('"');
            }
            out.push_str("?>\n");
            for child in tree.children(document) {
                xml_node(&mut out, tree, *child, 0, format, &mut Vec::new());
                out.push('\n');
            }
        }
        Flavor::Modern => {
            out.push_str("<?xml version=\"");
            out.push_str(&tree.xml_version);
            out.push_str("\" encoding=\"UTF-8\"?>");
            for child in tree.children(document) {
                out.push('\n');
                xml_node(&mut out, tree, *child, 0, format, &mut Vec::new());
            }
        }
    }
    out
}

/// `$document->saveHTML()` of a `Dom\HTMLDocument`.
pub(crate) fn save_html(tree: &Tree, document: usize) -> String {
    let mut out = String::new();
    for child in tree.children(document) {
        html_node(&mut out, tree, *child);
    }
    out
}

/// `$element->innerHTML`: the children, as HTML in an HTML document,
/// else as XML.
pub(crate) fn inner(tree: &Tree, id: usize) -> String {
    let mut out = String::new();
    for child in tree.children(id) {
        if tree.html {
            html_node(&mut out, tree, *child);
        } else {
            xml_node(&mut out, tree, *child, 0, false, &mut Vec::new());
        }
    }
    out
}

fn indent(out: &mut String, level: usize) {
    for _ in 0..level {
        out.push_str("  ");
    }
}

fn escape_text(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#13;"),
            _ => out.push(c),
        }
    }
}

fn escape_attribute(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            '\t' => out.push_str("&#9;"),
            _ => out.push(c),
        }
    }
}

/// Declares `prefix` for `namespace` on the element being written when
/// the scope does not already bind it.
fn declare(
    out: &mut String,
    scope: &mut Vec<(Option<String>, String)>,
    prefix: Option<&str>,
    namespace: &str,
) {
    if prefix == Some("xml") {
        return;
    }
    let bound = scope
        .iter()
        .rev()
        .find(|(p, _)| p.as_deref() == prefix)
        .is_some_and(|(_, n)| n == namespace);
    if bound {
        return;
    }
    out.push_str(" xmlns");
    if let Some(prefix) = prefix {
        out.push(':');
        out.push_str(prefix);
    }
    out.push_str("=\"");
    escape_attribute(out, namespace);
    out.push('"');
    scope.push((prefix.map(str::to_owned), namespace.to_owned()));
}

/// An element and what is below it.
fn xml_element(
    out: &mut String,
    tree: &Tree,
    node: &NodeData,
    attributes: &[usize],
    level: usize,
    format: bool,
    scope: &mut Vec<(Option<String>, String)>,
) {
    let depth = scope.len();
    out.push('<');
    out.push_str(&node.name);
    for (prefix, namespace) in &node.namespaces {
        declare(out, scope, prefix.as_deref(), namespace);
    }
    // a modern element's declarations are its xmlns attributes
    for attr in attributes {
        let Some(a) = tree.node(*attr) else {
            continue;
        };
        if a.namespace.as_deref() == Some(XMLNS) {
            let prefix = (a.prefix.is_some()).then(|| a.local_name.clone());
            scope.push((prefix, tree.attr_value(*attr)));
        }
    }
    if let Some(namespace) = &node.namespace {
        declare(out, scope, node.prefix.as_deref(), namespace);
    }
    for attr in attributes {
        let Some(a) = tree.node(*attr) else {
            continue;
        };
        if let (Some(namespace), Some(prefix)) = (&a.namespace, &a.prefix)
            && namespace != XMLNS
        {
            declare(out, scope, Some(prefix), namespace);
        }
    }
    for attr in attributes {
        let Some(a) = tree.node(*attr) else {
            continue;
        };
        out.push(' ');
        out.push_str(&a.name);
        out.push_str("=\"");
        escape_attribute(out, &tree.attr_value(*attr));
        out.push('"');
    }
    if node.children.is_empty() {
        out.push_str("/>");
    } else {
        out.push('>');
        let format = format
            && !node
                .children
                .iter()
                .any(|c| matches!(tree.kind(*c), Some(Kind::Text | Kind::CData)));
        for child in &node.children {
            if format {
                out.push('\n');
                indent(out, level + 1);
            }
            xml_node(out, tree, *child, level + 1, format, scope);
        }
        if format {
            out.push('\n');
            indent(out, level);
        }
        out.push_str("</");
        out.push_str(&node.name);
        out.push('>');
    }
    scope.truncate(depth);
}

fn xml_node(
    out: &mut String,
    tree: &Tree,
    id: usize,
    level: usize,
    format: bool,
    scope: &mut Vec<(Option<String>, String)>,
) {
    let Some(node) = tree.node(id) else {
        return;
    };
    match &node.kind {
        Kind::Element { attributes } => {
            xml_element(out, tree, node, attributes, level, format, scope);
        }
        Kind::Text => escape_text(out, &node.data),
        Kind::CData => {
            out.push_str("<![CDATA[");
            out.push_str(&node.data);
            out.push_str("]]>");
        }
        Kind::Comment => {
            out.push_str("<!--");
            out.push_str(&node.data);
            out.push_str("-->");
        }
        Kind::ProcessingInstruction => {
            out.push_str("<?");
            out.push_str(&node.name);
            if !node.data.is_empty() {
                out.push(' ');
                out.push_str(&node.data);
            }
            out.push_str("?>");
        }
        Kind::DocumentType {
            public_id,
            system_id,
        } => {
            out.push_str("<!DOCTYPE ");
            out.push_str(&node.name);
            if !public_id.is_empty() {
                out.push_str(" PUBLIC \"");
                out.push_str(public_id);
                out.push_str("\" \"");
                out.push_str(system_id);
                out.push('"');
            } else if !system_id.is_empty() {
                out.push_str(" SYSTEM \"");
                out.push_str(system_id);
                out.push('"');
            }
            out.push('>');
        }
        Kind::Attr => escape_attribute(out, &tree.attr_value(id)),
        Kind::Document => {
            for child in &node.children {
                xml_node(out, tree, *child, level, format, scope);
            }
        }
    }
}

/// The HTML elements without content or end tag.
const VOID: &[&str] = &[
    "area", "base", "basefont", "bgsound", "br", "col", "embed", "frame", "hr", "img", "input",
    "keygen", "link", "meta", "param", "source", "track", "wbr",
];

/// The HTML elements whose text is written as it is.
const RAW_TEXT: &[&str] = &[
    "style",
    "script",
    "xmp",
    "iframe",
    "noembed",
    "noframes",
    "plaintext",
];

fn html_escape(out: &mut String, text: &str, attribute: bool) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '\u{A0}' => out.push_str("&nbsp;"),
            '"' if attribute => out.push_str("&quot;"),
            '<' if !attribute => out.push_str("&lt;"),
            '>' if !attribute => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
}

fn html_node(out: &mut String, tree: &Tree, id: usize) {
    let Some(node) = tree.node(id) else {
        return;
    };
    let html = node.namespace.as_deref() == Some(XHTML);
    match &node.kind {
        Kind::Element { attributes } => {
            let name = if html { &node.local_name } else { &node.name };
            out.push('<');
            out.push_str(name);
            for attr in attributes {
                let Some(a) = tree.node(*attr) else {
                    continue;
                };
                out.push(' ');
                out.push_str(&a.name);
                out.push_str("=\"");
                html_escape(out, &tree.attr_value(*attr), true);
                out.push('"');
            }
            out.push('>');
            if html && VOID.contains(&node.local_name.as_str()) {
                return;
            }
            for child in &node.children {
                html_node(out, tree, *child);
            }
            out.push_str("</");
            out.push_str(name);
            out.push('>');
        }
        Kind::Text | Kind::CData => {
            let raw = node.parent.and_then(|p| tree.node(p)).is_some_and(|p| {
                p.namespace.as_deref() == Some(XHTML) && RAW_TEXT.contains(&p.local_name.as_str())
            });
            if raw {
                out.push_str(&node.data);
            } else {
                html_escape(out, &node.data, false);
            }
        }
        Kind::Comment => {
            out.push_str("<!--");
            out.push_str(&node.data);
            out.push_str("-->");
        }
        Kind::ProcessingInstruction => {
            out.push_str("<?");
            out.push_str(&node.name);
            out.push(' ');
            out.push_str(&node.data);
            out.push('>');
        }
        Kind::DocumentType { .. } => {
            out.push_str("<!DOCTYPE ");
            out.push_str(&node.name);
            out.push('>');
        }
        Kind::Attr => html_escape(out, &tree.attr_value(id), true),
        Kind::Document => {
            for child in &node.children {
                html_node(out, tree, *child);
            }
        }
    }
}
