//! Port of Symfony\Component\Serializer\Encoder\CsvEncoder.php: encodes
//! and decodes CSV data, nested arrays as dotted headers.
//!
//! `fgetcsv()` and `fputcsv()` are [`crate::php::csv`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Encoder/CsvEncoder.php

use std::collections::{HashMap, HashSet};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_php_call_stack::with_room;

use super::{DecoderInterface, EncoderInterface};
use crate::exception::Error;
use crate::mapping::array_merge;
use crate::php::csv::{CsvReader, fputcsv};
use crate::{Context, Result, SerializerComponent, php};

/// `CsvEncoder::FORMAT`.
pub const FORMAT: &str = "csv";
/// `CsvEncoder::DELIMITER_KEY`.
pub const DELIMITER_KEY: &str = "csv_delimiter";
/// `CsvEncoder::ENCLOSURE_KEY`.
pub const ENCLOSURE_KEY: &str = "csv_enclosure";
/// `CsvEncoder::KEY_SEPARATOR_KEY`.
pub const KEY_SEPARATOR_KEY: &str = "csv_key_separator";
/// `CsvEncoder::HEADERS_KEY`: a list of column names (for example
/// `['name', 'user.email']`) that orders the columns when encoding, any
/// extra column being appended after them.
///
/// When encoding, an associative array (for example
/// `['Name' => 'name', 'Email' => 'user.email']`) maps each column label to
/// the path it reads from the flattened row; only the listed columns are
/// then emitted, in the listed order.
pub const HEADERS_KEY: &str = "csv_headers";
/// `CsvEncoder::ESCAPE_FORMULAS_KEY`.
pub const ESCAPE_FORMULAS_KEY: &str = "csv_escape_formulas";
/// `CsvEncoder::AS_COLLECTION_KEY`.
pub const AS_COLLECTION_KEY: &str = "as_collection";
/// `CsvEncoder::NO_HEADERS_KEY`.
pub const NO_HEADERS_KEY: &str = "no_headers";
/// `CsvEncoder::END_OF_LINE`.
pub const END_OF_LINE: &str = "csv_end_of_line";
/// `CsvEncoder::OUTPUT_UTF8_BOM_KEY`.
pub const OUTPUT_UTF8_BOM_KEY: &str = "output_utf8_bom";

const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";

const FORMULAS_START_CHARACTERS: &[u8] = b"=-+@\t\r\n";

/// PHP frees nested arrays recursively, so a deep enough header can
/// overflow the C stack.
const MAX_HEADER_DEPTH: usize = 512;

/// Each row walks the levels of its headers again and creates their
/// arrays, so both are bounded by the size of the data.
const MAX_LEVELS_PER_BYTE: i64 = 16;
const MAX_ARRAYS_PER_BYTE: i64 = 4;

/// `CsvEncoder`.
#[derive(Debug, Clone)]
pub struct CsvEncoder {
    default_context: PhpArray,
}

impl Default for CsvEncoder {
    fn default() -> Self {
        Self::new(&PhpArray::new())
    }
}

/// The options `getCsvOptions()` gives.
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's option list, as getCsvOptions() returns it"
)]
struct Options {
    delimiter: Value,
    enclosure: Value,
    key_separator: Vec<u8>,
    headers: PhpArray,
    escape_formulas: bool,
    output_bom: bool,
    as_collection: bool,
}

/// `(string) $value`.
fn to_bytes(value: &Value) -> Result<Vec<u8>> {
    php2rs_compatibility_tools::value::ops::to_string(value)
        .map(|s| s.as_bytes().to_vec())
        .map_err(Error::php)
}

/// The single byte a `fgetcsv()`/`fputcsv()` argument must be.
fn single_byte(value: &Value, function: &str, argument: &str) -> Result<u8> {
    let bytes = to_bytes(value)?;
    match bytes.as_slice() {
        [byte] => Ok(*byte),
        _ => Err(Error::php(Thrown::new(
            "ValueError",
            format!("{function}(): {argument} must be a single character"),
            0,
        ))),
    }
}

