//! Port of Symfony\Component\Translation\PseudoLocalizationTranslator.php:
//! a translator that changes the translations of the translator it
//! decorates so that untranslated or cut text stands out (accented
//! letters, added `~` words, brackets), and that can leave HTML tags and
//! attributes as they are.
//!
//! The HTML is parsed by php2rust-dom-html (`DOMDocument::loadHTML()` on
//! libxml 2.9.14), which loads no external entity. `mt_rand()` is
//! php2rust-value's, so `mt_srand()` gives PHP's words. A translation that
//! is not UTF-8 is refused when `parse_html` is on (PHP would encode it
//! byte by byte as UTF-8 all the same).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation PseudoLocalizationTranslator.php

use std::cmp::Reverse;
use std::fmt;
use std::fmt::Write as _;
use std::sync::Arc;

use php2rs_compatibility_tools::dom_html::{Document, Kind, NodeId, load_html};
use php2rs_compatibility_tools::value::random::mt_rand_range;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown};
use symfony_translation_contracts::TranslatorInterface;

use crate::data_collector_translator::TranslatorBag;
use crate::exception::Class;
use crate::message_catalogue::MessageCatalogue;

/// `self::EXPANSION_CHARACTER`.
const EXPANSION_CHARACTER: u8 = b'~';
/// `self::VOID_ELEMENTS`.
const VOID_ELEMENTS: [&str; 13] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];

/// The options of `new PseudoLocalizationTranslator($translator,
/// $options)`; `None` is a missing key (upstream's default).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Options {
    /// `accents`, default `true`.
    pub accents: Option<bool>,
    /// `expansion_factor`, default `1.0`; at least `1.0`.
    pub expansion_factor: Option<f64>,
    /// `brackets`, default `true`.
    pub brackets: Option<bool>,
    /// `parse_html`, default `false`.
    pub parse_html: Option<bool>,
    /// `localizable_html_attributes`, default `[]`.
    pub localizable_html_attributes: Option<Vec<String>>,
}

/// The decorated translator.
enum Wrapped {
    /// One that is a `TranslatorBagInterface`.
    Bag(Arc<dyn TranslatorBag>),
    /// One that is not, with its PHP class name.
    Plain {
        translator: Arc<dyn TranslatorInterface>,
        class: String,
    },
}

/// `[$visible, $localizable, $text]`.
type Part = (bool, bool, Vec<u8>);

/// `PseudoLocalizationTranslator`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's four boolean options, as its properties"
)]
pub struct PseudoLocalizationTranslator {
    translator: Wrapped,
    accents: bool,
    expansion_factor: f64,
    brackets: bool,
    parse_html: bool,
    localizable_html_attributes: Vec<String>,
}

impl fmt::Debug for PseudoLocalizationTranslator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PseudoLocalizationTranslator")
            .field("accents", &self.accents)
            .field("expansion_factor", &self.expansion_factor)
            .field("brackets", &self.brackets)
            .field("parse_html", &self.parse_html)
            .finish_non_exhaustive()
    }
}

impl PseudoLocalizationTranslator {
    /// `new PseudoLocalizationTranslator($translator, $options)` with a
    /// translator that is a `TranslatorBagInterface`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for an expansion factor below 1.
    pub fn new(translator: Arc<dyn TranslatorBag>, options: Options) -> Result<Self, Thrown> {
        Self::build(Wrapped::Bag(translator), options)
    }

    /// `new PseudoLocalizationTranslator($translator, $options)` with a
    /// translator that is not a `TranslatorBagInterface`, such as
    /// `IdentityTranslator`; `class` is its PHP class, for the messages
    /// of [`Self::get_catalogue`].
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for an expansion factor below 1.
    pub fn with_translator(
        translator: Arc<dyn TranslatorInterface>,
        class: &str,
        options: Options,
    ) -> Result<Self, Thrown> {
        Self::build(
            Wrapped::Plain {
                translator,
                class: class.to_owned(),
            },
            options,
        )
    }

