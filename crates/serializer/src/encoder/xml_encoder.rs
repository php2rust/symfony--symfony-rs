//! Port of Symfony\Component\Serializer\Encoder\XmlEncoder.php: encodes
//! data as XML through a `DOMDocument` ([`crate::php::dom`]) and decodes
//! XML with `DOMDocument::loadXML()` (php-dom), elements as arrays,
//! attributes as `@` keys.
//!
//! Decoding parses the data twice: php-dom's `loadXML()` gives libxml's
//! errors and the document's top-level nodes; its `Dom\XMLDocument` gives
//! the tree with `LIBXML_NOBLANKS` applied and the namespace declarations
//! that `namespace::*` lists. Load options other than `LIBXML_NONET`,
//! `LIBXML_NOBLANKS` and `LIBXML_COMPACT` are refused.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Encoder/XmlEncoder.php

use php2rs_compatibility_tools::dom::dom::NodeId;
use php2rs_compatibility_tools::dom::modern::{XMLNS_NAMESPACE, XmlDocument, XmlOptions};
use php2rs_compatibility_tools::dom::{LoadOptions, NodeType, load_xml};
use php2rs_compatibility_tools::regex::{Pcre, PcreError};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_php_call_stack::with_room;

use super::{DecoderInterface, EncoderInterface};
use crate::exception::Error;
use crate::mapping::array_merge;
use crate::php::ArrayExt;
use crate::php::dom::{
    Document, DomObject, Element, Node, SaveError, XML_COMMENT_NODE, XML_DOCUMENT_TYPE_NODE,
    XML_PI_NODE,
};
use crate::{
    Component, Context, Link, LinkSlot, Result, SerializerAwareInterface, SerializerComponent, php,
};

/// `XmlEncoder::FORMAT`.
pub const FORMAT: &str = "xml";
/// `XmlEncoder::AS_COLLECTION`.
pub const AS_COLLECTION: &str = "as_collection";
/// `XmlEncoder::FORCE_COLLECTION`: the XML tags that are always treated as
/// a collection, even when there is only one occurrence.
pub const FORCE_COLLECTION: &str = "force_collection";
/// `XmlEncoder::DECODER_IGNORED_NODE_TYPES`.
pub const DECODER_IGNORED_NODE_TYPES: &str = "decoder_ignored_node_types";
/// `XmlEncoder::ENCODER_IGNORED_NODE_TYPES`.
pub const ENCODER_IGNORED_NODE_TYPES: &str = "encoder_ignored_node_types";
/// `XmlEncoder::ENCODING`.
pub const ENCODING: &str = "xml_encoding";
/// `XmlEncoder::FORMAT_OUTPUT`.
pub const FORMAT_OUTPUT: &str = "xml_format_output";
/// `XmlEncoder::LOAD_OPTIONS`.
pub const LOAD_OPTIONS: &str = "load_options";
/// `XmlEncoder::SAVE_OPTIONS`.
pub const SAVE_OPTIONS: &str = "save_options";
/// `XmlEncoder::REMOVE_EMPTY_TAGS`.
pub const REMOVE_EMPTY_TAGS: &str = "remove_empty_tags";
/// `XmlEncoder::ROOT_NODE_NAME`.
pub const ROOT_NODE_NAME: &str = "xml_root_node_name";
/// `XmlEncoder::STANDALONE`.
pub const STANDALONE: &str = "xml_standalone";
/// `XmlEncoder::TYPE_CAST_ATTRIBUTES`.
pub const TYPE_CAST_ATTRIBUTES: &str = "xml_type_cast_attributes";
/// `XmlEncoder::VERSION`.
pub const VERSION: &str = "xml_version";
/// `XmlEncoder::CDATA_WRAPPING`.
pub const CDATA_WRAPPING: &str = "cdata_wrapping";
/// `XmlEncoder::CDATA_WRAPPING_NAME_PATTERN`.
pub const CDATA_WRAPPING_NAME_PATTERN: &str = "cdata_wrapping_name_pattern";
/// `XmlEncoder::CDATA_WRAPPING_PATTERN`.
pub const CDATA_WRAPPING_PATTERN: &str = "cdata_wrapping_pattern";
/// `XmlEncoder::IGNORE_EMPTY_ATTRIBUTES`.
pub const IGNORE_EMPTY_ATTRIBUTES: &str = "ignore_empty_attributes";
/// `XmlEncoder::PRESERVE_NUMERIC_KEYS`.
pub const PRESERVE_NUMERIC_KEYS: &str = "preserve_numeric_keys";
/// `XmlEncoder::BOOLEAN_REPR`: a list with the two strings that represent
/// true and false when encoding, for example `['true', 'false']` or
/// `['yes', 'no']`. Booleans are encoded as 1 and 0 by default.
pub const BOOLEAN_REPR: &str = "xml_boolean_repr";

/// `LIBXML_NONET`.
pub const LIBXML_NONET: i64 = 2048;
/// `LIBXML_NOBLANKS`.
pub const LIBXML_NOBLANKS: i64 = 256;
/// `LIBXML_COMPACT`.
pub const LIBXML_COMPACT: i64 = 65_536;