/// Whether `substr((string) $value, 0, 1)` is a formula's first character.
fn starts_formula(value: &Value) -> Result<bool> {
    Ok(to_bytes(value)?
        .first()
        .is_some_and(|b| FORMULAS_START_CHARACTERS.contains(b)))
}

/// `"'".$value`.
fn escaped(value: &Value) -> Result<Value> {
    let mut bytes = vec![b'\''];
    bytes.extend(to_bytes(value)?);
    Ok(Value::String(PhpString::from(bytes)))
}

impl CsvEncoder {
    /// `new CsvEncoder($defaultContext)`.
    pub fn new(default_context: &PhpArray) -> Self {
        let mut defaults = PhpArray::new();
        defaults.insert(DELIMITER_KEY, Value::from(","));
        defaults.insert(ENCLOSURE_KEY, Value::from("\""));
        defaults.insert(END_OF_LINE, Value::from("\n"));
        defaults.insert(ESCAPE_FORMULAS_KEY, Value::Bool(false));
        defaults.insert(HEADERS_KEY, Value::Array(PhpArray::new()));
        defaults.insert(KEY_SEPARATOR_KEY, Value::from("."));
        defaults.insert(NO_HEADERS_KEY, Value::Bool(false));
        defaults.insert(AS_COLLECTION_KEY, Value::Bool(true));
        defaults.insert(OUTPUT_UTF8_BOM_KEY, Value::Bool(false));
        Self {
            default_context: array_merge(&defaults, default_context),
        }
    }

    /// `$context[$key] ?? $this->defaultContext[$key]`.
    fn option(&self, context: &Context, key: &str) -> Value {
        php::option(context, &self.default_context, key)
            .cloned()
            .unwrap_or(Value::Null)
    }

    fn get_csv_options(&self, context: &Context) -> Result<Options> {
        let headers = match self.option(context, HEADERS_KEY) {
            Value::Array(headers) => headers,
            other => {
                return Err(Error::invalid_argument(format!(
                    "The \"{HEADERS_KEY}\" context variable must be an array or null, given \"{}\".",
                    other.debug_type()
                )));
            }
        };
        Ok(Options {
            delimiter: self.option(context, DELIMITER_KEY),
            enclosure: self.option(context, ENCLOSURE_KEY),
            key_separator: to_bytes(&self.option(context, KEY_SEPARATOR_KEY))?,
            headers,
            escape_formulas: self.option(context, ESCAPE_FORMULAS_KEY).is_truthy(),
            output_bom: self.option(context, OUTPUT_UTF8_BOM_KEY).is_truthy(),
            as_collection: self.option(context, AS_COLLECTION_KEY).is_truthy(),
        })
    }

    /// `flatten($array, $result, $keySeparator, $parentKey,
    /// $escapeFormulas)`.
    fn flatten(
        array: &Value,
        result: &mut PhpArray,
        key_separator: &[u8],
        parent_key: &[u8],
        escape_formulas: bool,
    ) -> Result<()> {
        for (key, value) in php::iterate(array).map_err(Error::php)? {
            let mut path = parent_key.to_vec();
            path.extend(to_bytes(&key)?);
            if php::is_iterable(&value) {
                path.extend_from_slice(key_separator);
                // The next level of the data: PHP's stack grows
                with_room(|| Self::flatten(&value, result, key_separator, &path, escape_formulas))?;
            } else {
                let column = Key::from_bytes(&path);
                if result.get(&column).is_some() {
                    return Err(Error::not_encodable(format!(
                        "Multiple values map to the CSV column \"{}\".",
                        String::from_utf8_lossy(&path)
                    )));
                }
                let value = if escape_formulas && starts_formula(&value)? {
                    escaped(&value)?
                } else {
                    // Ensures an actual value is used when dealing with true and false
                    match value {
                        Value::Bool(false) => Value::Int(0),
                        Value::Bool(true) => Value::Int(1),
                        other => other,
                    }
                };
                result.insert(column, value);
            }
        }
        Ok(())
    }
}