    fn build(translator: Wrapped, options: Options) -> Result<Self, Thrown> {
        let accents = options.accents.unwrap_or(true);
        let expansion_factor = options.expansion_factor.unwrap_or(1.0);
        if 1.0 > expansion_factor {
            return Err(Thrown::new(
                "InvalidArgumentException",
                "The expansion factor must be greater than or equal to 1.",
                0,
            ));
        }
        let mut parse_html = options.parse_html.unwrap_or(false);
        #[expect(
            clippy::float_cmp,
            reason = "upstream's `1.0 === $this->expansionFactor`"
        )]
        if parse_html && !accents && expansion_factor == 1.0 {
            parse_html = false;
        }
        Ok(Self {
            translator,
            accents,
            expansion_factor,
            brackets: options.brackets.unwrap_or(true),
            parse_html,
            localizable_html_attributes: options.localizable_html_attributes.unwrap_or_default(),
        })
    }

    /// `getCatalogue($locale)`.
    ///
    /// # Errors
    ///
    /// The translator is not a `TranslatorBagInterface` (a
    /// `LogicException`), or its own errors.
    pub fn get_catalogue(&self, locale: Option<&str>) -> Result<MessageCatalogue, Thrown> {
        match &self.translator {
            Wrapped::Bag(translator) => translator.get_catalogue(locale),
            Wrapped::Plain { class, .. } => Err(not_a_bag("getCatalogue", class)),
        }
    }

    /// `getCatalogues()`.
    ///
    /// # Errors
    ///
    /// The translator is not a `TranslatorBagInterface` (a
    /// `LogicException`).
    pub fn get_catalogues(&self) -> Result<Vec<MessageCatalogue>, Thrown> {
        match &self.translator {
            Wrapped::Bag(translator) => Ok(translator.get_catalogues()),
            Wrapped::Plain { class, .. } => Err(not_a_bag("getCatalogues", class)),
        }
    }

    /// `getGlobalParameters()`: the translator's, or none.
    pub fn get_global_parameters(&self) -> PhpArray {
        match &self.translator {
            Wrapped::Bag(translator) => translator.get_global_parameters().unwrap_or_default(),
            Wrapped::Plain { .. } => PhpArray::new(),
        }
    }

    fn inner(&self) -> &dyn TranslatorInterface {
        match &self.translator {
            Wrapped::Bag(translator) => translator.as_ref(),
            Wrapped::Plain { translator, .. } => translator.as_ref(),
        }
    }

    /// `getParts($originalTrans)`.
    fn get_parts(&self, original_trans: &[u8]) -> Result<Vec<Part>, Thrown> {
        if !self.parse_html {
            return Ok(vec![(true, true, original_trans.to_vec())]);
        }

        let Ok(text) = std::str::from_utf8(original_trans) else {
            return Err(Thrown::new(
                Class::Logic.name(),
                "Not supported by this port: parse_html of a translation that is not UTF-8.",
                0,
            ));
        };
        // mb_encode_numericentity($originalTrans, [0x80, 0x10FFFF, 0,
        // 0x1FFFFF], 'UTF-8').
        let mut html = String::from("<trans>");
        for c in text.chars() {
            if c.is_ascii() {
                html.push(c);
            } else {
                let _ = write!(html, "&#{};", u32::from(c));
            }
        }
        html.push_str("</trans>");

        // The source is ASCII and not empty, so libxml reads it.
        let dom = load_html(html.as_bytes())
            .map_err(|e| Thrown::new(Class::Logic.name(), e.to_string(), 0))?;

        // $dom->childNodes->item(1)->childNodes->item(0)->childNodes->item(0)
        let trans = [1, 0, 0].iter().try_fold(0, |node, &at| {
            dom.children(node)
                .get(at)
                .copied()
                .ok_or_else(|| Thrown::new("Error", "Call to a member function item() on null", 0))
        })?;
        let mut parts = Vec::new();
        self.parse_node(&dom, trans, &mut parts);
        Ok(parts)
    }

    /// `parseNode($node, $parts)`.
    fn parse_node(&self, dom: &Document, node: NodeId, parts: &mut Vec<Part>) {
        for &child in dom.children(node) {
            let Kind::Element { name, attributes } = dom.kind(child) else {
                parts.push((true, true, node_value(dom.kind(child))));
                continue;
            };

            parts.push((false, false, format!("<{name}").into_bytes()));

            for attribute in attributes {
                parts.push((false, false, format!(" {}=\"", attribute.name).into_bytes()));

                let localizable = self.localizable_html_attributes.contains(&attribute.name);
                let escaped = htmlspecialchars(attribute.value());
                for (i, piece) in split_entities(&escaped).into_iter().enumerate() {
                    if piece.is_empty() {
                        continue;
                    }
                    parts.push((false, localizable && i % 2 == 0, piece.to_vec()));
                }

                parts.push((false, false, b"\"".to_vec()));
            }

            parts.push((false, false, b">".to_vec()));

            self.parse_node(dom, child, parts);

            // void elements have no end tag, and browsers read "</br>" as another "<br>"
            if !VOID_ELEMENTS.contains(&&**name) {
                parts.push((false, false, format!("</{name}>").into_bytes()));
            }
        }
    }

    /// `addAccents($trans, $text)`.
    fn add_accents(&self, trans: &mut Vec<u8>, text: &[u8]) {
        if !self.accents {
            trans.extend_from_slice(text);
            return;
        }
        for &byte in text {
            match accent(byte) {
                Some(accented) => trans.extend_from_slice(accented.as_bytes()),
                None => trans.push(byte),
            }
        }
    }

    /// `expand($trans, $visibleText)`.
    fn expand(&self, trans: &mut Vec<u8>, visible_text: &[u8]) -> Result<(), Thrown> {
        if 1.0 >= self.expansion_factor {
            return Ok(());
        }

        let visible_length = strlen(visible_text);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_precision_loss,
            reason = "PHP's `(int) ceil($visibleLength * $this->expansionFactor)`"
        )]
        let expanded = (visible_length as f64 * self.expansion_factor).ceil() as i64;
        let mut missing_length = expanded - visible_length;
        if self.brackets {
            missing_length -= 2;
        }

        if 0 >= missing_length {
            return Ok(());
        }

        // $words[$wordLength] = count, in insertion order.
        let mut words: Vec<(i64, i64)> = Vec::new();
        let mut words_count = 0;
        for word in visible_text.split(|&b| b == b' ').filter(|w| !w.is_empty()) {
            let word_length = strlen(word);

            if word_length >= missing_length {
                continue;
            }

            match words.iter_mut().find(|(length, _)| *length == word_length) {
                Some((_, count)) => *count += 1,
                None => words.push((word_length, 1)),
            }
            words_count += 1;
        }

        if words.is_empty() {
            fill(trans, missing_length);
            return Ok(());
        }

        // arsort($words, SORT_NUMERIC): by count, highest first, stable.
        words.sort_by_key(|&(_, count)| Reverse(count));

        let mut longest_word_length = longest(&words);

        loop {
            let mut r =
                mt_rand_range(1, words_count).map_err(|m| Thrown::new("ValueError", m, 0))?;

            let mut length = 0;
            for &(word_length, count) in &words {
                length = word_length;
                r -= count;
                if r <= 0 {
                    break;
                }
            }

            trans.push(b' ');
            trans.extend(repeat(length));

            missing_length -= length + 1;

            if 0 == missing_length {
                return Ok(());
            }

            while longest_word_length >= missing_length {
                if let Some(at) = words.iter().position(|(l, _)| *l == longest_word_length) {
                    words_count -= words[at].1;
                    words.remove(at);
                }

                if words.is_empty() {
                    fill(trans, missing_length);
                    return Ok(());
                }

                longest_word_length = longest(&words);
            }
        }
    }
}

