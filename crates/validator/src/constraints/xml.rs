//! Port of Symfony\Component\Validator\Constraints\Xml.php and
//! XmlValidator.php: a well-formed XML string, optionally valid against an
//! XSD schema.
//!
//! The document is read with php-dom's `loadXML()` (feature `xml`; without
//! it, `new Xml()` gives upstream's `LogicException` for the missing
//! `simplexml` extension). The schema is read from its file and checked
//! with php-dom's `schemaValidateSource()`: libxml's errors for a schema it
//! rejects name the schema file, which upstream reports as an invalid XSD
//! file; here a schema that does not parse is that case. php-dom never
//! reads the network, so `schemaFlags` (always with `LIBXML_NONET`) change
//! nothing. A document or schema php-dom does not support (a DTD, an
//! external entity) is refused with a `RuntimeException` naming why.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Xml.php Constraints/XmlValidator.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// libxml's `LIBXML_NOENT`.
pub const LIBXML_NOENT: i64 = 2;
/// libxml's `LIBXML_DTDLOAD`.
pub const LIBXML_DTDLOAD: i64 = 4;
/// libxml's `LIBXML_NONET`.
pub const LIBXML_NONET: i64 = 2048;

/// The named arguments of `new Xml(...)`.
#[derive(Debug, Clone, Default)]
pub struct XmlOptions {
    pub format_message: Option<String>,
    pub schema_message: Option<String>,
    pub too_large_message: Option<String>,
    pub schema_path: Option<String>,
    pub schema_flags: Option<i64>,
    pub max_size: Option<i64>,
    pub common: Common,
}

/// `Xml`.
#[derive(Debug, Clone, PartialEq)]
pub struct Xml {
    pub base: ConstraintBase,
    pub format_message: String,
    pub schema_message: String,
    pub too_large_message: String,
    pub schema_path: Option<String>,
    pub schema_flags: i64,
    pub max_size: i64,
}

impl Xml {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Xml";

    pub const INVALID_XML_ERROR: &'static str = "0355230a-97b8-49da-b8cd-985bf3345bcf";
    pub const INVALID_SCHEMA_ERROR: &'static str = "1c2ab9d4-7d20-4f0c-83a3-3f2e6b34d7e1";
    pub const TOO_LARGE_ERROR: &'static str = "6f1aa7a3-7d4d-4f1b-9c45-1f9c2d8f3b9b";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::INVALID_XML_ERROR, "INVALID_XML_ERROR"),
        (Self::INVALID_SCHEMA_ERROR, "INVALID_SCHEMA_ERROR"),
        (Self::TOO_LARGE_ERROR, "TOO_LARGE_ERROR"),
    ];

    /// `new Xml(...)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` without the `xml` feature; a
    /// `ConstraintDefinitionException` for `LIBXML_NOENT` or
    /// `LIBXML_DTDLOAD` in the schema flags or a maximum size below 1; an
    /// `InvalidArgumentException` for a schema file that cannot be read.
    pub fn new(options: XmlOptions) -> Result<Self, Error> {
        if !cfg!(feature = "xml") {
            return Err(Error::new(
                Class::Logic,
                "The \"simplexml\" extension is required to use the Xml constraint.",
            ));
        }
        let schema_flags = options.schema_flags.unwrap_or(0);
        let max_size = options.max_size.unwrap_or(5 * 1024 * 1024);
        let definition = |message: &str| Error::new(Class::ConstraintDefinition, message);
        if schema_flags & LIBXML_NOENT != 0 {
            return Err(definition(
                "The \"schemaFlags\" option must not include LIBXML_NOENT as it enables XML external entity substitution.",
            ));
        }
        if schema_flags & LIBXML_DTDLOAD != 0 {
            return Err(definition(
                "The \"schemaFlags\" option must not include LIBXML_DTDLOAD as it enables loading of external DTDs.",
            ));
        }
        if max_size < 1 {
            return Err(definition(
                "The \"maxSize\" option must be a positive integer.",
            ));
        }

        let constraint = Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            format_message: options
                .format_message
                .unwrap_or_else(|| "This value is not valid XML.".to_owned()),
            schema_message: options.schema_message.unwrap_or_else(|| {
                "This value does not conform to the expected XSD schema.".to_owned()
            }),
            too_large_message: options.too_large_message.unwrap_or_else(|| {
                "This XML payload is too large ({{ size }} bytes): it exceeds the limit of {{ limit }} bytes."
                    .to_owned()
            }),
            schema_path: options.schema_path,
            schema_flags: schema_flags | LIBXML_NONET,
            max_size,
        };

        if let Some(schema_path) = &constraint.schema_path
            && php2rs_compatibility_tools::value::path::to_path(schema_path.as_bytes())
                .is_none_or(|path| std::fs::File::open(path).is_err())
        {
            return Err(Error::new(
                Class::InvalidArgument,
                format!("The XSD schema file \"{schema_path}\" does not exist or is unreadable."),
            ));
        }
        Ok(constraint)
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("formatMessage", Value::from(self.format_message.as_str()));
        properties.insert("schemaMessage", Value::from(self.schema_message.as_str()));
        properties.insert(
            "tooLargeMessage",
            Value::from(self.too_large_message.as_str()),
        );
        properties.insert(
            "schemaPath",
            self.schema_path.as_deref().map_or(Value::Null, Value::from),
        );
        properties.insert("schemaFlags", Value::Int(self.schema_flags));
        properties.insert("maxSize", Value::Int(self.max_size));
        properties
    }
}

