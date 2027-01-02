//! Port of Symfony\Component\Translation\Loader\PoFileLoader.php: gettext
//! `.po` files. Fuzzy entries are skipped, contexts go to the metadata of
//! their message (an id that is there with two contexts is refused), plural
//! forms are joined with `|` (a missing form is `-`), and ids, contexts and
//! translations are unescaped with `stripcslashes()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Loader/PoFileLoader.php

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::double_pipes;
use super::file_loader::{FileLoader, contents, load_file};
use super::xliff_file_loader::LoaderInterface;
use crate::exception::{Class, Error};
use crate::message_catalogue::MessageCatalogue;
use crate::php::stripcslashes;

/// `PoFileLoader`.
#[derive(Clone, Copy, Debug, Default)]
pub struct PoFileLoader;

/// `$item['translated']`: `null`, a string, or the `msgstr[n]` forms.
#[derive(Debug, Default)]
enum Translated {
    #[default]
    Null,
    Single(Vec<u8>),
    Plural(BTreeMap<i64, Vec<u8>>, Option<i64>),
}

/// `$item`.
#[derive(Debug, Default)]
struct Item {
    singular: Option<Vec<u8>>,
    plural: Option<Vec<u8>>,
    /// The last id key written (`end($item['ids'])`).
    last_id: Option<bool>,
    translated: Translated,
    context: Option<Vec<u8>>,
}

impl Item {
    fn has_ids(&self) -> bool {
        self.singular.is_some() || self.plural.is_some()
    }
}

/// `trim()`'s default characters.
fn trim(s: &[u8]) -> &[u8] {
    let is_space = |b: &u8| b" \t\n\r\0\x0B".contains(b);
    let start = s.iter().position(|b| !is_space(b)).unwrap_or(s.len());
    let end = s
        .iter()
        .rposition(|b| !is_space(b))
        .map_or(start, |e| e + 1);
    &s[start..end.max(start)]
}

/// `substr($line, $start, -1)`.
fn inner(line: &[u8], start: usize) -> Vec<u8> {
    if line.len() <= start + 1 {
        return Vec::new();
    }
    line[start..line.len() - 1].to_vec()
}

/// `(int) substr($line, 7, 1)`.
fn plural_index(line: &[u8]) -> i64 {
    line.get(7)
        .filter(|b| b.is_ascii_digit())
        .map_or(0, |b| i64::from(b - b'0'))
}

/// `fgets()`: the lines with their `\n`; `while ($line = fgets(...))`
/// stops at a line that is `"0"` (falsy), as PHP does.
fn lines(data: &[u8]) -> impl Iterator<Item = &[u8]> {
    data.split_inclusive(|&b| b == b'\n')
        .take_while(|line| *line != b"0")
}

/// What a file holds: `loadResource()`'s messages, `$metadata` and
/// `$contexts`.
#[derive(Debug, Default)]
struct Loaded {
    messages: PhpArray,
    metadata: PhpArray,
    contexts: PhpArray,
}

/// The loader during one `load()`, with the metadata of its messages.
#[derive(Debug, Default)]
struct Loading {
    metadata: Mutex<PhpArray>,
}

impl FileLoader for Loading {
    fn load_resource(&self, _resource: &[u8], path: &Path) -> Result<Value, Error> {
        let loaded = Loaded::parse(&contents(path))?;
        *self.metadata.lock().unwrap_or_else(PoisonError::into_inner) = loaded.metadata;
        Ok(Value::Array(loaded.messages))
    }
}

impl LoaderInterface for PoFileLoader {
    fn load(
        &self,
        resource: &[u8],
        locale: &[u8],
        domain: &[u8],
    ) -> Result<MessageCatalogue, Error> {
        let loading = Loading::default();
        let catalogue = load_file(&loading, resource, locale, domain)?;
        let metadata = loading
            .metadata
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        for (id, metadata) in metadata.iter() {
            catalogue.set_metadata(&id.bytes(), metadata.clone(), domain);
        }
        Ok(catalogue)
    }
}