/// `extractHeaders($data)`: every key of the rows, each after the key
/// that comes before it in its row.
fn extract_headers(data: &[PhpArray]) -> Vec<Key> {
    let mut headers: Vec<Key> = Vec::new();
    let mut flipped: HashMap<Key, usize> = HashMap::new();
    for row in data {
        let mut previous: Option<&Key> = None;
        for header in row.keys() {
            if flipped.contains_key(header) {
                previous = Some(header);
                continue;
            }
            let n = match previous.and_then(|p| flipped.get(p)) {
                None => headers.len(),
                Some(&p) => p + 1,
            };
            headers.insert(n, header.clone());
            for (i, h) in headers.iter().enumerate().skip(n) {
                flipped.insert(h.clone(), i);
            }
            previous = Some(header);
        }
    }
    headers
}

/// `array_unique(array_merge(array_values($headers),
/// $this->extractHeaders($data)))`.
fn merge_headers(user_headers: &PhpArray, rows: &[PhpArray]) -> Result<Vec<Value>> {
    let mut seen = HashSet::new();
    let mut headers: Vec<Value> = Vec::new();
    let own = extract_headers(rows);
    for header in user_headers
        .values()
        .cloned()
        .chain(own.iter().map(Key::to_value))
    {
        if seen.insert(to_bytes(&header)?) {
            headers.push(header);
        }
    }
    Ok(headers)
}

/// A row for an associative `HEADERS_KEY`: the keys are the CSV column
/// labels, the values are the paths into the flattened row. Only the
/// listed columns are emitted, in the listed order, and no extra column is
/// appended.
fn remap(row: &PhpArray, headers: &PhpArray) -> PhpArray {
    headers
        .iter()
        .map(|(label, path)| {
            let value = Key::from_value(path)
                .and_then(|path| row.get(&path))
                .filter(|value| !value.is_null())
                .cloned()
                .unwrap_or_else(|| Value::from(""));
            (label.clone(), value)
        })
        .collect()
}

/// The rows of a CSV document as `readRows()` gives them: the empty lines
/// before the first record count only in a single-column document; later
/// empty lines are skipped in a document with more columns.
fn read_rows(
    reader: &mut CsvReader<'_>,
    delimiter: u8,
    enclosure: u8,
) -> Vec<Vec<Option<Vec<u8>>>> {
    let empty = |cols: &[Option<Vec<u8>>]| matches!(cols, [None]);
    let mut empty_lines = 0;
    let mut cols = reader.fgetcsv(delimiter, enclosure);
    while cols.as_deref().is_some_and(empty) {
        empty_lines += 1;
        cols = reader.fgetcsv(delimiter, enclosure);
    }
    let skip_empty_lines = cols.as_ref().is_some_and(|c| c.len() > 1);
    let mut rows = Vec::new();
    if !skip_empty_lines {
        rows.extend((0..empty_lines).map(|_| vec![None]));
    }
    while let Some(row) = cols {
        if !skip_empty_lines || !empty(&row) {
            rows.push(row);
        }
        cols = reader.fgetcsv(delimiter, enclosure);
    }
    rows
}

/// A part of a header: a name, or the column's index for an empty name.
#[derive(Debug, Clone, PartialEq, Eq)]
enum HeaderPart {
    Name(Vec<u8>),
    Index(i64),
}

impl HeaderPart {
    /// The key of this part in the header at `index`: the index for an
    /// empty name.
    fn key(&self, index: i64) -> Key {
        match self {
            Self::Name(name) if name.is_empty() => Key::Int(index),
            Self::Name(name) => Key::from_bytes(name),
            Self::Index(index) => Key::Int(*index),
        }
    }
}

