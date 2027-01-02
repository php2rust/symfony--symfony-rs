//! Port of Symfony\Component\Translation\Dumper\XliffFileDumper.php: an
//! XLIFF 1.2 or 2.0 file, with each message's notes, target and segment
//! attributes and the domain's catalogue metadata. A unit's id is the
//! first 7 characters of the base64 of the source's raw `xxh128` hash
//! (`/` and `+` made `.` and `_`); a target holding `&`, `<` or `>` is a
//! CDATA section.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Dumper/XliffFileDumper.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::file_dumper::{DEFAULT_RELATIVE_PATH_TEMPLATE, FileDumper};
use super::relative_path_template;
use crate::exception::{Class, Error};
use crate::message_catalogue::{INTL_DOMAIN_SUFFIX, MessageCatalogue};
use crate::php::xml_writer::{Document, Element};

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn string_of(value: &Value) -> String {
    text(value.to_php_string().unwrap_or_default().as_bytes())
}

/// `strtr(substr(base64_encode(hash('xxh128', $source, true)), 0, 7), '/+', '._')`.
fn unit_id(source: &[u8]) -> String {
    let hash = twox_hash::XxHash3_128::oneshot(source).to_be_bytes();
    php2rs_compatibility_tools::value::base64::encode(&hash)
        .chars()
        .take(7)
        .map(|c| match c {
            '/' => '.',
            '+' => '_',
            c => c,
        })
        .collect()
}

/// `str_replace('_', '-', $locale)`.
fn dashed(locale: &str) -> String {
    locale.replace('_', "-")
}