const CLASS: &str = "Symfony\\Component\\Serializer\\Encoder\\XmlEncoder";

/// `XmlEncoder`.
#[derive(Debug)]
pub struct XmlEncoder {
    default_context: PhpArray,
    serializer: LinkSlot,
}

impl Default for XmlEncoder {
    fn default() -> Self {
        Self::new(&PhpArray::new())
    }
}

/// The root element of a document being built, which a top-level object
/// normalized into a scalar replaces.
#[derive(Default)]
enum Root {
    #[default]
    Kept,
    /// Removed, and the replacing element was not appended.
    Removed,
    /// Removed, and replaced by this element.
    Replaced(Element),
}

/// The format and context of an `encode()` call.
#[derive(Clone, Copy)]
struct Call<'a> {
    format: &'a str,
    context: &'a Context,
}

/// `(string) $value` as bytes.
fn to_bytes(value: &Value) -> Result<Vec<u8>> {
    php2rs_compatibility_tools::value::ops::to_string(value)
        .map(|s| s.as_bytes().to_vec())
        .map_err(Error::php)
}

/// A string argument of a PHP function: `null` gives `''` (deprecated),
/// arrays and objects without `__toString()` a `TypeError`.
fn string_argument(value: &Value, function: &str, argument: &str) -> Result<Vec<u8>> {
    match value {
        Value::Array(_) | Value::Object(_) | Value::Resource(_)
            if !value.is_scalar_or_stringable() =>
        {
            Err(Error::php(Thrown::new(
                "TypeError",
                format!(
                    "{function}(): Argument {argument} must be of type string, {} given",
                    value.debug_type()
                ),
                0,
            )))
        }
        _ => to_bytes(value),
    }
}

/// `preg_match($pattern, $subject)`: `false` (PHP warns) for a pattern
/// PHP cannot compile and a subject it cannot match (invalid UTF-8).
fn preg_match(pattern: &Value, subject: &[u8]) -> Result<bool> {
    let pattern = to_bytes(pattern)?;
    match Pcre::new(&pattern) {
        Ok(pcre) => Ok(pcre.is_match(subject).unwrap_or(false)),
        Err(PcreError::Compile(_)) => Ok(false),
        Err(error @ PcreError::Unsupported(_)) => {
            Err(Error::php(Thrown::new("Unsupported", error.to_string(), 0)))
        }
    }
}

/// `is_numeric($value)`.
fn is_numeric(value: &Value) -> bool {
    match value {
        Value::Int(_) | Value::Float(_) => true,
        Value::String(s) => php2rs_compatibility_tools::value::numeric::is_numeric(s.as_bytes()),
        _ => false,
    }
}

/// `var_export($value, true)` of a scalar or `null`.
fn var_export(value: &Value) -> String {
    match value {
        Value::Null => "NULL".to_owned(),
        Value::Bool(b) => (if *b { "true" } else { "false" }).to_owned(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => php2rs_compatibility_tools::value::numeric::var_export_float(*f),
        Value::String(s) => {
            let mut out = String::from("'");
            for c in String::from_utf8_lossy(s.as_bytes()).chars() {
                if c == '\'' || c == '\\' {
                    out.push('\\');
                }
                out.push(c);
            }
            out.push('\'');
            out
        }
        other => other.debug_type(),
    }
}

/// `$array[$key][] = $value`.
fn push_to(array: &mut PhpArray, key: Key, value: Value) -> Result<()> {
    match array.get(&key).cloned() {
        None | Some(Value::Null) => {
            array.insert(key, Value::Array(PhpArray::list([value])));
        }
        Some(Value::Array(mut list)) => {
            list.push(value).map_err(|_| {
                Error::php(Thrown::new(
                    "Error",
                    "Cannot add element to the array as the next element is already occupied",
                    0,
                ))
            })?;
            array.insert(key, Value::Array(list));
        }
        Some(Value::String(_)) => {
            return Err(Error::php(Thrown::new(
                "Error",
                "[] operator not supported for strings",
                0,
            )));
        }
        Some(_) => {
            return Err(Error::php(Thrown::new(
                "Error",
                "Cannot use a scalar value as an array",
                0,
            )));
        }
    }
    Ok(())
}

/// `\is_scalar($value)`.
const fn is_scalar(value: &Value) -> bool {
    matches!(
        value,
        Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
    )
}

/// `trim($data)` is empty.
fn is_blank(data: &[u8]) -> bool {
    data.iter()
        .all(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | 0x0b))
}

/// The element's attributes as `DOMElement::$attributes` lists them:
/// without the namespace declarations.
fn attributes(document: &XmlDocument, id: NodeId) -> Vec<(String, String)> {
    document
        .attributes(id)
        .iter()
        .filter(|a| a.namespace_uri.as_deref() != Some(XMLNS_NAMESPACE))
        .map(|a| (a.name.clone(), a.value.clone()))
        .collect()
}

