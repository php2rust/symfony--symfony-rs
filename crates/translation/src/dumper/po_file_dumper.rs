//! Port of Symfony\Component\Translation\Dumper\PoFileDumper.php: a
//! gettext PO file, with the comments, flags and sources of each message's
//! metadata, and a message whose source has two standard plural forms
//! written as `msgid_plural` with a `msgstr[n]` per form (not in an
//! `+intl-icu` domain, where the pipe is an ordinary character).
//!
//! The interval pattern (`interval_regexp.txt`) is upstream's.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Dumper/PoFileDumper.php

use std::sync::LazyLock;

use php_pcre::Pcre;
use php_value::{PhpArray, Value};

use super::file_dumper::{DEFAULT_RELATIVE_PATH_TEMPLATE, FileDumper};
use super::relative_path_template;
use crate::exception::{Class, Error};
use crate::message_catalogue::{INTL_DOMAIN_SUFFIX, MessageCatalogue};
use crate::php::addcslashes_po;

static ONLY_PIPES: LazyLock<Result<Pcre, String>> =
    LazyLock::new(|| Pcre::new(b"/^\\|++$/").map_err(|e| format!("{e:?}")));
static PART: LazyLock<Result<Pcre, String>> =
    LazyLock::new(|| Pcre::new(b"/(?:\\|\\||[^\\|])++/").map_err(|e| format!("{e:?}")));
static INTERVAL: LazyLock<Result<Pcre, String>> = LazyLock::new(|| {
    Pcre::new(include_bytes!("interval_regexp.txt").trim_ascii_end()).map_err(|e| format!("{e:?}"))
});

fn pcre(pattern: &'static LazyLock<Result<Pcre, String>>) -> Result<&'static Pcre, Error> {
    pattern
        .as_ref()
        .map_err(|e| Error::new(Class::Runtime, e.as_bytes()))
}

fn match_error(e: &php_pcre::MatchError) -> Error {
    Error::new(Class::Runtime, e.0.as_bytes())
}

/// `preg_match_all()`'s full matches.
fn match_all(pattern: &Pcre, subject: &[u8]) -> Result<Vec<Vec<u8>>, Error> {
    let mut matches = Vec::new();
    let mut offset = 0;
    while offset <= subject.len() {
        let Some(groups) = pattern
            .captures_from(subject, offset)
            .map_err(|e| match_error(&e))?
        else {
            break;
        };
        let Some(Some((start, end))) = groups.first().copied() else {
            break;
        };
        matches.push(subject[start..end].to_vec());
        offset = if end > start { end } else { end + 1 };
    }
    Ok(matches)
}

/// `(array) $value` of a metadata entry, as strings.
fn strings(value: &Value) -> Vec<Vec<u8>> {
    match value {
        Value::Array(array) => array
            .values()
            .map(|v| v.to_php_string().unwrap_or_default().as_bytes().to_vec())
            .collect(),
        Value::Null => Vec::new(),
        other => vec![
            other
                .to_php_string()
                .unwrap_or_default()
                .as_bytes()
                .to_vec(),
        ],
    }
}

/// `formatComments($comments, $prefix)`.
fn format_comments(comments: &[Vec<u8>], prefix: &str) -> Vec<u8> {
    let mut output = Vec::new();
    for comment in comments {
        output.push(b'#');
        output.extend_from_slice(prefix.as_bytes());
        output.push(b' ');
        output.extend_from_slice(comment);
        output.push(b'\n');
    }
    output
}

/// `trim()`'s characters.
fn trim(s: &[u8]) -> &[u8] {
    let is_space = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | 0x0b);
    let start = s.iter().position(|b| !is_space(b)).unwrap_or(s.len());
    let end = s
        .iter()
        .rposition(|b| !is_space(b))
        .map_or(start, |e| e + 1);
    &s[start..end.max(start)]
}

fn replace_double_pipes(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i..].starts_with(b"||") {
            out.push(b'|');
            i += 2;
        } else {
            out.push(s[i]);
            i += 1;
        }
    }
    out
}

