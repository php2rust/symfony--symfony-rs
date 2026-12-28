//! Port of Symfony\Component\Translation\Dumper\QtFileDumper.php: a Qt
//! `.ts` file, a `<location>` per source of a message's metadata.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Dumper/QtFileDumper.php

use std::fmt::Write as _;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::file_dumper::{DEFAULT_RELATIVE_PATH_TEMPLATE, FileDumper};
use super::relative_path_template;
use crate::exception::Error;
use crate::message_catalogue::MessageCatalogue;
use crate::php::xml_writer::{Document, Element};

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// `QtFileDumper`.
#[derive(Debug, Clone)]
pub struct QtFileDumper {
    relative_path_template: String,
}

impl Default for QtFileDumper {
    fn default() -> Self {
        Self {
            relative_path_template: DEFAULT_RELATIVE_PATH_TEMPLATE.to_owned(),
        }
    }
}

relative_path_template!(QtFileDumper);

impl QtFileDumper {
    /// `new QtFileDumper()`.
    pub fn new() -> Self {
        Self::default()
    }
}

impl FileDumper for QtFileDumper {
    fn format_catalogue(
        &self,
        messages: &MessageCatalogue,
        domain: &[u8],
        _options: &PhpArray,
    ) -> Result<Vec<u8>, Error> {
        let mut context = Element::new("context");
        context.append(Element::with_text("name", &text(domain)));

        for (source, target) in messages.all(Some(domain)).iter() {
            let source = source.bytes().into_owned();
            let mut message = Element::new("message");
            let metadata = messages.get_metadata(&source, domain);
            if let Value::Array(metadata) = &metadata
                && let Some(sources) = metadata
                    .get(&Key::from("sources"))
                    .filter(|v| !matches!(v, Value::Null))
            {
                let locations: Vec<Value> = match sources {
                    Value::Array(list) => list.values().cloned().collect(),
                    other => vec![other.clone()],
                };
                for location in locations {
                    let location = location.to_php_string().unwrap_or_default();
                    let location = text(location.as_bytes());
                    let mut loc = location.splitn(2, ':');
                    let mut element = Element::new("location");
                    element.set_attribute("filename", loc.next().unwrap_or_default());
                    if let Some(line) = loc.next() {
                        element.set_attribute("line", line);
                    }
                    message.append(element);
                }
            }
            message.append(Element::with_text("source", &text(&source)));
            let target = target.to_php_string().unwrap_or_default();
            message.append(Element::with_text("translation", &text(target.as_bytes())));
            context.append(message);
        }

        let mut ts = Element::new("TS");
        ts.append(context);
        let document = Document {
            encoding: "utf-8".to_owned(),
            children: vec![ts],
        };
        // Like Qt, write control characters as <byte value="xN"/> because
        // XML 1.0 does not allow them
        let mut xml = String::new();
        for c in document.save_xml().chars() {
            if matches!(c, '\x01'..='\x08' | '\x0B' | '\x0C' | '\x0E'..='\x1F') {
                // Writing to a String cannot fail.
                let _ = write!(xml, "<byte value=\"x{:x}\"/>", u32::from(c));
            } else {
                xml.push(c);
            }
        }
        Ok(xml.into_bytes())
    }

    fn get_extension(&self) -> &'static str {
        "ts"
    }

    fn relative_path_template(&self) -> &str {
        &self.relative_path_template
    }
}