/// `\is_string($value) && str_contains($value, "\0")`.
fn contains_null_byte(value: &Value) -> bool {
    matches!(value, Value::String(s) if s.as_bytes().contains(&0))
}

/// `appendComment($node, $data)`.
fn append_comment(parent: &mut Element, data: &Value) -> Result<()> {
    let comment = string_argument(data, &format!("{CLASS}::appendComment"), "#2 ($data)")?;
    // comments are written as is: "-->" would end the comment and turn what follows into markup
    if comment.windows(2).any(|pair| pair == b"--") || comment.ends_with(b"-") {
        return Err(Error::not_encodable(
            "An XML comment cannot contain \"--\" nor end with \"-\".",
        ));
    }
    parent.append(Node::Comment(comment));
    Ok(())
}

/// `continuesCdataSection($node)` of the child at `index`: whether a CDATA
/// section directly follows another one; libxml merged such sections before
/// version 2.14.
fn continues_cdata_section(document: &XmlDocument, children: &[NodeId], index: usize) -> bool {
    let is_section = |index| {
        children
            .get(index)
            .is_some_and(|&id| document.node_type(id) == NodeType::CData)
    };
    is_section(index) && index.checked_sub(1).is_some_and(is_section)
}

/// `$node->nodeValue`.
fn node_value(document: &XmlDocument, id: NodeId) -> Value {
    Value::from(document.text_content(id))
}

impl XmlEncoder {
    /// `new XmlEncoder($defaultContext)`.
    pub fn new(default_context: &PhpArray) -> Self {
        let mut defaults = PhpArray::new();
        defaults.insert(AS_COLLECTION, Value::Bool(false));
        defaults.insert(
            DECODER_IGNORED_NODE_TYPES,
            Value::Array(PhpArray::list(vec![
                Value::Int(XML_PI_NODE),
                Value::Int(XML_COMMENT_NODE),
            ])),
        );
        defaults.insert(ENCODER_IGNORED_NODE_TYPES, Value::Array(PhpArray::new()));
        defaults.insert(LOAD_OPTIONS, Value::Int(LIBXML_NONET | LIBXML_NOBLANKS));
        defaults.insert(SAVE_OPTIONS, Value::Int(0));
        defaults.insert(REMOVE_EMPTY_TAGS, Value::Bool(false));
        defaults.insert(ROOT_NODE_NAME, Value::from("response"));
        defaults.insert(TYPE_CAST_ATTRIBUTES, Value::Bool(true));
        defaults.insert(CDATA_WRAPPING, Value::Bool(true));
        defaults.insert(CDATA_WRAPPING_NAME_PATTERN, Value::Bool(false));
        defaults.insert(CDATA_WRAPPING_PATTERN, Value::from("/[<>&]/"));
        defaults.insert(IGNORE_EMPTY_ATTRIBUTES, Value::Bool(false));
        defaults.insert(PRESERVE_NUMERIC_KEYS, Value::Bool(false));
        defaults.insert(BOOLEAN_REPR, Value::Null);
        defaults.insert(FORCE_COLLECTION, Value::Array(PhpArray::new()));
        Self {
            default_context: array_merge(&defaults, default_context),
            serializer: LinkSlot::new(),
        }
    }

    /// `$context[$key] ?? $this->defaultContext[$key]`.
    fn option(&self, context: &Context, key: &str) -> Value {
        php::option(context, &self.default_context, key)
            .cloned()
            .unwrap_or(Value::Null)
    }

    /// `\in_array($type, $context[$key] ?? $this->defaultContext[$key],
    /// true)`.
    fn ignores(&self, context: &Context, key: &str, node_type: i64) -> Result<bool> {
        match self.option(context, key) {
            Value::Array(types) => Ok(types.values().any(|t| *t == Value::Int(node_type))),
            other => Err(Error::php(Thrown::new(
                "TypeError",
                format!(
                    "in_array(): Argument #2 ($haystack) must be of type array, {} given",
                    other.debug_type()
                ),
                0,
            ))),
        }
    }

    fn serializer(&self) -> Option<Component> {
        self.serializer.get()
    }

    /// `$this->serializer->normalize($data, $format, $context)`.
    fn normalize(
        &self,
        data: &Value,
        format: &str,
        context: &Context,
        method: &str,
    ) -> Result<Value> {
        let Some(serializer) = self.serializer() else {
            return Err(Error::bad_method_call(format!(
                "The serializer needs to be set to allow \"{CLASS}::{method}()\" to be used with object data."
            )));
        };
        let Some(normalizer) = serializer.as_normalizer() else {
            return Err(Error::php(Thrown::new(
                "Error",
                format!(
                    "Call to undefined method {}::normalize()",
                    serializer.debug_type()
                ),
                0,
            )));
        };
        normalizer.normalize(data, Some(format), context)
    }