impl TranslatorInterface for PseudoLocalizationTranslator {
    fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        domain: Option<&str>,
        locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        let mut trans = Vec::new();
        let mut visible_text = Vec::new();

        let original = self.inner().trans(id, parameters, domain, locale)?;
        for (visible, localizable, text) in self.get_parts(original.as_bytes())? {
            if visible {
                visible_text.extend_from_slice(&text);
            }

            if !localizable {
                trans.extend_from_slice(&text);
                continue;
            }

            self.add_accents(&mut trans, &text);
        }

        self.expand(&mut trans, &visible_text)?;

        // addBrackets($trans).
        if self.brackets {
            trans.insert(0, b'[');
            trans.push(b']');
        }

        Ok(PhpString::new(trans))
    }

    fn get_locale(&self) -> String {
        self.inner().get_locale()
    }
}

/// The `LogicException` of `getCatalogue()` and `getCatalogues()` when
/// the translator is not a `TranslatorBagInterface`.
fn not_a_bag(method: &str, class: &str) -> Thrown {
    Thrown::new(
        Class::Logic.name(),
        format!(
            "The \"Symfony\\Component\\Translation\\PseudoLocalizationTranslator::{method}()\" method cannot be called as the wrapped translator class \"{class}\" does not implement the \"Symfony\\Component\\Translation\\TranslatorBagInterface\"."
        ),
        0,
    )
}

