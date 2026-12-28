//! Port of Symfony\Component\Translation\Loader\QtFileLoader.php: Qt
//! Linguist `.ts` files.
//!
//! As upstream (recorded on PHP 8.4.27, libxml 2.9.14):
//! - the resource is checked as the XLIFF loader checks a file name
//!   (`stream_is_local()`, `file_exists()`), then read with `XmlUtils`'s
//!   `parse()`, without the `<!DOCTYPE TS>` that Qt's tools write; its
//!   `InvalidArgumentException` becomes `Unable to load "%s".` with that
//!   code and the exception as previous;
//! - only when exactly one `//TS/context/name` has the domain as its text:
//!   the `message` children of its context without an obsolete or vanished
//!   `translation`; the text content of the first `translation`, when not
//!   empty, is set for the text content of the first `source` (`''` when
//!   there is none); then the catalogue gets a `FileResource`;
//! - `<byte value="xN"/>` is the character `N` in every text.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Loader/QtFileLoader.php

use std::sync::Arc;

use php2rs_compatibility_tools::dom::{Document, NodeId, NodeType, libxml_use_internal_errors};
use php2rs_compatibility_tools::value::PhpArray;
use php2rs_compatibility_tools::value::numeric::string_to_int;
use symfony_config::XmlUtils;
use symfony_config::resource::FileResource;

use super::local::{Location, locate, quoted};
use super::xliff_file_loader::LoaderInterface;
use crate::exception::{Class, Error, Previous};
use crate::message_catalogue::MessageCatalogue;

/// `QtFileLoader`.
#[derive(Clone, Copy, Debug, Default)]
pub struct QtFileLoader;

impl LoaderInterface for QtFileLoader {
    fn load(
        &self,
        resource: &[u8],
        locale: &[u8],
        domain: &[u8],
    ) -> Result<MessageCatalogue, Error> {
        let path = match locate(resource) {
            Location::Remote => {
                return Err(Error::new(
                    Class::InvalidResource,
                    quoted("This is not a local file \"", resource, "\"."),
                ));
            }
            Location::Absent => {
                return Err(Error::new(
                    Class::NotFoundResource,
                    quoted("File \"", resource, "\" not found."),
                ));
            }
            Location::Phar => {
                return Err(Error::new(
                    Class::Refused,
                    quoted("phar archive \"", resource, "\" is not read"),
                ));
            }
            Location::Path(p) => {
                if std::fs::metadata(&p).is_err() {
                    return Err(Error::new(
                        Class::NotFoundResource,
                        quoted("File \"", resource, "\" not found."),
                    ));
                }
                p
            }
        };

        let file = FileResource::new(resource)
            .map_err(|e| Error::new(Class::Config(Box::new(e.clone())), e.get_message()))?;

        let content = std::fs::read(&path).unwrap_or_default();
        if content.iter().all(|b| b" \t\n\r\0\x0B".contains(b)) {
            return Err(Error::new(
                Class::InvalidResource,
                quoted("Unable to load \"", resource, "\"."),
            ));
        }

        let dom = match XmlUtils::parse(&without_qt_doctype(content), None) {
            Ok(dom) => dom,
            Err(e) if e.class().is_a(&symfony_config::Class::InvalidArgument) => {
                return Err(Error::with_previous(
                    Class::InvalidResource,
                    quoted("Unable to load \"", resource, "\"."),
                    e.get_code(),
                    Previous::Config(e),
                ));
            }
            Err(e) => {
                return Err(Error::new(
                    Class::Config(Box::new(e.clone())),
                    e.get_message(),
                ));
            }
        };

        let internal_errors = libxml_use_internal_errors(Some(true));

        let contexts: Vec<NodeId> = dom
            .get_elements_by_tag_name(dom.root(), "TS")
            .into_iter()
            .filter(|&ts| dom.namespace_uri(ts).is_none())
            .flat_map(|ts| children(&dom, ts, "context"))
            .flat_map(|context| children(&dom, context, "name"))
            .filter(|&name| text(&dom, name).as_bytes() == domain)
            .filter_map(|name| dom.parent(name))
            .collect();

        let catalogue = MessageCatalogue::new(locale, PhpArray::new());
        if let [context] = contexts[..] {
            for message in children(&dom, context, "message") {
                if children(&dom, message, "translation")
                    .iter()
                    .any(|&t| matches!(dom.get_attribute(t, "type"), "obsolete" | "vanished"))
                {
                    continue;
                }
                let first = |name: &str| {
                    dom.get_elements_by_tag_name(message, name)
                        .first()
                        .map_or_default(|&n| text(&dom, n))
                };
                let translation = first("translation");
                if !translation.is_empty() {
                    catalogue.set(first("source").as_bytes(), translation.as_bytes(), domain);
                }
            }

            catalogue.add_resource(Arc::new(file));
        }

        libxml_use_internal_errors(Some(internal_errors));

        Ok(catalogue)
    }
}