    /// `$this->serializer instanceof NormalizerInterface &&
    /// $this->serializer->supportsNormalization($data, $format)`.
    fn serializer_supports(&self, data: &Value, format: &str) -> Result<bool> {
        match self.serializer() {
            Some(serializer) => match serializer.as_normalizer() {
                Some(n) => n.supports_normalization(data, Some(format), &PhpArray::new()),
                None => Ok(false),
            },
            None => Ok(false),
        }
    }

    /// `isElementNameValid($name)`.
    fn is_element_name_valid(name: &[u8]) -> Result<bool> {
        // `#^[a-zA-Z_][a-zA-Z0-9._-]*(?::[a-zA-Z_][a-zA-Z0-9._-]*)?$#D`
        let is_plain = |part: &[u8]| {
            part.first()
                .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
                && part
                    .iter()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        };
        let mut parts = name.splitn(2, |b| *b == b':');
        if parts.all(is_plain) {
            return Ok(true);
        }

        // \pL also matches letters that XML names don't allow, like "µ"
        Ok(
            preg_match(&Value::from("#^[\\pL_][\\pL0-9._:-]*$#ui"), name)?
                && Self::can_create_element(name)?,
        )
    }

    /// `canCreateElement($document, $name)`.
    fn can_create_element(name: &[u8]) -> Result<bool> {
        // decode() rejects names that are not qualified names, like ":a", "a:" or "a:1"
        let qualified = Value::from(
            "#^[^:]+(?::[^:\\-.0-9\\x{B7}\\x{300}-\\x{36F}\\x{203F}\\x{2040}][^:]*)?$#Du",
        );
        Ok(preg_match(&qualified, name)? && Element::create(name).is_ok())
    }

    /// `needsCdataWrapping($name, $val, $context)`.
    fn needs_cdata_wrapping(&self, name: &[u8], value: &[u8], context: &Context) -> Result<bool> {
        // Parsers replace carriage returns with line feeds and CDATA sections can't contain references to keep them
        if value.contains(&b'\r') || !self.option(context, CDATA_WRAPPING).is_truthy() {
            return Ok(false);
        }
        if preg_match(&self.option(context, CDATA_WRAPPING_PATTERN), value)? {
            return Ok(true);
        }
        let name_pattern = self.option(context, CDATA_WRAPPING_NAME_PATTERN);
        Ok(name_pattern.is_truthy() && preg_match(&name_pattern, name)?)
    }

    /// `createDomDocument($context)`.
    fn create_dom_document(&self, context: &Context) -> Result<Document> {
        let mut document = Document::new();
        let option = |key| {
            php::option(context, &self.default_context, key)
                .filter(|v| v.is_truthy())
                .cloned()
        };
        if option(FORMAT_OUTPUT).is_some() {
            document.format_output = true;
        }
        if let Some(version) = option(VERSION) {
            document.version = to_bytes(&version)?;
        }
        if let Some(encoding) = option(ENCODING) {
            document.encoding = Some(to_bytes(&encoding)?);
        }
        if option(STANDALONE).is_some() {
            document.standalone = Some(true);
        }
        Ok(document)
    }

    /// `saveXml($document, $node, $options)`: a warning becomes a
    /// `NotEncodableValueException`.
    fn save_xml(document: &Document, document_element: bool, options: i64) -> Result<PhpString> {
        let saved = match document.document_element().filter(|_| document_element) {
            Some(element) => document.save_node(&Node::Element(element.clone()), options),
            None => document.save_xml(options),
        };
        match saved {
            Ok(bytes) => Ok(PhpString::from(bytes)),
            Err(SaveError::Warning(message)) => Err(Error::not_encodable(format!(
                "DOMDocument::saveXML(): {message}"
            ))),
            Err(SaveError::UnsupportedEncoding(encoding)) => Err(Error::not_encodable(format!(
                "encoding \"{encoding}\" is not supported by this port of DOMDocument::saveXML()"
            ))),
        }
    }

    /// `appendNode($parentNode, $data, $format, $context, $nodeName,
    /// $key)`: the new element, and whether it is appended.
    fn make_node(
        &self,
        data: &Value,
        call: Call<'_>,
        node_name: &[u8],
        key: Option<&[u8]>,
        root: &mut Root,
    ) -> Result<(Element, bool)> {
        let mut node = Element::create(node_name).map_err(Error::php)?;
        if let Some(key) = key {
            node.set_attribute(b"key", key);
        }
        let append = self.select_node_type(&mut node, false, data, call, root)?;
        Ok((node, append))
    }

    fn append_node(
        &self,
        parent: &mut Element,
        data: &Value,
        call: Call<'_>,
        node_name: &[u8],
        key: Option<&[u8]>,
        root: &mut Root,
    ) -> Result<bool> {
        let (node, append) = self.make_node(data, call, node_name, key, root)?;
        if append {
            parent.append(Node::Element(node));
        }
        Ok(append)
    }

