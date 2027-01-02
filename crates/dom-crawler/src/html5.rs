//! `Dom\HTMLDocument::createFromString($html, Dom\HTML_NO_DEFAULT_NS)`
//! and Crawler's `copyFromHtml5ToDom()`: the HTML5 parse (WHATWG tree
//! construction, by html5ever, as PHP 8.4's lexbor does it) of a decoded
//! string, copied into a `DOMDocument` from its document element down.
//!
//! The parser makes unclosed formatting elements again in each block that
//! follows them, which takes much memory. So the formatting tags get
//! another name before the parse and their own name in the copy, as
//! upstream does it: the parser handles them as ordinary elements.
//!
//! The copy keeps what `copyFromHtml5ToDom()` keeps: elements whose tag
//! name `createElement()` accepts, the attributes `setAttribute()`
//! accepts, text, comments, CDATA sections and processing instructions,
//! and a template's contents as its children (with `HTML_NO_DEFAULT_NS` PHP
//! has them there).
//! The doctype and the nodes outside the document element are left out.
//! Scripting is off, as in PHP (`<noscript>` content is parsed). Elements and attributes are in no namespace,
//! as `HTML_NO_DEFAULT_NS` leaves HTML ones; foreign ones keep their
//! adjusted names (`foreignObject`, `xlink:href`).
//!
//! Upstream: none

use std::hash::{BuildHasher, RandomState};

use php2rs_compatibility_tools::dom_html::{Attribute as DomAttribute, Document, Kind};
use symfony_php_html5::{NodeKind, qualified};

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

/// The formatting tags that get another name. `<a>` and `<nobr>` are left
/// out because the parser closes the previous one before it opens another.
const FORMATTING_TAGS: [&str; 12] = [
    "b", "big", "code", "em", "font", "i", "s", "small", "strike", "strong", "tt", "u",
];

/// The HTML with `alias` in front of the names of the formatting tags, and
/// the alias: a letter and 16 letters that the HTML does not contain.
fn rename_formatting_tags(html: &str) -> (String, String) {
    let lowercase = html.to_ascii_lowercase();
    let alias = loop {
        let random = RandomState::new().hash_one(html.len());
        let letters = (0..16).map(|i| char::from(b'a' + (random >> (4 * i) & 0xf) as u8));
        let alias: String = std::iter::once('x').chain(letters).collect();
        if !lowercase.contains(&alias) {
            break alias;
        }
    };
    let mut renamed = String::with_capacity(html.len());
    let mut copied = 0;
    for (at, _) in html.match_indices('<') {
        let rest = &lowercase[at + 1..];
        let name = rest.strip_prefix('/').unwrap_or(rest);
        // no formatting tag has more letters than "strike" and "strong"
        let length = name
            .bytes()
            .take(7)
            .position(|b| matches!(b, b'\t' | b'\n' | 0x0c | b'\r' | b' ' | b'/' | b'>'));
        if length.is_some_and(|length| FORMATTING_TAGS.contains(&&name[..length])) {
            let start = html.len() - name.len();
            renamed.push_str(&html[copied..start]);
            renamed.push_str(&alias);
            copied = start;
        }
    }
    renamed.push_str(&html[copied..]);
    (renamed, alias)
}

/// The `DOMDocument` that `Crawler::parseHtml5()` builds from decoded
/// HTML.
pub fn parse(html: &str) -> Document {
    let (html, alias) = rename_formatting_tags(html);
    // the alias is also where the input has formatting tags in text
    let original = |text: &str| text.replace(&alias, "");
    // html5ever removes a byte order mark at the start, which the decoder has removed where PHP does
    let html = if html.starts_with('\u{FEFF}') {
        format!("\u{FEFF}{html}")
    } else {
        html
    };
    let nodes = symfony_php_html5::parse_document(&html).nodes;
    let mut target = Document::new();
    let root = nodes.first().and_then(|d| {
        d.children.iter().copied().find(|c| {
            matches!(
                nodes.get(*c).map(|n| &n.kind),
                Some(NodeKind::Element { .. })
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
                NodeKind::Text(t) => {
                    target.append_text(parent, &original(t));
                    continue;
                }
                NodeKind::Comment(c) => Kind::Comment(original(c)),
                NodeKind::ProcessingInstruction(t, d) => Kind::ProcessingInstruction {
                    target: t.clone(),
                    data: Some(original(d)),
                },
                NodeKind::Element {
                    name, attributes, ..
                } => {
                    let tag = original(&qualified(name));
                    if !is_xml_name(&tag) {
                        continue;
                    }
                    let mut kept: Vec<DomAttribute> = Vec::new();
                    for (n, v) in attributes {
                        let n = original(&qualified(n));
                        let v = Some(original(v).into_bytes());
                        if !is_xml_name(&n) {
                            continue;
                        }
                        if let Some(existing) = kept.iter_mut().find(|a| a.name == n) {
                            existing.value = v;
                        } else {
                            kept.push(DomAttribute { name: n, value: v });
                        }
                    }
                    let element = target.create(Kind::Element {
                        name: tag,
                        attributes: kept,
                    });
                    target.append(parent, element);
                    let mut children = node.children.clone();
                    if let NodeKind::Element {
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