/// `explode($separator, $string, $limit)` with a positive limit.
fn explode(separator: &[u8], string: &[u8], limit: usize) -> Result<Vec<Vec<u8>>> {
    if separator.is_empty() {
        return Err(Error::php(Thrown::new(
            "ValueError",
            "explode(): Argument #1 ($separator) must not be empty",
            0,
        )));
    }
    let mut parts = Vec::new();
    let mut rest = string;
    while parts.len() + 1 < limit {
        let Some(at) = rest.windows(separator.len()).position(|w| w == separator) else {
            break;
        };
        parts.push(rest[..at].to_vec());
        rest = &rest[at + separator.len()..];
    }
    parts.push(rest.to_vec());
    Ok(parts)
}

fn too_deep() -> Error {
    Error::not_encodable("CSV headers are nested too deeply for the size of the data.")
}

fn is_empty_string(value: &Value) -> bool {
    matches!(value, Value::String(s) if s.is_empty())
}

/// `$arr = &$item; ... $arr[$headerName] = $value` along `path`, with the
/// array budget. The result is how much of the path names a column that is
/// both an empty value and a nested array, if any.
fn assign(
    array: &mut PhpArray,
    path: &[Key],
    value: Value,
    array_budget: &mut i64,
) -> Result<Option<usize>> {
    let Some((key, rest)) = path.split_first() else {
        return Ok(None);
    };
    let mut current = array.get(key).filter(|v| !v.is_null());
    let mut empty_parent = None;
    if let Some(own) = current
        && rest.is_empty() == matches!(own, Value::Array(_))
    {
        if !is_empty_string(if rest.is_empty() { &value } else { own }) {
            return Err(Error::not_encodable(format!(
                "CSV header \"{}\" cannot be both a value and a nested array.",
                String::from_utf8_lossy(&key.bytes())
            )));
        }
        // the encoder writes both columns when the value is null in some rows and nested in others
        empty_parent = Some(1);
        if rest.is_empty() {
            return Ok(empty_parent);
        }
        current = None;
    }
    if rest.is_empty() {
        array.insert(key.clone(), value);
        return Ok(None);
    }
    if current.is_none() {
        *array_budget -= 1;
        if *array_budget < 0 {
            return Err(too_deep());
        }
        array.insert(key.clone(), Value::Array(PhpArray::new()));
    }
    match array.get_mut(key) {
        Some(Value::Array(inner)) => {
            let deeper = assign(inner, rest, value, array_budget)?;
            Ok(deeper.map(|length| length + 1).or(empty_parent))
        }
        _ => Ok(empty_parent),
    }
}

/// Whether every value is an empty string, as `array_walk_recursive()`
/// reads them.
fn is_empty(array: &PhpArray) -> bool {
    array.values().all(|value| match value {
        Value::Array(inner) => is_empty(inner),
        value => is_empty_string(value),
    })
}

/// Sets the nested array at `path` to an empty string when it holds only
/// empty strings.
fn empty_parent(array: &mut PhpArray, path: &[Key]) {
    let Some((key, rest)) = path.split_first() else {
        return;
    };
    if let Some(Value::Array(inner)) = array.get_mut(key) {
        if !rest.is_empty() {
            empty_parent(inner, rest);
        } else if is_empty(inner) {
            array.insert(key.clone(), Value::from(""));
        }
    }
}

