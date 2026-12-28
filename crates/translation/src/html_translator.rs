//! Port of Symfony\Component\Translation\HtmlTranslator.php: translates
//! messages into HTML. The tags of a message are rendered as the HTML
//! elements given for them, everything else is escaped.
//!
//! `method_exists($translator, 'getGlobalParameters')` is said by the
//! caller: [`HtmlTranslator::new`] takes a translator that may have them,
//! [`HtmlTranslator::with_translator`] another translator, whose global
//! parameters [`HtmlTranslator::with_global_parameters`] gives.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation HtmlTranslator.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::html::{
    Doctype, InvalidUtf8, Quotes, html_entity_decode, htmlspecialchars_with,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_translation_contracts::translatable_object::TranslatableObject;
use symfony_translation_contracts::{TranslatableInterface, TranslatorInterface};

use crate::data_collector_translator::TranslatorBag;
use crate::exception::Class;
use crate::translatable_message::TranslatableMessage;

/// `self::VOID_ELEMENTS`.
const VOID_ELEMENTS: [&str; 13] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];
/// `self::RAW_TEXT_ELEMENTS`.
const RAW_TEXT_ELEMENTS: [&str; 8] = [
    "script",
    "style",
    "iframe",
    "noembed",
    "noframes",
    "noscript",
    "xmp",
    "plaintext",
];

type GlobalParameters = dyn Fn() -> PhpArray + Send + Sync;

/// `HtmlTranslator`.
pub struct HtmlTranslator {
    translator: Arc<dyn TranslatorInterface>,
    global_parameters: Option<Box<GlobalParameters>>,
    charset: String,
}

impl fmt::Debug for HtmlTranslator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HtmlTranslator")
            .field("charset", &self.charset)
            .finish_non_exhaustive()
    }
}

/// A tag's opening and closing HTML.
struct Wrapper {
    name: Vec<u8>,
    open: Vec<u8>,
    close: Vec<u8>,
}

/// A tag of a message.
#[expect(
    clippy::struct_excessive_bools,
    reason = "a tag may have a slash on each side of its name"
)]
struct Tag<'t> {
    /// Where it starts and ends in the message.
    start: usize,
    end: usize,
    closing: bool,
    self_closing: bool,
    wrapper: &'t Wrapper,
}

impl HtmlTranslator {
    /// `new HtmlTranslator($translator)`.
    pub fn new(translator: Arc<dyn TranslatorBag>) -> Self {
        let bag = Arc::clone(&translator);
        Self::with_translator(translator)
            .with_global_parameters(move || bag.get_global_parameters().unwrap_or_default())
    }

    /// `new HtmlTranslator($translator)` of a translator without a
    /// `getGlobalParameters()` method, such as `IdentityTranslator`.
    pub fn with_translator(translator: Arc<dyn TranslatorInterface>) -> Self {
        Self {
            translator,
            global_parameters: None,
            charset: "UTF-8".to_owned(),
        }
    }

    /// The translator's `getGlobalParameters()` method.
    #[must_use]
    pub fn with_global_parameters(
        mut self,
        get_global_parameters: impl Fn() -> PhpArray + Send + Sync + 'static,
    ) -> Self {
        self.global_parameters = Some(Box::new(get_global_parameters));
        self
    }

    /// The constructor's `$charset`.
    #[must_use]
    pub fn with_charset(mut self, charset: &str) -> Self {
        charset.clone_into(&mut self.charset);
        self
    }