/// `$metadata[$key]` when it is iterable (`hasMetadataArrayInfo()`).
fn metadata_array(metadata: &Value, key: &str) -> Option<PhpArray> {
    match metadata {
        Value::Array(m) => match m.get(&Key::from(key)) {
            Some(Value::Array(array)) => Some(array.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// The target element of a message: its attributes, then its text.
/// `$target` with the attributes `is_allowed` lets through.
fn target_element(target: &str, metadata: &Value, is_allowed: fn(&str) -> bool) -> Element {
    let mut element = Element::new("target");
    if let Some(attributes) = metadata_array(metadata, "target-attributes") {
        for (name, value) in attributes.iter() {
            let name = text(&name.bytes());
            if is_allowed(&name) {
                element.set_attribute(&name, &string_of(value));
            }
        }
    }
    // Does the target contain characters requiring a CDATA section?
    if target.contains(['&', '<', '>']) {
        element.append_cdata(target);
    } else {
        element.append_text(target);
    }
    element
}

/// # Errors
///
/// An `InvalidArgumentException` for an id or a translation with a null byte.
fn assert_without_null_bytes(source: &[u8], target: &Value) -> Result<(), Error> {
    if source.contains(&0) || string_of(target).contains('\0') {
        return Err(Error::new(
            Class::InvalidArgument,
            "XLIFF message identifiers and translations cannot contain null bytes.",
        ));
    }
    Ok(())
}

/// `getSourceText($metadata, $source)`.
fn source_text(metadata: &Value, source: &[u8]) -> String {
    match metadata {
        Value::Array(m) => match m.get(&Key::from("source")) {
            Some(Value::String(text_of_source)) => text(text_of_source.as_bytes()),
            _ => text(source),
        },
        _ => text(source),
    }
}

/// The domain's catalogue metadata (`getCatalogueMetadata('', $domain) ?? []`).
fn catalogue_metadata(messages: &MessageCatalogue, domain: &[u8]) -> PhpArray {
    match messages.get_catalogue_metadata(b"", domain) {
        Value::Array(array) => array,
        _ => PhpArray::new(),
    }
}

/// `XliffFileDumper`.
#[derive(Debug, Clone)]
pub struct XliffFileDumper {
    relative_path_template: String,
    extension: String,
}

impl Default for XliffFileDumper {
    fn default() -> Self {
        Self::new("xlf")
    }
}

relative_path_template!(XliffFileDumper);

impl XliffFileDumper {
    /// `new XliffFileDumper($extension)`.
    pub fn new(extension: &str) -> Self {
        Self {
            relative_path_template: DEFAULT_RELATIVE_PATH_TEMPLATE.to_owned(),
            extension: extension.to_owned(),
        }
    }

    fn dump_xliff1(
        default_locale: &str,
        messages: &MessageCatalogue,
        domain: &[u8],
        options: &PhpArray,
    ) -> Result<Vec<u8>, Error> {
        let mut tool_info: Vec<(String, String)> = vec![
            ("tool-id".to_owned(), "symfony".to_owned()),
            ("tool-name".to_owned(), "Symfony".to_owned()),
        ];
        if let Some(Value::Array(info)) = options.get(&Key::from("tool_info")) {
            // array_merge()
            for (id, value) in info.iter() {
                let id = text(&id.bytes());
                let value = string_of(value);
                match tool_info.iter_mut().find(|(k, _)| *k == id) {
                    Some(slot) => slot.1 = value,
                    None => tool_info.push((id, value)),
                }
            }
        }

        let mut xliff = Element::new("xliff");
        xliff.set_attribute("version", "1.2");
        xliff.set_attribute("xmlns", "urn:oasis:names:tc:xliff:document:1.2");

        let mut xliff_file = Element::new("file");
        xliff_file.set_attribute("source-language", &dashed(default_locale));
        xliff_file.set_attribute(
            "target-language",
            &dashed(&text(messages.get_locale().as_bytes())),
        );
        xliff_file.set_attribute("datatype", "plaintext");
        xliff_file.set_attribute("original", "file.ext");

        let mut xliff_head = Element::new("header");
        let mut xliff_tool = Element::new("tool");
        for (id, value) in &tool_info {
            xliff_tool.set_attribute(id, value);
        }
        xliff_head.append(xliff_tool);

        let catalogue_metadata = catalogue_metadata(messages, domain);
        if !catalogue_metadata.is_empty() {
            let mut prop_group = Element::new("prop-group");
            for (key, value) in catalogue_metadata.iter() {
                let mut prop = Element::new("prop");
                prop.set_attribute("prop-type", &text(&key.bytes()));
                prop.append_text(&string_of(value));
                prop_group.append(prop);
            }
            xliff_head.append(prop_group);
        }
        xliff_file.append(xliff_head);

        let mut xliff_body = Element::new("body");
        for (source, target) in messages.all(Some(domain)).iter() {
            let source = source.bytes().into_owned();
            assert_without_null_bytes(&source, target)?;
            let mut translation = Element::new("trans-unit");
            translation.set_attribute("id", &unit_id(&source));
            translation.set_attribute("resname", &text(&source));

            let metadata = messages.get_metadata(&source, domain);
            translation.append(Element::with_text(
                "source",
                &source_text(&metadata, &source),
            ));
            translation.append(target_element(&string_of(target), &metadata, |_| true));

            if let Some(notes) = metadata_array(&metadata, "notes") {
                for note in notes.values() {
                    let Value::Array(note) = note else {
                        continue;
                    };
                    let field = |name: &str| {
                        note.get(&Key::from(name))
                            .filter(|v| !matches!(v, Value::Null))
                    };
                    let Some(content) = field("content") else {
                        continue;
                    };
                    let mut n = Element::new("note");
                    n.append_text(&string_of(content));
                    if let Some(priority) = field("priority") {
                        n.set_attribute("priority", &string_of(priority));
                    }
                    if let Some(from) = field("from") {
                        n.set_attribute("from", &string_of(from));
                    }
                    translation.append(n);
                }
            }

            xliff_body.append(translation);
        }
        xliff_file.append(xliff_body);
        xliff.append(xliff_file);

        Ok(Document {
            encoding: "utf-8".to_owned(),
            children: vec![xliff],
        }
        .save_xml()
        .into_bytes())
    }

    fn dump_xliff2(
        default_locale: &str,
        messages: &MessageCatalogue,
        domain: &[u8],
    ) -> Result<Vec<u8>, Error> {
        let locale = text(messages.get_locale().as_bytes());
        let mut xliff = Element::new("xliff");
        xliff.set_attribute("xmlns", "urn:oasis:names:tc:xliff:document:2.0");
        xliff.set_attribute("version", "2.0");
        xliff.set_attribute("srcLang", &dashed(default_locale));
        xliff.set_attribute("trgLang", &dashed(&locale));

        let mut xliff_file = Element::new("file");
        let base = domain
            .strip_suffix(INTL_DOMAIN_SUFFIX.as_bytes())
            .unwrap_or(domain);
        xliff_file.set_attribute("id", &format!("{}.{locale}", text(base)));

        let catalogue_metadata = catalogue_metadata(messages, domain);
        if !catalogue_metadata.is_empty() {
            xliff.set_attribute("xmlns:mda", "urn:oasis:names:tc:xliff:metadata:2.0");
            let mut meta_group = Element::new("mda:metaGroup");
            for (key, value) in catalogue_metadata.iter() {
                let mut meta = Element::new("mda:meta");
                meta.set_attribute("type", &text(&key.bytes()));
                meta.append_text(&string_of(value));
                meta_group.append(meta);
            }
            let mut metadata = Element::new("mda:metadata");
            metadata.append(meta_group);
            xliff_file.append(metadata);
        }

        for (source, target) in messages.all(Some(domain)).iter() {
            let source = source.bytes().into_owned();
            assert_without_null_bytes(&source, target)?;
            let mut translation = Element::new("unit");
            translation.set_attribute("id", &unit_id(&source));

            // the loader falls back to <source> for the key when there is no name attribute,
            // so the key must stay in <source> for units that cannot carry one
            let has_name = source.len() <= 80;
            if has_name {
                translation.set_attribute("name", &text(&source));
            }

            let metadata = messages.get_metadata(&source, domain);

            // Add notes section
            if let Some(notes) = metadata_array(&metadata, "notes")
                && !notes.is_empty()
            {
                let mut notes_element = Element::new("notes");
                for note in notes.values() {
                    let mut n = Element::new("note");
                    let note = match note {
                        Value::Array(note) => note.clone(),
                        _ => PhpArray::new(),
                    };
                    let content = note
                        .get(&Key::from("content"))
                        .filter(|v| !matches!(v, Value::Null))
                        .map_or_else(String::new, string_of);
                    n.append_text(&content);
                    for (name, value) in note.iter() {
                        let name = text(&name.bytes());
                        if matches!(name.as_str(), "id" | "appliesTo" | "category" | "priority") {
                            n.set_attribute(&name, &string_of(value));
                        }
                    }
                    notes_element.append(n);
                }
                translation.append(notes_element);
            }

            let mut segment = Element::new("segment");
            if let Some(attributes) = metadata_array(&metadata, "segment-attributes") {
                for (name, value) in attributes.iter() {
                    segment.set_attribute(&text(&name.bytes()), &string_of(value));
                }
            }

            let source_text = if has_name {
                source_text(&metadata, &source)
            } else {
                text(&source)
            };
            segment.append(Element::with_text("source", &source_text));
            segment.append(target_element(&string_of(target), &metadata, |name| {
                matches!(name, "order" | "xml:lang" | "xml:space")
            }));
            translation.append(segment);

            xliff_file.append(translation);
        }
        xliff.append(xliff_file);

        Ok(Document {
            encoding: "utf-8".to_owned(),
            children: vec![xliff],
        }
        .save_xml()
        .into_bytes())
    }
}

impl FileDumper for XliffFileDumper {
    fn format_catalogue(
        &self,
        messages: &MessageCatalogue,
        domain: &[u8],
        options: &PhpArray,
    ) -> Result<Vec<u8>, Error> {
        let xliff_version = options.get(&Key::from("xliff_version"));
        let default_locale = match options.get(&Key::from("default_locale")) {
            Some(locale) => string_of(locale),
            None => php2rs_compatibility_tools::intl::Locale::get_default(),
        };

        match xliff_version {
            None => Self::dump_xliff1(&default_locale, messages, domain, options),
            Some(Value::String(v)) if v.as_bytes() == b"1.2" => {
                Self::dump_xliff1(&default_locale, messages, domain, options)
            }
            Some(Value::String(v)) if v.as_bytes() == b"2.0" => {
                Self::dump_xliff2(&default_locale, messages, domain)
            }
            Some(other) => Err(Error::new(
                Class::InvalidArgument,
                format!(
                    "No support implemented for dumping XLIFF version \"{}\".",
                    string_of(other)
                ),
            )),
        }
    }

    fn get_extension(&self) -> &str {
        &self.extension
    }

    fn relative_path_template(&self) -> &str {
        &self.relative_path_template
    }
}
