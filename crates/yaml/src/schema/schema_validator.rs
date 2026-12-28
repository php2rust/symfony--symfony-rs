//! Port of Symfony\Component\Yaml\Schema\SchemaValidator.php: validates
//! data, typically parsed from a YAML document, against a JSON Schema.
//!
//! The validation is opis/json-schema's, behind the `json-schema`
//! feature. Without the feature the validator is not supported, as
//! upstream's is when that package is not installed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/yaml Schema/SchemaValidator.php

#[cfg(feature = "json-schema")]
use std::sync::OnceLock;

#[cfg(feature = "json-schema")]
use opis_json_schema::Validator;
use php2rs_compatibility_tools::value::{PhpString, Value};

use super::{SchemaValidatorInterface, Violation};
use crate::exception::SchemaError;

/// `SchemaValidator`.
#[derive(Debug, Default)]
pub struct SchemaValidator {
    #[cfg(feature = "json-schema")]
    validator: OnceLock<Validator>,
}

impl SchemaValidator {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg(not(feature = "json-schema"))]
impl SchemaValidatorInterface for SchemaValidator {
    fn is_supported(&self) -> bool {
        false
    }

    fn validate(
        &self,
        _data: &Value,
        _schema: &PhpString,
        _content: Option<&[u8]>,
    ) -> Result<Vec<Violation>, SchemaError> {
        Err(SchemaError::Logic(
            "Validating against a JSON Schema requires the \"opis/json-schema\" package. Try running \"composer require opis/json-schema\".".to_owned(),
        ))
    }
}

#[cfg(feature = "json-schema")]
impl SchemaValidatorInterface for SchemaValidator {
    fn is_supported(&self) -> bool {
        true
    }

    fn validate(
        &self,
        data: &Value,
        schema: &PhpString,
        content: Option<&[u8]>,
    ) -> Result<Vec<Violation>, SchemaError> {
        with_opis::validate(
            self.validator.get_or_init(with_opis::validator),
            data,
            schema,
            content,
        )
    }
}

#[cfg(feature = "json-schema")]
mod with_opis {
    use std::sync::{Arc, LazyLock};