    /// `trans($id, $tags, $parameters, $domain, $locale)`: `$tags` holds,
    /// for each tag name used in the message, the HTML element (`tag`, and
    /// `attr` or not) or the list of nested HTML elements from the
    /// outermost to the innermost.
    ///
    /// # Errors
    ///
    /// The component's `InvalidArgumentException` when a tag is not a valid
    /// HTML element definition, or what the translator throws.
    pub fn trans(
        &self,
        id: &[u8],
        tags: &PhpArray,
        parameters: &PhpArray,
        domain: Option<&str>,
        locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        let mut wrappers = Vec::new();
        for (name, elements) in tags.iter() {
            wrappers.push(self.build_wrapper(name, elements)?);
        }

        let mut parameters = parameters.clone();
        if let Some(global_parameters) = &self.global_parameters {
            parameters.union(&global_parameters());
        }

        let keys: Vec<Key> = parameters.keys().cloned().collect();
        for key in keys {
            let value = parameters.get(&key).cloned().unwrap_or_default();
            let text = if let Some(translatable) = translatable(&value) {
                Some(translatable.trans(self.translator.as_ref(), locale)?)
            } else {
                match &value {
                    Value::String(text) => Some(text.clone()),
                    // `$value instanceof \Stringable`
                    Value::Object(object) => object.to_php_string(),
                    _ => None,
                }
            };
            if let Some(text) = text {
                parameters.insert(key, Value::string(self.escape(text.as_bytes(), true)?));
            }
        }

        let translated = self
            .translator
            .trans(Some(id), &parameters, domain, locale)?;

        let html = match self.replace_tags(translated.as_bytes(), &wrappers)? {
            Some(html) => html,
            None => self.escape(translated.as_bytes(), false)?,
        };
        Ok(PhpString::new(html))
    }

    /// `buildWrapper($name, $elements)`.
    fn build_wrapper(&self, name: &Key, elements: &Value) -> Result<Wrapper, Thrown> {
        let text = name.bytes().into_owned();
        if !matches!(name, Key::Str(_)) || !is_tag_name(&text, b"_-") {
            return Err(invalid(&[
                b"The \"",
                &text,
                b"\" tag name must start with a letter and only contain letters, digits, \"_\" and \"-\".",
            ]));
        }

        // a single element, or an invalid value (including an empty list) that the loop rejects
        let elements: Vec<Value> = match elements {
            Value::Array(list) if !list.is_empty() && list.is_list() => {
                list.values().cloned().collect()
            }
            element => vec![element.clone()],
        };

        let mut wrapper = Wrapper {
            name: text,
            open: Vec::new(),
            close: Vec::new(),
        };
        for element in &elements {
            self.add_element(&mut wrapper, element)?;
        }
        Ok(wrapper)
    }

    /// One element of a tag.
    fn add_element(&self, wrapper: &mut Wrapper, element: &Value) -> Result<(), Thrown> {
        let name = wrapper.name.as_slice();
        let Some((tag, attributes)) = element_of(element) else {
            return Err(invalid(&[
                b"The \"",
                name,
                b"\" tag must be an array with a \"tag\" key and an optional \"attr\" key, or a non-empty list of such arrays.",
            ]));
        };
        let tag = tag.as_bytes();

        if !is_tag_name(tag, b"-") {
            return Err(invalid(&[
                b"The \"",
                name,
                b"\" tag has an invalid HTML tag name \"",
                tag,
                b"\".",
            ]));
        }

        let is_one_of = |elements: &[&str]| {
            elements
                .iter()
                .any(|element| tag.eq_ignore_ascii_case(element.as_bytes()))
        };
        if is_one_of(&RAW_TEXT_ELEMENTS) {
            return Err(invalid(&[
                b"The \"",
                name,
                b"\" tag cannot use the \"",
                tag,
                b"\" HTML element as its content is not escaped.",
            ]));
        }

        let mut open = vec![b'<'];
        open.extend_from_slice(tag);
        for (attribute, value) in attributes.iter() {
            self.add_attribute(&mut open, name, attribute, value)?;
        }
        open.push(b'>');
        wrapper.open.append(&mut open);

        if !is_one_of(&VOID_ELEMENTS) {
            wrapper.close = [b"</", tag, b">", wrapper.close.as_slice()].concat();
        }
        Ok(())
    }

    /// One attribute of an element.
    fn add_attribute(
        &self,
        open: &mut Vec<u8>,
        name: &[u8],
        attribute: &Key,
        value: &Value,
    ) -> Result<(), Thrown> {
        let text = attribute.bytes();
        if !matches!(attribute, Key::Str(_)) || !is_attribute_name(&text) {
            return Err(invalid(&[
                b"The \"",
                name,
                b"\" tag has an invalid attribute name \"",
                &text,
                b"\".",
            ]));
        }

        let string = match value {
            Value::Null | Value::Bool(false) => return Ok(()),
            Value::Bool(true) => {
                open.push(b' ');
                open.extend_from_slice(&text);
                return Ok(());
            }
            Value::Array(_) | Value::Resource(_) => None,
            Value::Object(object) => object.to_php_string(),
            value => value.to_php_string(),
        };
        let Some(string) = string else {
            return Err(invalid(&[
                b"The \"",
                &text,
                b"\" attribute of the \"",
                name,
                b"\" tag must be a scalar, a stringable object or null, \"",
                value.debug_type().as_bytes(),
                b"\" given.",
            ]));
        };

        open.push(b' ');
        open.extend_from_slice(&text);
        open.extend_from_slice(b"=\"");
        open.extend_from_slice(&self.escape(string.as_bytes(), true)?);
        open.push(b'"');
        Ok(())
    }