    /// `buildXml($parentNode, $data, $format, $context,
    /// $xmlRootNodeName)`. `at_root`: `$parentNode` is the document
    /// element.
    #[expect(
        clippy::too_many_lines,
        reason = "upstream's buildXml(), one branch per kind of key"
    )]
    fn build_xml(
        &self,
        parent: &mut Element,
        at_root: bool,
        data: &Value,
        call: Call<'_>,
        root_node_name: Option<&[u8]>,
        root: &mut Root,
    ) -> Result<bool> {
        let (format, context) = (call.format, call.context);
        let mut append = true;
        let remove_empty_tags = self.option(context, REMOVE_EMPTY_TAGS).is_truthy();
        let preserve_numeric_keys = self.option(context, PRESERVE_NUMERIC_KEYS).is_truthy();

        let traversable = matches!(data, Value::Object(o) if php::instance_of(o, "Traversable"))
            && (self.serializer().is_none() || !self.serializer_supports(data, format)?);
        if matches!(data, Value::Array(_)) || traversable {
            for (key, data) in php::iterate(data).map_err(Error::php)? {
                let key_bytes = to_bytes(&key)?;
                let key_is_numeric = is_numeric(&key);
                if let Some(attribute_name) = key_bytes.strip_prefix(b"@")
                    && Self::is_element_name_valid(attribute_name)?
                {
                    let mut data = data;
                    if !data.is_null() && !is_scalar(&data) {
                        data = self.normalize(&data, format, context, "buildXml")?;
                    }
                    if let Value::Bool(b) = data {
                        data = match self.get_boolean_repr(context)? {
                            Some([yes, no]) => Value::String(if b { yes } else { no }),
                            None => Value::Int(i64::from(b)),
                        };
                    }
                    if self.option(context, IGNORE_EMPTY_ATTRIBUTES).is_truthy()
                        && (data.is_null() || matches!(&data, Value::String(s) if s.is_empty()))
                    {
                        continue;
                    }
                    if contains_null_byte(&data) {
                        return Err(Error::not_encodable(
                            "An XML attribute value cannot contain a null byte.",
                        ));
                    }
                    if data.is_null() {
                        data = Value::from("");
                    }
                    let value = string_argument(&data, "DOMElement::setAttribute", "#2 ($value)")?;
                    parent.set_attribute(attribute_name, &value);
                } else if matches!(&key, Value::String(s) if s.as_bytes() == b"#") {
                    append = self.select_node_type(parent, at_root, &data, call, root)?;
                } else if matches!(&key, Value::String(s) if s.as_bytes() == b"#comment") {
                    if !self.ignores(context, ENCODER_IGNORED_NODE_TYPES, XML_COMMENT_NODE)? {
                        let comments: Vec<&Value> = match &data {
                            Value::Array(comments) => comments.values().collect(),
                            comment => vec![comment],
                        };
                        for comment in comments {
                            append_comment(parent, comment)?;
                            append = true;
                        }
                    }
                } else if let (Value::Array(array), false) = (&data, key_is_numeric)
                    && (Self::is_element_name_valid(&key_bytes)?
                        || Self::can_create_element(&key_bytes)?)
                {
                    // Is this array fully numeric keys?
                    let list = !preserve_numeric_keys
                        && !array.is_empty()
                        && array.keys().all(|k| matches!(k, Key::Int(_)));
                    if list {
                        // Create nodes to append to $parentNode based on the
                        // $key of this array.
                        for sub_data in array.values() {
                            append =
                                self.append_node(parent, sub_data, call, &key_bytes, None, root)?;
                        }
                    } else {
                        append = self.append_node(parent, &data, call, &key_bytes, None, root)?;
                    }
                } else if key_is_numeric || !Self::is_element_name_valid(&key_bytes)? {
                    append =
                        self.append_node(parent, &data, call, b"item", Some(&key_bytes), root)?;
                } else if !data.is_null() || !remove_empty_tags {
                    append = self.append_node(parent, &data, call, &key_bytes, None, root)?;
                }
            }

            return Ok(append);
        }

        if matches!(data, Value::Object(_)) {
            let data = self.normalize(data, format, context, "buildXml")?;
            if !data.is_null() && !is_scalar(&data) {
                return self.build_xml(parent, at_root, &data, call, root_node_name, root);
            }

            // top level data object was normalized into a scalar
            if at_root {
                if !matches!(root, Root::Kept) {
                    return Err(Error::php(Thrown::new(
                        "Error",
                        "Call to a member function removeChild() on null",
                        0,
                    )));
                }
                let Some(name) = root_node_name else {
                    return Err(Error::php(Thrown::new(
                        "TypeError",
                        format!(
                            "{CLASS}::appendNode(): Argument #5 ($nodeName) must be of type string, null given"
                        ),
                        0,
                    )));
                };
                *root = Root::Removed;
                let (node, append) = self.make_node(&data, call, name, None, root)?;
                if append {
                    *root = Root::Replaced(node);
                }
                return Ok(append);
            }

            return self.append_node(parent, &data, call, b"data", None, root);
        }

        let shown = match data {
            Value::Resource(r) => format!("\"{}\" resource", r.resource_type()),
            other => var_export(other),
        };
        Err(Error::not_encodable(format!(
            "An unexpected value could not be serialized: {shown}"
        )))
    }

    /// `getBooleanRepr($context)`: the strings for true and false.
    fn get_boolean_repr(&self, context: &Context) -> Result<Option<[PhpString; 2]>> {
        // `array_key_exists()`: a `null` in the context wins over the default
        let boolean_repr = context
            .get_str(BOOLEAN_REPR)
            .or_else(|| self.default_context.get_str(BOOLEAN_REPR));
        let list = match boolean_repr {
            None | Some(Value::Null) => return Ok(None),
            Some(Value::Array(list)) if list.is_list() => list.values().collect(),
            Some(_) => Vec::new(),
        };
        match list.as_slice() {
            [Value::String(yes), Value::String(no)] if !yes.is_empty() && !no.is_empty() => {
                Ok(Some([yes.clone(), no.clone()]))
            }
            _ => Err(Error::invalid_argument(format!(
                "The \"{BOOLEAN_REPR}\" context option must be a list of the two non-empty strings representing true and false, e.g. [\"true\", \"false\"]."
            ))),
        }
    }

    /// `selectNodeType($node, $val, $format, $context)`.
    fn select_node_type(
        &self,
        node: &mut Element,
        at_root: bool,
        val: &Value,
        call: Call<'_>,
        root: &mut Root,
    ) -> Result<bool> {
        let (format, context) = (call.format, call.context);
        match val {
            Value::Array(_) => {
                // The next level of the data: PHP's stack grows
                return with_room(|| self.build_xml(node, at_root, val, call, None, root));
            }
            Value::Object(object) if php::instance_of(object, "SimpleXMLElement") => {
                if let Some(child) = DomObject::imported_node(val) {
                    node.append(child);
                }
            }
            Value::Object(object)
                if php::instance_of(object, "Traversable")
                    && !self.serializer_supports(val, format)? =>
            {
                with_room(|| self.build_xml(node, at_root, val, call, None, root))?;
            }
            Value::Object(object) if php::instance_of(object, "DOMNode") => {
                let child = DomObject::imported_node(val).ok_or_else(|| {
                    Error::php(Thrown::new("DOMException", "Not Supported Error", 9))
                })?;
                node.append(child);
            }
            Value::Object(_) => {
                let normalized = self.normalize(val, format, context, "selectNodeType")?;
                return self.select_node_type(node, at_root, &normalized, call, root);
            }
            _ if contains_null_byte(val) => {
                return Err(Error::not_encodable("XML text cannot contain a null byte."));
            }
            _ if is_numeric(val) => {
                let nan = php2rs_compatibility_tools::value::ops::to_float(val).is_nan();
                let text = if nan { b"NAN".to_vec() } else { to_bytes(val)? };
                node.append(Node::Text(text));
                return Ok(true);
            }
            Value::String(s) => {
                let text = s.as_bytes().to_vec();
                if self.needs_cdata_wrapping(node.name(), &text, context)? {
                    node.append(Node::CData(text));
                } else {
                    node.append(Node::Text(text));
                }
                return Ok(true);
            }
            Value::Bool(b) => {
                let text = match self.get_boolean_repr(context)? {
                    Some([yes, no]) => (if *b { yes } else { no }).as_bytes().to_vec(),
                    None => (if *b { b"1" } else { b"0" }).to_vec(),
                };
                node.append(Node::Text(text));
                return Ok(true);
            }
            _ => {}
        }

        Ok(true)
    }

    /// `parseXml($node, $context)`.
    fn parse_xml(&self, document: &XmlDocument, id: NodeId, context: &Context) -> Result<Value> {
        let mut data = self.parse_xml_attributes(document, id, context)?;
        let value = self.parse_xml_value(document, id, context)?;

        if data.is_empty() {
            return Ok(value);
        }

        let Value::Array(value) = value else {
            data.insert("#", value);
            return Ok(Value::Array(data));
        };

        if value.len() == 1
            && let Some((key, current)) = value.iter().next()
            && Value::from(key.clone()).is_truthy()
        {
            data.insert(key.clone(), current.clone());
            return Ok(Value::Array(data));
        }

        for (key, val) in value.iter() {
            data.insert(key.clone(), val.clone());
        }

        Ok(Value::Array(data))
    }

    /// `parseXmlAttributes($node, $context)`.
    fn parse_xml_attributes(
        &self,
        document: &XmlDocument,
        id: NodeId,
        context: &Context,
    ) -> Result<PhpArray> {
        let mut data = PhpArray::new();
        let type_cast = self.option(context, TYPE_CAST_ATTRIBUTES).is_truthy();

        for (name, value) in attributes(document, id) {
            let key = Key::from_bytes(format!("@{name}").as_bytes());
            let bytes = value.as_bytes();
            let leading_zero =
                bytes.len() > 1 && bytes.first() == Some(&b'0') && bytes.get(1) != Some(&b'.');
            if !php2rs_compatibility_tools::value::numeric::is_numeric(bytes)
                || !type_cast
                || leading_zero
            {
                data.insert(key, Value::from(value));
                continue;
            }

            let int = php2rs_compatibility_tools::value::filter::filter_var(
                &Value::from(value.as_str()),
                php2rs_compatibility_tools::value::filter::FILTER_VALIDATE_INT,
                &Value::Null,
            )
            .map_err(|e| Error::php(Thrown::new("Unsupported", e.to_string(), 0)))?;
            if !matches!(int, Value::Bool(false)) {
                data.insert(key, int);
                continue;
            }

            data.insert(
                key,
                Value::Float(php2rs_compatibility_tools::value::numeric::string_to_float(
                    bytes,
                )),
            );
        }

        Ok(data)
    }

    /// `parseXmlValue($node, $context)`.
    fn parse_xml_value(
        &self,
        document: &XmlDocument,
        id: NodeId,
        context: &Context,
    ) -> Result<Value> {
        let children = document.children(id);
        if children.is_empty() {
            return Ok(node_value(document, id));
        }

        if matches!(
            document.node_type(children[0]),
            NodeType::Text | NodeType::CData
        ) && (1..children.len()).all(|next| continues_cdata_section(document, children, next))
        {
            return Ok(node_value(document, id));
        }

        let mut value = PhpArray::new();
        for (index, &subnode) in children.iter().enumerate() {
            let node_type = i64::from(document.node_type(subnode).as_int());
            if self.ignores(context, DECODER_IGNORED_NODE_TYPES, node_type)? {
                continue;
            }

            if continues_cdata_section(document, children, index) {
                let name = Key::from_bytes(document.node_name(subnode).as_bytes());
                if let Some(Value::Array(sections)) = value.get_mut(&name)
                    && let Some(last) = sections.keys().last().cloned()
                    && let Some(Value::String(section)) = sections.get_mut(&last)
                {
                    *section = PhpString::from(
                        [
                            section.as_bytes(),
                            document.text_content(subnode).as_bytes(),
                        ]
                        .concat(),
                    );
                }
                continue;
            }

            // The next level of the document: PHP's stack grows
            let val = with_room(|| self.parse_xml(document, subnode, context))?;

            let is_item = document.node_type(subnode) == NodeType::Element
                && document.node_name(subnode) == "item";
            if let Value::Array(array) = &val
                && is_item
                && array.isset("@key")
            {
                // the key as it is written: the value of "@key" can be cast to a float
                let key = attributes(document, subnode)
                    .into_iter()
                    .find(|(name, _)| name == "key")
                    .map_or_else(|| Key::from(""), |(_, key)| Key::from_bytes(key.as_bytes()));
                let entry = match array.get(&Key::from("#")) {
                    Some(text) if array.len() == 2 && !text.is_null() => text.clone(),
                    _ => val.clone(),
                };
                value.insert(key, entry);
            } else {
                push_to(
                    &mut value,
                    Key::from_bytes(document.node_name(subnode).as_bytes()),
                    val,
                )?;
            }
        }

        let as_collection = self.option(context, AS_COLLECTION).is_truthy();
        if !as_collection {
            let force_collection = self.option(context, FORCE_COLLECTION);
            let forced = |key: &Key| {
                force_collection
                    .as_array()
                    .is_some_and(|tags| tags.values().any(|tag| *tag == key.to_value()))
            };
            let keys: Vec<Key> = value.keys().cloned().collect();
            for key in keys {
                let current = match value.get(&key) {
                    Some(Value::Array(val)) if val.len() == 1 && !forced(&key) => {
                        val.values().next().cloned()
                    }
                    _ => None,
                };
                if let Some(current) = current {
                    value.insert(key, current);
                }
            }
        }

        Ok(Value::Array(value))
    }

    /// `addXmlNamespaces($data, $node, $document)`: the namespaces that the
    /// document element declares, from the last, without `xmlns:xml`.
    fn add_xml_namespaces(mut data: PhpArray, document: &XmlDocument, id: NodeId) -> PhpArray {
        for attribute in document
            .attributes(id)
            .iter()
            .rev()
            .filter(|a| a.namespace_uri.as_deref() == Some(XMLNS_NAMESPACE))
        {
            data.insert(
                Key::from_bytes(format!("@{}", attribute.name).as_bytes()),
                match (attribute.name.as_str(), attribute.value.as_str()) {
                    ("xmlns", "") => Value::Null,
                    (_, uri) => Value::from(uri),
                },
            );
        }
        data.remove(&Key::from("@xmlns:xml"));
        data
    }
}