impl Loaded {
    /// `loadResource()`, of the file's content.
    fn parse(data: &[u8]) -> Result<Self, Error> {
        let mut messages = Self::default();
        let mut item = Item::default();
        let mut flags: Vec<Vec<u8>> = Vec::new();

        for line in lines(data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(data)) {
            let line = trim(line);
            if line.is_empty() || line.starts_with(b"#~") {
                // Whitespace or an obsolete entry indicates that the current item is done
                save_item(&mut messages, &mut item, &mut flags)?;
            } else if line.starts_with(b"#,") {
                // flags belong to the next entry, so the previous one ends here
                if !matches!(item.translated, Translated::Null) {
                    save_item(&mut messages, &mut item, &mut flags)?;
                }
                flags.extend(line[2..].split(|&b| b == b',').map(|f| trim(f).to_vec()));
            } else if line.starts_with(b"msgctxt \"") {
                if !matches!(item.translated, Translated::Null) {
                    save_item(&mut messages, &mut item, &mut flags)?;
                }
                item.context = Some(inner(line, 9));
            } else if line.starts_with(b"msgid \"") {
                // We start a new msg so save previous
                if item.has_ids() {
                    save_item(&mut messages, &mut item, &mut flags)?;
                }
                item.singular = Some(inner(line, 7));
                item.last_id = Some(false);
            } else if line.starts_with(b"msgstr \"") {
                item.translated = Translated::Single(inner(line, 8));
            } else if line[0] == b'"' {
                let text = inner(line, 1);
                // `isset($item['translated'])`
                if matches!(item.translated, Translated::Null) {
                    if item.has_ids() {
                        // `end($item['ids'])`: the last id written
                        let target = if item.last_id == Some(true) {
                            &mut item.plural
                        } else {
                            &mut item.singular
                        };
                        target.get_or_insert_with(Vec::new).extend_from_slice(&text);
                    } else {
                        item.context
                            .get_or_insert_with(Vec::new)
                            .extend_from_slice(&text);
                    }
                } else {
                    match &mut item.translated {
                        Translated::Single(s) => s.extend_from_slice(&text),
                        Translated::Plural(forms, last) => {
                            if let Some(last) = last
                                && let Some(form) = forms.get_mut(last)
                            {
                                form.extend_from_slice(&text);
                            }
                        }
                        Translated::Null => {}
                    }
                }
            } else if line.starts_with(b"msgid_plural \"") {
                item.plural = Some(inner(line, 14));
                item.last_id = Some(true);
            } else if line.starts_with(b"msgstr[") {
                let size = line.iter().position(|&b| b == b']').unwrap_or(line.len());
                let index = plural_index(line);
                let value = if line.len() > size + 3 {
                    line[size + 3..line.len() - 1].to_vec()
                } else {
                    Vec::new()
                };
                match &mut item.translated {
                    Translated::Plural(forms, last) => {
                        forms.insert(index, value);
                        *last = Some(index);
                    }
                    other => {
                        // `(array) $item['translated']`
                        let mut forms = match std::mem::take(other) {
                            Translated::Single(first) => BTreeMap::from([(0, first)]),
                            _ => BTreeMap::new(),
                        };
                        forms.insert(index, value);
                        *other = Translated::Plural(forms, Some(index));
                    }
                }
            }
        }
        // save last item
        save_item(&mut messages, &mut item, &mut flags)?;
        Ok(messages)
    }
}

/// `saveItem()`.
fn save_item(
    messages: &mut Loaded,
    item: &mut Item,
    flags: &mut Vec<Vec<u8>>,
) -> Result<(), Error> {
    if !flags.iter().any(|f| f == b"fuzzy") {
        add_message(messages, item)?;
    }
    *item = Item::default();
    flags.clear();
    Ok(())
}

/// The error of an id that is there with other contexts.
fn ambiguous(id: &[u8], first: Option<&[u8]>, second: Option<&[u8]>) -> Error {
    let mut message = b"The \"".to_vec();
    message.extend_from_slice(id);
    if let (Some(first), Some(second)) = (first, second) {
        message.extend_from_slice(b"\" message is defined twice with different contexts (\"");
        message.extend_from_slice(first);
        message.extend_from_slice(b"\" and \"");
        message.extend_from_slice(second);
        message.extend_from_slice(
            b"\"), which is not supported because contexts are ignored in message keys.",
        );
    } else {
        message.extend_from_slice(b"\" message is defined both with and without a context, which is not supported because contexts are ignored in message keys.");
    }
    Error::new(Class::InvalidResource, message)
}

/// `addMessage()`.
fn add_message(loaded: &mut Loaded, item: &Item) -> Result<(), Error> {
    // `isset($item['ids']['singular'][0])`
    let Some(singular) = item.singular.as_ref().filter(|s| !s.is_empty()) else {
        return Ok(());
    };
    let mut id = stripcslashes(singular);
    if let Some(plural) = &item.plural {
        id = double_pipes(&id);
        id.push(b'|');
        id.extend_from_slice(&double_pipes(&stripcslashes(plural)));
    }
    let translation = |form: &[u8]| {
        let form = stripcslashes(form);
        if item.plural.is_some() {
            double_pipes(&form)
        } else {
            form
        }
    };
    // `(array) $item['translated']`, sorted by index, the missing
    // indexes up to the last one filled with '-'
    let translated: BTreeMap<i64, Vec<u8>> = match &item.translated {
        Translated::Null => BTreeMap::new(),
        Translated::Single(s) => BTreeMap::from([(0, s.clone())]),
        Translated::Plural(forms, _) => forms.clone(),
    };
    let count = translated.keys().next_back().copied().unwrap_or(0);
    let mut joined = Vec::new();
    for index in 0..=count.max(0) {
        if index > 0 {
            joined.push(b'|');
        }
        match translated.get(&index) {
            Some(form) => joined.extend_from_slice(&translation(form)),
            None => joined.push(b'-'),
        }
    }

    let key = Key::from_bytes(&id);
    let context = item.context.as_deref().map(stripcslashes);
    if let Some(first) = loaded.contexts.get(&key) {
        let first = match first {
            Value::String(first) => Some(first.as_bytes()),
            _ => None,
        };
        if first != context.as_deref() {
            return Err(ambiguous(&id, first, context.as_deref()));
        }
    }
    let context = context.map_or(Value::Null, Value::string);
    loaded.contexts.insert(key.clone(), context.clone());

    loaded.messages.insert(key.clone(), Value::string(joined));

    if !context.is_null() {
        let metadata = PhpArray::from_iter([(Key::from("context"), context)]);
        loaded.metadata.insert(key, Value::Array(metadata));
    }
    Ok(())
}