    /// `replaceTags($translated, $wrappers)`: the HTML, or `None` when the
    /// message tags are not balanced.
    fn replace_tags(
        &self,
        translated: &[u8],
        wrappers: &[Wrapper],
    ) -> Result<Option<Vec<u8>>, Thrown> {
        if wrappers.is_empty() {
            return Ok(None);
        }

        let mut html = Vec::new();
        let mut opened: Vec<&[u8]> = Vec::new();
        let mut position = 0;
        while let Some(tag) = next_tag(translated, position, wrappers) {
            html.extend(self.escape(&translated[position..tag.start], false)?);
            position = tag.end;

            let Wrapper { name, open, close } = tag.wrapper;
            if tag.closing {
                if tag.self_closing || opened.pop() != Some(name.as_slice()) {
                    return Ok(None);
                }
                html.extend_from_slice(close);
            } else {
                html.extend_from_slice(open);
                if tag.self_closing || close.is_empty() {
                    html.extend_from_slice(close);
                } else {
                    opened.push(name);
                }
            }
        }
        html.extend(self.escape(&translated[position..], false)?);

        Ok(opened.is_empty().then_some(html))
    }

    /// `htmlspecialchars($text, ENT_QUOTES | ENT_SUBSTITUTE,
    /// $this->charset, $double_encode)`, as PHP 8.4.27 answers. A charset
    /// that PHP does not know is read as UTF-8 (PHP warns); the East Asian
    /// ones are refused.
    ///
    /// # Errors
    ///
    /// PHP's `ValueError` for an East Asian charset.
    pub fn escape(&self, text: &[u8], double_encode: bool) -> Result<Vec<u8>, Thrown> {
        let single_byte = match self.charset.to_ascii_lowercase().as_str() {
            "iso-8859-1" | "iso8859-1" | "iso-8859-5" | "iso8859-5" | "iso-8859-15"
            | "iso8859-15" | "windows-1252" | "cp1252" | "1252" | "windows-1251" | "win-1251"
            | "cp1251" | "cp866" | "ibm866" | "866" | "koi8-r" | "koi8-ru" | "koi8r"
            | "macroman" => true,
            "big5" | "950" | "gb2312" | "936" | "big5-hkscs" | "shift_jis" | "sjis"
            | "sjis-win" | "cp932" | "932" | "euc-jp" | "eucjp" | "eucjp-win" => {
                return Err(Thrown::new(
                    Class::Logic.name(),
                    format!(
                        "Not supported by this port: HTML in the \"{}\" charset.",
                        self.charset
                    ),
                    0,
                ));
            }
            _ => false,
        };

        let mut html = Vec::with_capacity(text.len());
        let mut rest = text;
        while !rest.is_empty() {
            // the text up to the next reference that is kept
            let kept = if double_encode {
                None
            } else {
                (0..rest.len()).find_map(|at| Some((at, reference(&rest[at..])?)))
            };
            let (end, length) = kept.unwrap_or((rest.len(), 0));
            if single_byte {
                for &byte in &rest[..end] {
                    if byte.is_ascii() {
                        html.extend(escape_utf8(&[byte]));
                    } else {
                        html.push(byte);
                    }
                }
            } else {
                html.extend(escape_utf8(&rest[..end]));
            }
            html.extend_from_slice(&rest[end..end + length]);
            rest = &rest[end + length..];
        }
        Ok(html)
    }
}

/// `htmlspecialchars($text, ENT_QUOTES | ENT_SUBSTITUTE, 'UTF-8')`.
fn escape_utf8(text: &[u8]) -> Vec<u8> {
    htmlspecialchars_with(
        text,
        Quotes::Both,
        InvalidUtf8::Substitute,
        Doctype::Html401,
    )
}