/// The content without its `<!DOCTYPE TS>`: Qt's tools always write it, and
/// it declares nothing. Another document type is left for the parser to
/// refuse.
fn without_qt_doctype(mut content: Vec<u8>) -> Vec<u8> {
    // /^(<\?xml[^>]*+>)?(\s*+)<!DOCTYPE\s++TS\s*+>/
    let space = |bytes: &[u8]| {
        bytes
            .iter()
            .take_while(|b| b" \t\n\x0B\x0C\r".contains(b))
            .count()
    };
    let declaration = content
        .strip_prefix(b"<?xml")
        .and_then(|rest| rest.iter().position(|&b| b == b'>'))
        .map_or(0, |i| b"<?xml".len() + i + 1);
    let start = declaration + space(&content[declaration..]);
    let end = content[start..]
        .strip_prefix(b"<!DOCTYPE")
        .filter(|rest| space(rest) > 0)
        .and_then(|rest| rest[space(rest)..].strip_prefix(b"TS"))
        .and_then(|rest| rest[space(rest)..].strip_prefix(b">"))
        .map(|rest| content.len() - rest.len());
    if let Some(end) = end {
        content.drain(start..end);
    }
    content
}

/// The child elements named `name`, without a namespace.
fn children(dom: &Document, parent: NodeId, name: &str) -> Vec<NodeId> {
    let named = |&id: &NodeId| {
        dom.node_type(id) == NodeType::Element
            && dom.namespace_uri(id).is_none()
            && dom.local_name(id) == Some(name)
    };
    dom.children(parent).iter().copied().filter(named).collect()
}

/// `textContent`, with the character of each `<byte value="xN"/>`: Qt writes
/// control characters so, because XML 1.0 does not allow them.
fn text(dom: &Document, node: NodeId) -> String {
    let mut out = String::new();
    for &child in dom.children(node) {
        match dom.node_type(child) {
            NodeType::Text | NodeType::CData => {
                out.push_str(dom.node_value(child).unwrap_or_default());
            }
            NodeType::Element
                if dom.local_name(child) == Some("byte") && dom.has_attribute(child, "value") =>
            {
                out.extend(byte(dom.get_attribute(child, "value")));
            }
            NodeType::Element => out.push_str(&text(dom, child)),
            _ => {}
        }
    }
    out
}

/// The character of a `byte` element's value, hexadecimal after an `x`;
/// `None` when there is none.
fn byte(value: &str) -> Option<char> {
    let code = match value.strip_prefix('x') {
        Some(hex) => {
            let end = hex.find(|c: char| !c.is_ascii_hexdigit());
            i64::from_str_radix(&hex[..end.unwrap_or(hex.len())], 16).unwrap_or(0)
        }
        None => string_to_int(value.as_bytes()),
    };
    u32::try_from(code).ok().and_then(char::from_u32)
}