    use opis_json_schema::resolvers::{Resolved, SchemaResolver};
    use opis_json_schema::uri::Uri;
    use opis_json_schema::{ErrorFormatter, SchemaLoader, SchemaParser, StopAt, Validator};
    use php2rs_compatibility_tools::value::json::{
        EncodeFailure, JSON_THROW_ON_ERROR, JsonError, decode_object, encode,
    };
    use php2rs_compatibility_tools::value::object::{EnumCase, StdClass, to_array};
    use php2rs_compatibility_tools::value::path::{realpath, to_path};
    use php2rs_compatibility_tools::value::url::rawurldecode;
    use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, base64};
    use regex::bytes::Regex;

    use crate::exception::SchemaError;
    use crate::inline::regex;
    use crate::schema::{Violation, file_uri, is_remote};
    use crate::tag::TaggedValue;

    /// The default `$depth` of `json_encode()` and `json_decode()`.
    const JSON_DEPTH: usize = 512;

    pub(super) fn validator() -> Validator {
        // Disable default value application: a linter validates the actual content and must
        // not inject (then check) schema defaults, which may be null on non-nullable nodes.
        let parser = SchemaParser::default();
        parser.set_option("allowDefaults", Value::Bool(false));
        let resolver = SchemaResolver::new();
        resolver.register_protocol("file", Arc::new(load_file));
        let loader = SchemaLoader::new(Some(Arc::new(parser)), Some(Arc::new(resolver)), true);

        // Keep validating after the first violation, so one run reports them all.
        Validator::new(Some(Arc::new(loader)), 100, StopAt::MaxErrors)
    }

    pub(super) fn validate(
        validator: &Validator,
        data: &Value,
        schema: &PhpString,
        content: Option<&[u8]>,
    ) -> Result<Vec<Violation>, SchemaError> {
        if is_remote(schema) {
            return Err(SchemaError::Runtime(format!(
                "Cannot validate against remote schema \"{schema}\": only local schema files are supported."
            )));
        }

        // A silent failure would validate null instead, and report the file as valid.
        let data = json_data(&to_json_data(&normalize_value(data))).map_err(|message| {
            SchemaError::Runtime(format!(
                "Unable to convert the content to JSON before validating it against schema \"{schema}\": {message}"
            ))
        })?;

        let mut schema = schema.clone();
        if !schema.starts_with(b"file:")
            && !schema.contains(&0)
            && let Some(path) = crate::schema::embedded::contents(&schema)
                .map(|_| schema.as_bytes().to_vec())
                .or_else(|| realpath(&schema))
        {
            // A "file://" id makes relative "$ref" resolve against the location of the file.
            schema = file_uri::from_path(&path);
        }

        // A missing file, an unreachable URL or an invalid schema aborts a single file, not the whole run.
        let result = validator
            .validate(&data, Value::String(schema.clone()), None, None)
            .map_err(|e| {
                SchemaError::Runtime(format!(
                    "Unable to validate against schema \"{schema}\": {}",
                    e.message()
                ))
            })?;
        let Some(error) = result.error() else {
            return Ok(Vec::new());
        };

        let mut errors = Vec::new();
        for (pointer, messages) in ErrorFormatter.format_keyed(error, None, None).iter() {
            // The formatter percent-encodes pointer segments (for example "@" as "%40").
            let pointer = match pointer {
                Key::Str(pointer) => rawurldecode(pointer),
                Key::Int(pointer) => pointer.to_string().into_bytes(),
            };
            let property = trim_slashes(&pointer);
            let prefix = if property.is_empty() || property == b"0" {
                String::new()
            } else {
                format!("{}: ", String::from_utf8_lossy(property).replace('/', "."))
            };
            let line = content.map_or(0, |content| locate_line(content, &pointer));

            for message in messages.as_array().into_iter().flat_map(PhpArray::values) {
                let message = message.to_php_string().unwrap_or_default();
                errors.push(Violation {
                    message: format!("{prefix}{message}"),
                    line,
                });
            }
        }

        Ok(errors)
    }

    /// `trim($text, '/')`.
    fn trim_slashes(text: &[u8]) -> &[u8] {
        let start = text.iter().position(|&b| b != b'/').unwrap_or(text.len());
        let end = text
            .iter()
            .rposition(|&b| b != b'/')
            .map_or(start, |at| at + 1);
        &text[start..end]
    }

    /// `json_decode(json_encode($data, \JSON_THROW_ON_ERROR), flags: \JSON_THROW_ON_ERROR)`,
    /// or the message of the `\JsonException`.
    fn json_data(data: &Value) -> Result<Value, String> {
        let encoded = encode(data, JSON_THROW_ON_ERROR, JSON_DEPTH).map_err(|e| match e {
            EncodeFailure::Json { error, .. } => error.message().to_owned(),
            EncodeFailure::Thrown(thrown) => thrown.message.to_string_lossy().into_owned(),
        })?;
        decode_object(
            encoded.json.unwrap_or_default().as_bytes(),
            JSON_DEPTH,
            false,
        )
        .map_err(|e: JsonError| e.message().to_owned())
    }

    /// `array_map($f, $array)`.
    fn map(array: &PhpArray, f: impl Fn(&Value) -> Value) -> PhpArray {
        let mut mapped = PhpArray::new();
        for (key, value) in array.iter() {
            mapped.insert(key.clone(), f(value));
        }
        mapped
    }

    /// `toJsonData()`: replaces each tagged value with the value under its
    /// tag, as editors validate it.
    fn to_json_data(value: &Value) -> Value {
        match value {
            Value::Array(array) => Value::Array(map(array, to_json_data)),
            Value::Object(object) => {
                if let Some(tagged) = object.downcast_ref::<TaggedValue>() {
                    to_json_data(tagged.get_value())
                } else if object.downcast_ref::<StdClass>().is_some() {
                    StdClass::object(map(&to_array(value), to_json_data))
                } else {
                    value.clone()
                }
            }
            _ => value.clone(),
        }
    }

    /// `normalizeValue()`: replaces the values JSON cannot encode. An enum
    /// case without a value becomes `!php/enum Class::CASE`, as in the
    /// schemas dumped by the Config component, and binary data becomes its
    /// base64 text.
    fn normalize_value(value: &Value) -> Value {
        match value {
            Value::Array(array) => Value::Array(map(array, normalize_value)),
            Value::Object(object) => {
                if object.downcast_ref::<StdClass>().is_some() {
                    StdClass::object(map(&to_array(value), normalize_value))
                } else if let Some(tagged) = object.downcast_ref::<TaggedValue>() {
                    Value::Object(Arc::new(TaggedValue::new(
                        tagged.get_tag(),
                        normalize_value(tagged.get_value()),
                    )))
                } else if let Some(case) = object
                    .downcast_ref::<EnumCase>()
                    .filter(|case| case.value().is_none())
                {
                    Value::from(format!("!php/enum {}::{}", object.class(), case.name()))
                } else {
                    value.clone()
                }
            }
            Value::String(text) if std::str::from_utf8(text).is_err() => {
                Value::from(base64::encode(text))
            }
            _ => value.clone(),
        }
    }

    /// `loadFile()`: the content of a local `file://` URI, the only kind
    /// of reference that is followed.
    fn load_file(uri: &Uri) -> Option<Resolved> {
        let path = file_uri::to_path(uri.to_string().as_bytes())?;
        if let Some(schema) = crate::schema::embedded::contents(&path) {
            return Some(Resolved::Data(Value::from(schema)));
        }
        let path = to_path(&path).filter(|path| path.is_file())?;
        let content = std::fs::read(path).ok()?;
        Some(Resolved::Data(Value::String(PhpString::from(content))))
    }

    /// A node of the document: its 1-based line, then the lines its own
    /// children span and its indentation (-1 for the document).
    #[derive(Clone, Copy)]
    struct Node {
        line: usize,
        start: usize,
        end: usize,
        indent: Option<usize>,
    }

    /// `locateLine()`: best-effort resolution of the YAML line for a JSON
    /// Schema error path.
    ///
    /// The path is a JSON Pointer, for example `/when@prod/framework` or
    /// `/monolog/handlers/0/type`. Each segment is looked up among the
    /// direct children of the previous one, so a key nested deeper in the
    /// document is never mistaken for the one being looked for. The line of
    /// the deepest segment that could be located is returned, or 0 when
    /// even the first one could not be.
    ///
    /// A node written in flow notation (`{foo: bar}`) holds its children on
    /// its own line, so the line of the flow container is returned for them.
    fn locate_line(content: &[u8], pointer: &[u8]) -> i64 {
        let mut lines: Vec<Vec<u8>> = content.split(|&b| b == b'\n').map(<[u8]>::to_vec).collect();
        let mut node = Node {
            line: 0,
            start: 0,
            end: lines.len(),
            indent: None,
        };

        for segment in trim_slashes(pointer)
            .split(|&b| b == b'/')
            .filter(|segment| !segment.is_empty())
        {
            let segment = unescape_segment(segment);
            let item = if segment.iter().all(u8::is_ascii_digit) {
                let index = std::str::from_utf8(&segment)
                    .ok()
                    .and_then(|index| index.parse().ok());
                index.and_then(|index| locate_item(&mut lines, index, node))
            } else {
                None
            };
            // A digit that does not match a sequence item can still be a mapping key, as in "404: Not Found".
            let Some(located) = item.or_else(|| locate_key(&lines, &segment, node)) else {
                // The deepest ancestor located is a better answer than a key looked up further down.
                break;
            };
            node = located;
        }

        i64::try_from(node.line).unwrap_or(i64::MAX)
    }

    /// `str_replace(['~1', '~0'], ['/', '~'], $segment)`.
    fn unescape_segment(segment: &[u8]) -> Vec<u8> {
        let segment = crate::escaper::str_replace(segment, b"~1", b"/");
        crate::escaper::str_replace(&segment, b"~0", b"~")
    }

    /// `locateKey()`: locates a mapping key among the direct children of a
    /// node.
    fn locate_key(lines: &[Vec<u8>], key: &[u8], node: Node) -> Option<Node> {
        let mut child_indent = None;

        for (i, line_indent) in significant_lines(lines, node.start, node.end) {
            if node.indent.is_some_and(|indent| line_indent <= indent) {
                // A line at the indentation of the node itself ends it.
                break;
            }

            // Only the shallowest level in the range holds the direct children.
            let child_indent = *child_indent.get_or_insert(line_indent);

            if line_indent == child_indent && is_key(&lines[i], key) {
                return Some(Node {
                    line: i + 1,
                    start: i + 1,
                    end: end_of_node(lines, i + 1, node.end, line_indent, true),
                    indent: Some(line_indent),
                });
            }
        }

        None
    }

    /// `/^\s*(?:"$key"|'$key'|$key)\s*:(?:\s|$)/`
    fn is_key(line: &[u8], key: &[u8]) -> bool {
        static AFTER_KEY: LazyLock<Regex> =
            LazyLock::new(|| regex(r"(?-u)^[\t-\r ]*:(?:[\t-\r ]|\z)"));

        let line = trim_spaces_start(line);
        [&b"\""[..], b"'", b""].into_iter().any(|quote| {
            line.strip_prefix(quote)
                .and_then(|rest| rest.strip_prefix(key))
                .and_then(|rest| rest.strip_prefix(quote))
                .is_some_and(|rest| AFTER_KEY.is_match(rest))
        })
    }

    /// The text after PCRE's `^\s*`.
    fn trim_spaces_start(line: &[u8]) -> &[u8] {
        let start = line
            .iter()
            .position(|b| !matches!(b, b'\t'..=b'\r' | b' '))
            .unwrap_or(line.len());
        &line[start..]
    }

    /// `locateItem()`: locates the nth item of a sequence among the direct
    /// children of a node.
    fn locate_item(lines: &mut [Vec<u8>], index: usize, node: Node) -> Option<Node> {
        let mut item_indent = None;
        let mut found = 0;
        let mut item = None;

        for (i, line_indent) in significant_lines(lines, node.start, node.end) {
            let is_item = is_sequence_item(&lines[i]);

            // A sequence may be indented at the level of its parent key, so only a
            // line that is not an item ends the node at that level.
            if node
                .indent
                .is_some_and(|indent| line_indent < indent || (line_indent == indent && !is_item))
            {
                break;
            }

            if line_indent != *item_indent.get_or_insert(line_indent) || !is_item {
                continue;
            }
            if found == index {
                item = Some((i, line_indent));
                break;
            }
            found += 1;
        }
        let (i, indent) = item?;
        let end = end_of_node(lines, i + 1, node.end, indent, false);

        // Blank out the dash so a key written on the item line ("- name: a") is
        // seen as a child of the item, indented past it.
        if let Some(dash) = lines[i].iter().position(|&b| b == b'-') {
            lines[i][dash] = b' ';
        }

        Some(Node {
            line: i + 1,
            start: i,
            end,
            indent: Some(indent),
        })
    }

    /// `endOfNode()`: the line the node starting at `start` and indented at
    /// `indent` ends on, exclusive.
    fn end_of_node(
        lines: &[Vec<u8>],
        start: usize,
        end: usize,
        indent: usize,
        flush_sequence_continues: bool,
    ) -> usize {
        significant_lines(lines, start, end)
            .find(|&(i, line_indent)| {
                line_indent < indent
                    || (line_indent == indent
                        && !(flush_sequence_continues && is_sequence_item(&lines[i])))
            })
            .map_or(end, |(i, _)| i)
    }

    /// `significantLines()`: the indentation of each line in the range that
    /// carries content, with its index.
    fn significant_lines(
        lines: &[Vec<u8>],
        start: usize,
        end: usize,
    ) -> impl Iterator<Item = (usize, usize)> + '_ {
        (start..end).filter_map(|i| {
            let indent = lines[i]
                .iter()
                .position(|b| !matches!(b, b' ' | b'\t'))
                .filter(|&at| lines[i][at] != b'#')?;
            Some((i, indent))
        })
    }

    /// `/^\s*-(?:\s|$)/`
    fn is_sequence_item(line: &[u8]) -> bool {
        match trim_spaces_start(line) {
            [b'-'] => true,
            [b'-', next, ..] => matches!(next, b'\t'..=b'\r' | b' '),
            _ => false,
        }
    }
}