/// The length of the character reference at the start of `text` that a
/// false `$double_encode` keeps: a named one of HTML 4.01, or a number up
/// to U+10FFFF.
fn reference(text: &[u8]) -> Option<usize> {
    let body = text.strip_prefix(b"&")?;
    let end = body
        .iter()
        .position(|&b| !b.is_ascii_alphanumeric() && b != b'#')
        .filter(|&end| body[end] == b';')?;
    let length = end + 2;
    let Some(number) = body[..end].strip_prefix(b"#") else {
        return (html_entity_decode(&text[..length]) != text[..length]).then_some(length);
    };
    let (digits, radix) = match number {
        [b'x' | b'X', digits @ ..] => (digits, 16),
        digits => (digits, 10),
    };
    if digits.is_empty() {
        return None;
    }
    let mut code: u32 = 0;
    for &digit in digits {
        code = code
            .checked_mul(radix)?
            .checked_add(char::from(digit).to_digit(radix)?)?;
    }
    (code <= 0x0010_ffff).then_some(length)
}

/// `/^[a-zA-Z][a-zA-Z0-9…]*$/D`, with `others` for the dots.
fn is_tag_name(name: &[u8], others: &[u8]) -> bool {
    name.first().is_some_and(u8::is_ascii_alphabetic)
        && name
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || others.contains(b))
}

/// `/^[^\s"\'>\/=\x00-\x1F\x7F]+$/D`.
fn is_attribute_name(name: &[u8]) -> bool {
    !name.is_empty()
        && !name
            .iter()
            .any(|&b| b.is_ascii_control() || matches!(b, b' ' | b'"' | b'\'' | b'>' | b'/' | b'='))
}

/// `$element['tag']` and `$element['attr'] ?? []` of a valid definition.
fn element_of(element: &Value) -> Option<(PhpString, PhpArray)> {
    let Value::Array(element) = element else {
        return None;
    };
    let Some(Value::String(tag)) = element.get(&Key::from("tag")) else {
        return None;
    };
    let attributes = match element.get(&Key::from("attr")) {
        None | Some(Value::Null) => PhpArray::new(),
        Some(Value::Array(attributes)) => attributes.clone(),
        Some(_) => return None,
    };
    element
        .keys()
        .all(|key| matches!(key.bytes().as_ref(), b"tag" | b"attr"))
        .then(|| (tag.clone(), attributes))
}

/// The value as a `TranslatableInterface`, when it is one.
fn translatable(value: &Value) -> Option<Arc<dyn TranslatableInterface>> {
    TranslatableObject::of(value)
        .or_else(|| TranslatableMessage::of(value).map(|m| m as Arc<dyn TranslatableInterface>))
}

/// PCRE's `\s*` at the start of `text`, left out.
fn skip_space(text: &[u8]) -> &[u8] {
    let end = text
        .iter()
        .position(|b| !b" \t\n\x0b\x0c\r".contains(b))
        .unwrap_or(text.len());
    &text[end..]
}

/// The text without `slash`, and whether it was there.
fn slash(text: &[u8]) -> (bool, &[u8]) {
    text.strip_prefix(b"/")
        .map_or((false, text), |after| (true, after))
}

/// The next match of `#<(/?)(name|…)\s*(/?)>#` from `position`: at one
/// place, the first name that matches in the order of `$tags`.
fn next_tag<'t>(text: &[u8], position: usize, wrappers: &'t [Wrapper]) -> Option<Tag<'t>> {
    (position..text.len()).find_map(|start| {
        let (closing, after) = slash(text[start..].strip_prefix(b"<")?);
        wrappers.iter().find_map(|wrapper| {
            let after = after.strip_prefix(wrapper.name.as_slice())?;
            let (self_closing, after) = slash(skip_space(after));
            let after = after.strip_prefix(b">")?;
            Some(Tag {
                start,
                end: text.len() - after.len(),
                closing,
                self_closing,
                wrapper,
            })
        })
    })
}

/// The component's `InvalidArgumentException`.
fn invalid(message: &[&[u8]]) -> Thrown {
    Thrown::new(
        Class::InvalidArgument.name(),
        message.concat().as_slice(),
        0,
    )
}