impl EncoderInterface for CsvEncoder {
    fn encode(&self, data: &Value, _format: &str, context: &Context) -> Result<PhpString> {
        let rows: Vec<Value> = if !php::is_iterable(data) {
            vec![Value::Array(PhpArray::list([data.clone()]))]
        } else if matches!(data, Value::Array(a) if a.is_empty()) {
            vec![Value::Array(PhpArray::new())]
        } else {
            // Generators can only be iterated once: the pairs are read once.
            let pairs = php::iterate(data).map_err(Error::php)?;
            let mut array = PhpArray::new();
            for (key, value) in pairs {
                let key = Key::from_value(&key).unwrap_or(Key::Int(0));
                if matches!(data, Value::Array(_)) {
                    array.insert(key, value);
                } else {
                    php::insert_item(&mut array, key, value);
                }
            }
            // Sequential arrays of arrays are considered as collections
            let collection = array.iter().enumerate().all(|(i, (key, value))| {
                i64::try_from(i).is_ok_and(|i| *key == Key::Int(i))
                    && matches!(value, Value::Array(_))
            });
            if collection {
                array.values().cloned().collect()
            } else {
                vec![Value::Array(array)]
            }
        };

        let options = self.get_csv_options(context)?;
        let delimiter = single_byte(&options.delimiter, "fputcsv", "Argument #3 ($separator)");
        let enclosure = single_byte(&options.enclosure, "fputcsv", "Argument #4 ($enclosure)");

        let mut flattened_rows = Vec::with_capacity(rows.len());
        for row in &rows {
            let mut flattened = PhpArray::new();
            Self::flatten(
                row,
                &mut flattened,
                &options.key_separator,
                b"",
                options.escape_formulas,
            )?;
            flattened_rows.push(flattened);
        }

        let headers = if options.headers.is_list() {
            merge_headers(&options.headers, &flattened_rows)?
        } else {
            for row in &mut flattened_rows {
                *row = remap(row, &options.headers);
            }
            options.headers.keys().map(Key::to_value).collect()
        };
        let end_of_line = to_bytes(&self.option(context, END_OF_LINE))?;

        let mut out = Vec::new();
        if !self.option(context, NO_HEADERS_KEY).is_truthy() {
            let mut header_row = Vec::with_capacity(headers.len());
            for header in &headers {
                let header = if options.escape_formulas && starts_formula(header)? {
                    escaped(header)?
                } else {
                    header.clone()
                };
                header_row.push(to_bytes(&header)?);
            }
            out.extend(fputcsv(
                &header_row,
                delimiter.clone()?,
                enclosure.clone()?,
                &end_of_line,
            ));
        }

        let mut filled = PhpArray::new();
        for header in &headers {
            if let Some(key) = Key::from_value(header) {
                filled.insert(key, Value::from(""));
            }
        }
        for row in &flattened_rows {
            let mut record = filled.clone();
            for (key, value) in row.iter() {
                record.insert(key.clone(), value.clone());
            }
            let fields = record.values().map(to_bytes).collect::<Result<Vec<_>>>()?;
            out.extend(fputcsv(
                &fields,
                delimiter.clone()?,
                enclosure.clone()?,
                &end_of_line,
            ));
        }

        if options.output_bom {
            if std::str::from_utf8(&out).is_err() {
                return Err(Error::unexpected_value(
                    "You are trying to add a UTF-8 BOM to a non UTF-8 text.",
                ));
            }
            let mut with_bom = UTF8_BOM.to_vec();
            with_bom.extend(out);
            out = with_bom;
        }

        Ok(PhpString::from(out))
    }

    fn supports_encoding(&self, format: &str, _context: &Context) -> bool {
        format == FORMAT
    }
}