impl ClassName for Xml {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Xml {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `XmlValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct XmlValidator;

impl ConstraintValidatorInterface for XmlValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Xml>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let value = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));

        let length = i64::try_from(value.len()).unwrap_or(i64::MAX);
        if length > constraint.max_size {
            context
                .build_violation(constraint.too_large_message.as_str())?
                .set_parameter("{{ size }}", Value::from(length.to_string()))
                .set_parameter("{{ limit }}", Value::from(constraint.max_size.to_string()))
                .set_code(Xml::TOO_LARGE_ERROR)
                .add_violation()?;
            return Ok(());
        }

        #[cfg(feature = "xml")]
        dom::validate(&value, constraint, context)?;
        #[cfg(not(feature = "xml"))]
        let _ = context;
        Ok(())
    }
}

#[cfg(feature = "xml")]
mod dom {
    use std::borrow::Cow;

    use php2rs_compatibility_tools::dom::{LoadError, LoadOptions, SchemaError, load_xml};
    use php2rs_compatibility_tools::value::{PhpString, Value};

    use super::Xml;
    use crate::constraint_validator::{Format, format_value};
    use crate::context::execution_context::ExecutionContext;
    use crate::exception::{Class, Error};

    fn refused(what: &str, refusal: &impl std::fmt::Display) -> Error {
        Error::new(
            Class::Runtime,
            format!("{what} is not supported: {refusal}"),
        )
    }

    /// `XmlValidator::hasMarkupDeclarations()`, for the libxml 2.9.14 of
    /// php-dom.
    ///
    /// Before libxml 2.11 for entities and 2.12 for attribute defaults, the
    /// declarations of an internal subset make the cost of parsing a document
    /// and of reading its values grow much faster than the document itself.
    /// They are looked for in the text that libxml decodes, and a document
    /// whose encoding is ambiguous or can't be decoded is refused.
    fn has_markup_declarations(value: &[u8]) -> bool {
        if value.starts_with(b"\x4C\x6F\xA7\x94") {
            return true; // EBCDIC
        }

        // in UTF-16 and UTF-32, ASCII characters become single bytes once NUL
        // bytes are removed, and some decoders skip byte order marks anywhere
        let mut texts: Vec<Vec<u8>> = Vec::new();
        if value.contains(&0) {
            texts.push(
                value
                    .iter()
                    .copied()
                    .filter(|b| !matches!(b, 0 | 0xfe | 0xff))
                    .collect(),
            );
        }

        let (encoding, value) = match value {
            [0xef, 0xbb, 0xbf, rest @ ..] => (None, rest),
            [0xfe, 0xff, rest @ ..] => (Some("UTF-16BE"), rest),
            [0xff, 0xfe, rest @ ..] => (Some("UTF-16LE"), rest),
            [0, b'<', 0, b'?', ..] => (Some("UTF-16BE"), value),
            [b'<', 0, b'?', 0, ..] => (Some("UTF-16LE"), value),
            [0, 0, 0, b'<', ..] => (Some("UTF-32BE"), value),
            [b'<', 0, 0, 0, ..] => (Some("UTF-32LE"), value),
            _ => (None, value),
        };
        let value = match encoding {
            Some(encoding) => match decode(value, encoding) {
                Some(value) => value,
                None => return true,
            },
            None => value.to_vec(),
        };

        // `/^<\?xml[^>]*+/`
        let declaration = if value.starts_with(b"<?xml") {
            let end = value.iter().position(|b| *b == b'>');
            value[..end.unwrap_or(value.len())].to_vec()
        } else {
            Vec::new()
        };
        texts.push(value);

        for name in declared_encodings(&declaration) {
            if let Some(encoding) = encoding {
                // depending on its version, libxml ignores another declared
                // encoding or switches to it anywhere
                let name = name.to_ascii_uppercase();
                if name != "UTF-8" && name != encoding[..6] && name != encoding {
                    return true;
                }
            } else if !name.eq_ignore_ascii_case("utf-8") && !name.eq_ignore_ascii_case("utf8") {
                // libxml may decode what follows with the declared encoding,
                // which must then read the declaration as is
                match texts.last().and_then(|value| decode(value, &name)) {
                    Some(text) if text.starts_with(&declaration) => texts.insert(0, text),
                    _ => return true,
                }
            }
        }

        texts.iter().any(|text| {
            contains(text, b"<!DOCTYPE")
                && (contains(text, b"<!ENTITY") || contains(text, b"<!ATTLIST"))
        })
    }

    /// `str_contains($text, $needle)`.
    fn contains(text: &[u8], needle: &[u8]) -> bool {
        text.windows(needle.len()).any(|window| window == needle)
    }

    /// The names `/encoding\s*=\s*["\']([a-z][\w.-]*+)/i` finds in an XML
    /// declaration.
    fn declared_encodings(declaration: &[u8]) -> Vec<String> {
        const ATTRIBUTE: &[u8] = b"encoding";
        // PCRE's `\s`
        let skip_spaces = |mut text: &'_ [u8]| -> usize {
            let length = text.len();
            while let [b' ' | b'\t' | b'\n' | b'\x0B' | b'\x0C' | b'\r', rest @ ..] = text {
                text = rest;
            }
            length - text.len()
        };
        let mut names = Vec::new();
        for start in 0..declaration.len() {
            let Some((attribute, rest)) = declaration[start..].split_at_checked(ATTRIBUTE.len())
            else {
                break;
            };
            if !attribute.eq_ignore_ascii_case(ATTRIBUTE) {
                continue;
            }
            let Some(rest) = rest[skip_spaces(rest)..].strip_prefix(b"=") else {
                continue;
            };
            let [b'"' | b'\'', rest @ ..] = &rest[skip_spaces(rest)..] else {
                continue;
            };
            let length = rest
                .iter()
                .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
                .count();
            if rest.first().is_some_and(u8::is_ascii_alphabetic) {
                names.push(String::from_utf8_lossy(&rest[..length]).into_owned());
            }
        }
        names
    }