/// `getStandardRules($id)`: the plural forms, or none when a part is an
/// explicit interval rule.
fn get_standard_rules(id: &[u8]) -> Result<Vec<Vec<u8>>, Error> {
    // Partly copied from TranslatorTrait::trans.
    let parts = if pcre(&ONLY_PIPES)?
        .is_match(id)
        .map_err(|e| match_error(&e))?
    {
        id.split(|b| *b == b'|').map(<[u8]>::to_vec).collect()
    } else {
        match_all(pcre(&PART)?, id)?
    };

    let interval = pcre(&INTERVAL)?;
    let mut standard_rules = Vec::new();
    for part in parts {
        let part = trim(&replace_double_pipes(&part)).to_vec();
        if interval.is_match(&part).map_err(|e| match_error(&e))? {
            // Explicit rule is not a standard rule.
            return Ok(Vec::new());
        }
        standard_rules.push(part);
    }
    Ok(standard_rules)
}

fn line(output: &mut Vec<u8>, head: &[u8], text: &[u8]) {
    output.extend_from_slice(head);
    output.extend_from_slice(b" \"");
    output.extend_from_slice(&addcslashes_po(text));
    output.extend_from_slice(b"\"\n");
}

/// `PoFileDumper`.
#[derive(Debug, Clone)]
pub struct PoFileDumper {
    relative_path_template: String,
}

impl Default for PoFileDumper {
    fn default() -> Self {
        Self {
            relative_path_template: DEFAULT_RELATIVE_PATH_TEMPLATE.to_owned(),
        }
    }
}

relative_path_template!(PoFileDumper);

impl PoFileDumper {
    /// `new PoFileDumper()`.
    pub fn new() -> Self {
        Self::default()
    }
}

impl FileDumper for PoFileDumper {
    fn format_catalogue(
        &self,
        messages: &MessageCatalogue,
        domain: &[u8],
        _options: &PhpArray,
    ) -> Result<Vec<u8>, Error> {
        let mut output = b"msgid \"\"\n".to_vec();
        output.extend_from_slice(b"msgstr \"\"\n");
        output.extend_from_slice(b"\"Content-Type: text/plain; charset=UTF-8\\n\"\n");
        output.extend_from_slice(b"\"Content-Transfer-Encoding: 8bit\\n\"\n");
        output.extend_from_slice(b"\"Language: ");
        output.extend_from_slice(messages.get_locale().as_bytes());
        output.extend_from_slice(b"\\n\"\n");
        output.push(b'\n');

        let mut new_line = false;
        let is_intl_domain = domain.ends_with(INTL_DOMAIN_SUFFIX.as_bytes());
        for (source, target) in messages.all(Some(domain)).iter() {
            if new_line {
                output.push(b'\n');
            } else {
                new_line = true;
            }
            let source = source.bytes().into_owned();
            let target = target
                .to_php_string()
                .unwrap_or_default()
                .as_bytes()
                .to_vec();
            let metadata = messages.get_metadata(&source, domain);
            let entry = |name: &str| match &metadata {
                Value::Array(m) => m
                    .get(&php_value::Key::from(name))
                    .filter(|v| !matches!(v, Value::Null))
                    .cloned(),
                _ => None,
            };
            if let Some(comments) = entry("comments") {
                output.extend_from_slice(&format_comments(&strings(&comments), ""));
            }
            if let Some(flags) = entry("flags") {
                output.extend_from_slice(&format_comments(&[strings(&flags).join(&b',')], ","));
            }
            if let Some(sources) = entry("sources") {
                output.extend_from_slice(&format_comments(&[strings(&sources).join(&b' ')], ":"));
            }

            // in an ICU domain the pipe is an ordinary character, pluralization is expressed by the message itself
            let (source_rules, target_rules) = if is_intl_domain {
                (Vec::new(), Vec::new())
            } else {
                (get_standard_rules(&source)?, get_standard_rules(&target)?)
            };
            if source_rules.len() == 2 && !target_rules.is_empty() {
                line(&mut output, b"msgid", &source_rules[0]);
                line(&mut output, b"msgid_plural", &source_rules[1]);
                for (i, target_rule) in target_rules.iter().enumerate() {
                    line(&mut output, format!("msgstr[{i}]").as_bytes(), target_rule);
                }
            } else {
                line(&mut output, b"msgid", &source);
                line(&mut output, b"msgstr", &target);
            }
        }

        Ok(output)
    }

    fn get_extension(&self) -> &'static str {
        "po"
    }

    fn relative_path_template(&self) -> &str {
        &self.relative_path_template
    }
}