impl EncoderInterface for XmlEncoder {
    fn encode(&self, data: &Value, format: &str, context: &Context) -> Result<PhpString> {
        let call = Call { format, context };
        let ignore_pi_node = self.ignores(context, ENCODER_IGNORED_NODE_TYPES, XML_PI_NODE)?;
        if let Some(document) = DomObject::document_of(data) {
            return Self::save_xml(&document, ignore_pi_node, 0);
        }

        let root_node_name = to_bytes(&self.option(context, ROOT_NODE_NAME))?;

        let mut dom = self.create_dom_document(context)?;

        if !data.is_null() && !is_scalar(data) {
            let mut root_element = Element::create(&root_node_name).map_err(Error::php)?;
            let mut root = Root::default();
            self.build_xml(
                &mut root_element,
                true,
                data,
                call,
                Some(&root_node_name),
                &mut root,
            )?;
            match root {
                Root::Kept => dom.append(Node::Element(root_element)),
                Root::Replaced(element) => dom.append(Node::Element(element)),
                Root::Removed => {}
            }
        } else {
            let mut root = Root::default();
            let (node, append) = self.make_node(data, call, &root_node_name, None, &mut root)?;
            if append {
                dom.append(Node::Element(node));
            }
        }

        let options =
            php2rs_compatibility_tools::value::ops::to_int(&self.option(context, SAVE_OPTIONS));
        Self::save_xml(&dom, ignore_pi_node, options)
    }