    /// The document in UTF-8 when it declares an encoding that libxml gives to
    /// iconv, which php-dom refuses.
    fn with_known_encoding(value: &[u8]) -> Cow<'_, [u8]> {
        const OF_LIBXML: [&str; 6] = ["UTF-8", "UTF8", "UTF-16", "ISO-8859-1", "ASCII", "US-ASCII"];
        let Some(end) = value.iter().position(|b| *b == b'>') else {
            return Cow::Borrowed(value);
        };
        if !value.starts_with(b"<?xml") {
            return Cow::Borrowed(value);
        }
        let Some(name) = declared_encodings(&value[..end]).into_iter().next() else {
            return Cow::Borrowed(value);
        };
        if OF_LIBXML
            .iter()
            .any(|known| name.eq_ignore_ascii_case(known))
        {
            return Cow::Borrowed(value);
        }
        let Some(text) = decode(value, &name) else {
            return Cow::Borrowed(value);
        };
        // The declaration reads the same in both encodings: a document with
        // another one is refused above.
        let Some(at) = value[..end]
            .windows(name.len())
            .position(|window| window == name.as_bytes())
        else {
            return Cow::Borrowed(value);
        };
        Cow::Owned([&text[..at], b"UTF-8", &text[at + name.len()..]].concat())
    }

    /// `iconv($encoding, 'UTF-8', $content)`: `None` when the content is not
    /// valid in the encoding, or the encoding is not known (iconv's names are
    /// read as WHATWG labels, so the document is then refused).
    fn decode(content: &[u8], encoding: &str) -> Option<Vec<u8>> {
        let text = match encoding {
            "UTF-16BE" => String::from_utf16be(content).ok()?,
            "UTF-16LE" => String::from_utf16le(content).ok()?,
            "UTF-32BE" | "UTF-32LE" => {
                let (units, []) = content.as_chunks::<4>() else {
                    return None;
                };
                let read = if encoding == "UTF-32BE" {
                    u32::from_be_bytes
                } else {
                    u32::from_le_bytes
                };
                units
                    .iter()
                    .map(|unit| char::from_u32(read(*unit)))
                    .collect::<Option<String>>()?
            }
            _ => {
                let is_ascii = ["us-ascii", "ascii"]
                    .iter()
                    .any(|name| encoding.eq_ignore_ascii_case(name));
                if is_ascii && !content.is_ascii() {
                    return None;
                }
                encoding_rs::Encoding::for_label_no_replacement(encoding.as_bytes())?
                    .decode_without_bom_handling_and_without_replacement(content)?
                    .into_owned()
            }
        };
        Some(text.into_bytes())
    }