impl DecoderInterface for CsvEncoder {
    fn decode(&self, data: &[u8], _format: &str, context: &Context) -> Result<Value> {
        let mut reader = CsvReader::new(data);
        if data.starts_with(UTF8_BOM) {
            reader.seek(UTF8_BOM.len());
        }

        let length = i64::try_from(data.len()).unwrap_or(i64::MAX);
        let mut level_budget = MAX_LEVELS_PER_BYTE.saturating_mul(length);
        let mut array_budget = MAX_ARRAYS_PER_BYTE.saturating_mul(length);

        let options = self.get_csv_options(context)?;
        let delimiter = single_byte(&options.delimiter, "fgetcsv", "Argument #3 ($separator)")?;
        let enclosure = single_byte(&options.enclosure, "fgetcsv", "Argument #4 ($enclosure)")?;

        let no_headers = self.option(context, NO_HEADERS_KEY).is_truthy();

        let mut headers: Vec<Vec<HeaderPart>> = Vec::new();
        // the keys of the headers, shared by all the rows
        let mut paths: Vec<Vec<Key>> = Vec::new();
        let mut is_first = true;
        let mut header_width = 0;
        let mut result: Vec<Value> = Vec::new();

        for cols in read_rows(&mut reader, delimiter, enclosure) {
            let nb_cols = cols.len();

            if is_first || (no_headers && nb_cols > header_width) {
                header_width = nb_cols;
                if no_headers {
                    for i in headers.len()..nb_cols {
                        let index = i64::try_from(i).unwrap_or(i64::MAX);
                        match options
                            .headers
                            .get(&Key::Int(index))
                            .filter(|v| !v.is_null())
                        {
                            Some(header) => headers.push(
                                explode(&options.key_separator, &to_bytes(header)?, usize::MAX)?
                                    .into_iter()
                                    .map(HeaderPart::Name)
                                    .collect(),
                            ),
                            None => headers.push(vec![HeaderPart::Index(index)]),
                        }
                    }
                } else {
                    for col in &cols {
                        let header = explode(
                            &options.key_separator,
                            col.as_deref().unwrap_or_default(),
                            MAX_HEADER_DEPTH + 1,
                        )?;
                        if header.len() > MAX_HEADER_DEPTH {
                            return Err(Error::not_encodable(format!(
                                "CSV headers cannot be nested more than {MAX_HEADER_DEPTH} levels deep."
                            )));
                        }
                        headers.push(header.into_iter().map(HeaderPart::Name).collect());
                    }
                    is_first = false;
                    continue;
                }
                is_first = false;
            }

            for (i, header) in headers.iter().enumerate().skip(paths.len()) {
                let index = i64::try_from(i).unwrap_or(i64::MAX);
                paths.push(header.iter().map(|part| part.key(index)).collect());
            }

            let mut item = PhpArray::new();
            let mut empty_parents: Vec<(Vec<&HeaderPart>, &[Key])> = Vec::new();
            for (i, col) in cols.iter().enumerate().take(header_width) {
                let header = &headers[i];
                level_budget -= i64::try_from(header.len()).unwrap_or(i64::MAX);
                if level_budget < 0 {
                    return Err(too_deep());
                }
                let path = &paths[i];
                let value = col
                    .as_ref()
                    .map_or(Value::Null, |c| Value::String(PhpString::from(c.clone())));
                if let Some(length) = assign(&mut item, path, value, &mut array_budget)? {
                    let names: Vec<&HeaderPart> = header.iter().take(length).collect();
                    let path = &path[..length];
                    match empty_parents.iter_mut().find(|(own, _)| *own == names) {
                        Some((_, own)) => *own = path,
                        None => empty_parents.push((names, path)),
                    }
                }
            }
            for (_, path) in &empty_parents {
                empty_parent(&mut item, path);
            }

            result.push(Value::Array(item));
        }

        if options.as_collection || result.len() != 1 {
            return Ok(Value::Array(PhpArray::list(result)));
        }

        // If there is only one data line in the document, return it (the line), the result is not considered as a collection
        Ok(result.swap_remove(0))
    }

    fn supports_decoding(&self, format: &str, _context: &Context) -> bool {
        format == FORMAT
    }
}

impl SerializerComponent for CsvEncoder {
    fn default_context(&self) -> Option<PhpArray> {
        Some(self.default_context.clone())
    }

    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Encoder\\CsvEncoder".to_owned()
    }

    fn as_encoder(&self) -> Option<&dyn EncoderInterface> {
        Some(self)
    }

    fn as_decoder(&self) -> Option<&dyn DecoderInterface> {
        Some(self)
    }
}