/// `$node->nodeValue` of a node that is not an element (`null`, as `''`,
/// for a document type).
fn node_value(kind: &Kind) -> Vec<u8> {
    match kind {
        Kind::Text(text) | Kind::Cdata(text) | Kind::Comment(text) => text.as_bytes().to_vec(),
        Kind::ProcessingInstruction { data, .. } => {
            data.as_deref().unwrap_or_default().as_bytes().to_vec()
        }
        Kind::Document | Kind::DocumentType { .. } | Kind::Element { .. } => Vec::new(),
    }
}

/// `htmlspecialchars($value, ENT_QUOTES, 'UTF-8')`: `''` for a value that
/// is not UTF-8.
fn htmlspecialchars(value: &[u8]) -> Vec<u8> {
    if std::str::from_utf8(value).is_err() {
        return Vec::new();
    }
    let mut escaped = Vec::with_capacity(value.len());
    for &byte in value {
        match byte {
            b'&' => escaped.extend_from_slice(b"&amp;"),
            b'"' => escaped.extend_from_slice(b"&quot;"),
            b'\'' => escaped.extend_from_slice(b"&#039;"),
            b'<' => escaped.extend_from_slice(b"&lt;"),
            b'>' => escaped.extend_from_slice(b"&gt;"),
            _ => escaped.push(byte),
        }
    }
    escaped
}

/// `preg_split('/(&(?:amp|quot|#039|lt|gt);+)/', $value, -1,
/// PREG_SPLIT_DELIM_CAPTURE)`: text and entities by turns, text first.
fn split_entities(value: &[u8]) -> Vec<&[u8]> {
    const ENTITIES: [&[u8]; 5] = [b"&amp;", b"&quot;", b"&#039;", b"&lt;", b"&gt;"];
    let mut pieces = Vec::new();
    let mut start = 0;
    let mut at = 0;
    while at < value.len() {
        let Some(entity) = ENTITIES.iter().find(|e| value[at..].starts_with(e)) else {
            at += 1;
            continue;
        };
        // `;+`: the entity's semicolon and any that follow.
        let mut end = at + entity.len();
        while value.get(end) == Some(&b';') {
            end += 1;
        }
        pieces.push(&value[start..at]);
        pieces.push(&value[at..end]);
        start = end;
        at = end;
    }
    pieces.push(&value[start..]);
    pieces
}