    /// The well-formedness check and the schema validation.
    pub(super) fn validate(
        value: &PhpString,
        constraint: &Xml,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        // First, check if XML is well-formed
        let document = if has_markup_declarations(value.as_bytes()) {
            None
        } else {
            match load_xml(
                &with_known_encoding(value.as_bytes()),
                LoadOptions {
                    validate_on_parse: false,
                },
            ) {
                Ok(loaded) => loaded.document,
                Err(LoadError::Empty) => None,
                Err(LoadError::Refused(refusal)) => {
                    return Err(refused("This XML document", &refusal));
                }
            }
        };
        let Some(document) = document else {
            context
                .build_violation(constraint.format_message.as_str())?
                .set_parameter(
                    "{{ value }}",
                    format_value(&Value::String(value.clone()), Format::NONE),
                )
                .set_code(Xml::INVALID_XML_ERROR)
                .add_violation()?;
            return Ok(());
        };

        // Second, validate against XML Schema if schemaPath provided
        let Some(schema_path) = constraint.schema_path.as_deref().filter(|p| !p.is_empty()) else {
            return Ok(());
        };
        let unreadable = |reason: &dyn std::fmt::Display| {
            Error::new(
                Class::Runtime,
                format!("The XSD schema file \"{schema_path}\" cannot be read: {reason}"),
            )
        };
        let Some(path) = php2rs_compatibility_tools::value::path::to_path(schema_path.as_bytes())
        else {
            return Err(unreadable(&"not a path"));
        };
        let schema_path = php2rs_compatibility_tools::value::path::realpath(schema_path.as_bytes())
            .map_or_else(
                || schema_path.to_owned(),
                |real| String::from_utf8_lossy(&real).into_owned(),
            );
        let source = std::fs::read(&path).map_err(|e| unreadable(&e))?;
        let directory = path.parent().map(std::path::Path::to_path_buf);
        let mut resolve = |location: &str| {
            let directory = directory.as_ref()?;
            std::fs::read(directory.join(location)).ok()
        };
        let schema = match php2rs_compatibility_tools::dom::Schema::parse(&source, &mut resolve) {
            Ok(schema) => schema,
            Err(SchemaError::Invalid(_)) => {
                return Err(Error::new(
                    Class::InvalidArgument,
                    format!("The XSD schema file \"{schema_path}\" is not valid."),
                ));
            }
            Err(SchemaError::Refused(refusal)) => {
                return Err(refused("This XSD schema", &refusal));
            }
        };
        let validation = schema
            .validate(&document, None)
            .map_err(|refusal| refused("This XML document", &refusal))?;
        if validation.valid {
            return Ok(());
        }
        for error in validation.errors {
            context
                .build_violation(constraint.schema_message.as_str())?
                .set_parameter("{{ error }}", Value::from(error.message.as_str()))
                .set_parameter("{{ line }}", Value::Int(i64::from(error.line)))
                .set_code(Xml::INVALID_SCHEMA_ERROR)
                .add_violation()?;
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        #![allow(non_snake_case, reason = "the tests have upstream's names")]

        use super::has_markup_declarations;

        /// `mb_convert_encoding($text, 'UTF-32BE', 'UTF-8')`.
        fn utf32be(text: &str) -> Vec<u8> {
            text.chars()
                .flat_map(|c| u32::from(c).to_be_bytes())
                .collect()
        }

        #[test]
        fn testMarkupDeclarationsAreFoundBehindByteOrderMarks() {
            for (before, after) in [
                // document type
                ("<!", "DOCTYPE test [<!ENTITY x \"x\">]><test>&x;</test>"),
                // attribute list
                ("<!DOCTYPE test [<!", "ATTLIST test a CDATA \"b\">]><test/>"),
                // entity
                (
                    "<?xml version=\"1.0\"?><!DOCTYPE test [<!ENT",
                    "ITY x \"x\">]><test>&x;</test>",
                ),
            ] {
                let value = [utf32be(before), b"\0\0\xFE\xFF".to_vec(), utf32be(after)].concat();
                assert!(has_markup_declarations(&value), "{before}");
            }
        }
    }
}