    fn supports_encoding(&self, format: &str, _context: &Context) -> bool {
        format == FORMAT
    }

    fn is_normalization_aware(&self) -> bool {
        true
    }
}

impl DecoderInterface for XmlEncoder {
    fn decode(&self, data: &[u8], _format: &str, context: &Context) -> Result<Value> {
        if is_blank(data) {
            return Err(Error::not_encodable(
                "Invalid XML data, it cannot be empty.",
            ));
        }

        if !self.ignores(context, DECODER_IGNORED_NODE_TYPES, XML_DOCUMENT_TYPE_NODE)?
            && symfony_php_xml_document_type::has_document_type(data)
        {
            return Err(Error::not_encodable("Document types are not allowed."));
        }

        let load_options =
            php2rs_compatibility_tools::value::ops::to_int(&self.option(context, LOAD_OPTIONS));
        let unsupported = load_options & !(LIBXML_NONET | LIBXML_NOBLANKS | LIBXML_COMPACT);
        if unsupported != 0 {
            return Err(Error::invalid_argument(format!(
                "load_options {unsupported} are not supported by this port of DOMDocument::loadXML()"
            )));
        }

        let data = &*symfony_php_xml_document_type::with_known_encoding(data);
        let loaded = load_xml(data, LoadOptions::default())
            .map_err(|e| Error::not_encodable(e.to_string()))?;
        if let Some(error) = loaded.errors.last() {
            return Err(Error::not_encodable(format!("{}\n", error.message)));
        }
        let Some(legacy) = loaded.document else {
            return Err(Error::not_encodable("Invalid XML data."));
        };

        let mut root_index = None;
        for (index, &child) in legacy.children(legacy.root()).iter().enumerate() {
            let node_type = i64::from(legacy.node_type(child).as_int());
            if self.ignores(context, DECODER_IGNORED_NODE_TYPES, node_type)? {
                continue;
            }
            if node_type == XML_DOCUMENT_TYPE_NODE {
                return Err(Error::not_encodable("Document types are not allowed."));
            }
            if root_index.is_none() {
                root_index = Some(index);
            }
        }

        let Some(root_index) = root_index else {
            return Err(Error::not_encodable(
                "Invalid XML data, it does not contain a root node.",
            ));
        };

        let options = XmlOptions {
            no_blanks: load_options & LIBXML_NOBLANKS != 0,
        };
        let document = XmlDocument::create_from_string(data, options)
            .map_err(|e| Error::not_encodable(e.to_string()))?;
        let Some(&root_node) = document.children(document.root()).get(root_index) else {
            return Err(Error::not_encodable(
                "Invalid XML data, it does not contain a root node.",
            ));
        };

        if !document.children(root_node).is_empty() {
            let data = self.parse_xml(&document, root_node, context)?;
            return Ok(match data {
                Value::Array(array) => {
                    Value::Array(Self::add_xml_namespaces(array, &document, root_node))
                }
                other => other,
            });
        }

        let root_attributes = self.parse_xml_attributes(&document, root_node, context)?;
        if attributes(&document, root_node).is_empty() {
            return Ok(node_value(&document, root_node));
        }

        let mut text = PhpArray::new();
        text.insert("#", node_value(&document, root_node));
        let data = array_merge(&root_attributes, &text);

        Ok(Value::Array(Self::add_xml_namespaces(
            data, &document, root_node,
        )))
    }

    fn supports_decoding(&self, format: &str, _context: &Context) -> bool {
        format == FORMAT
    }
}

impl SerializerAwareInterface for XmlEncoder {
    fn set_serializer(&self, serializer: Link) {
        self.serializer.set(serializer);
    }
}

impl SerializerComponent for XmlEncoder {
    fn default_context(&self) -> Option<PhpArray> {
        Some(self.default_context.clone())
    }

    fn debug_type(&self) -> String {
        CLASS.to_owned()
    }

    fn as_encoder(&self) -> Option<&dyn EncoderInterface> {
        Some(self)
    }

    fn as_decoder(&self) -> Option<&dyn DecoderInterface> {
        Some(self)
    }

    fn as_serializer_aware(&self) -> Option<&dyn SerializerAwareInterface> {
        Some(self)
    }
}