/// `strlen($s)`: characters of UTF-8 text, else bytes.
fn strlen(s: &[u8]) -> i64 {
    let length = std::str::from_utf8(s).map_or(s.len(), |text| text.chars().count());
    i64::try_from(length).unwrap_or(i64::MAX)
}

/// `str_repeat(self::EXPANSION_CHARACTER, $length)`.
fn repeat(length: i64) -> impl Iterator<Item = u8> {
    std::iter::repeat_n(EXPANSION_CHARACTER, usize::try_from(length).unwrap_or(0))
}

/// The tail added when no word is short enough: `~`, or a space and
/// `$missingLength - 1` of them.
fn fill(trans: &mut Vec<u8>, missing_length: i64) {
    if 1 == missing_length {
        trans.push(EXPANSION_CHARACTER);
    } else {
        trans.push(b' ');
        trans.extend(repeat(missing_length - 1));
    }
}

/// `max(array_keys($words))`.
fn longest(words: &[(i64, i64)]) -> i64 {
    words.iter().map(|&(length, _)| length).max().unwrap_or(0)
}

/// The `strtr()` table of `addAccents()`.
fn accent(byte: u8) -> Option<&'static str> {
    Some(match byte {
        b' ' => "\u{2003}",
        b'!' => "¡",
        b'"' => "″",
        b'#' => "♯",
        b'$' => "€",
        b'%' => "‰",
        b'&' => "⅋",
        b'\'' => "´",
        b'(' => "{",
        b')' => "}",
        b'*' => "⁎",
        b'+' => "⁺",
        b',' => "،",
        b'-' => "‐",
        b'.' => "·",
        b'/' => "⁄",
        b'0' => "⓪",
        b'1' => "①",
        b'2' => "②",
        b'3' => "③",
        b'4' => "④",
        b'5' => "⑤",
        b'6' => "⑥",
        b'7' => "⑦",
        b'8' => "⑧",
        b'9' => "⑨",
        b':' => "∶",
        b';' => "⁏",
        b'<' => "≤",
        b'=' => "≂",
        b'>' => "≥",
        b'?' => "¿",
        b'@' => "՞",
        b'A' => "Å",
        b'B' => "Ɓ",
        b'C' => "Ç",
        b'D' => "Ð",
        b'E' => "É",
        b'F' => "Ƒ",
        b'G' => "Ĝ",
        b'H' => "Ĥ",
        b'I' => "Î",
        b'J' => "Ĵ",
        b'K' => "Ķ",
        b'L' => "Ļ",
        b'M' => "Ṁ",
        b'N' => "Ñ",
        b'O' => "Ö",
        b'P' => "Þ",
        b'Q' => "Ǫ",
        b'R' => "Ŕ",
        b'S' => "Š",
        b'T' => "Ţ",
        b'U' => "Û",
        b'V' => "Ṽ",
        b'W' => "Ŵ",
        b'X' => "Ẋ",
        b'Y' => "Ý",
        b'Z' => "Ž",
        b'[' => "⁅",
        b'\\' => "∖",
        b']' => "⁆",
        b'^' => "˄",
        b'_' => "‿",
        b'`' => "‵",
        b'a' => "å",
        b'b' => "ƀ",
        b'c' => "ç",
        b'd' => "ð",
        b'e' => "é",
        b'f' => "ƒ",
        b'g' => "ĝ",
        b'h' => "ĥ",
        b'i' => "î",
        b'j' => "ĵ",
        b'k' => "ķ",
        b'l' => "ļ",
        b'm' => "ɱ",
        b'n' => "ñ",
        b'o' => "ö",
        b'p' => "þ",
        b'q' => "ǫ",
        b'r' => "ŕ",
        b's' => "š",
        b't' => "ţ",
        b'u' => "û",
        b'v' => "ṽ",
        b'w' => "ŵ",
        b'x' => "ẋ",
        b'y' => "ý",
        b'z' => "ž",
        b'{' => "(",
        b'|' => "¦",
        b'}' => ")",
        b'~' => "˞",
        _ => return None,
    })
}
