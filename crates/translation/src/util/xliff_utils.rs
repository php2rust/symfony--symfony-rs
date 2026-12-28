//! Port of Symfony\Component\Translation\Util\XliffUtils.php, on
//! `php-dom` (PLAN.md decision 9).
//!
//! `validateSchema()` validates against the XLIFF 1.2 transitional, 2.0 or
//! 2.2 schema that symfony/translation ships (copied to `resources/`),
//! with the `xml.xsd` import rewritten to a `file:` URL as upstream does.
//! php-dom reads imports only through a resolver: the one here supplies the
//! bundled `xml.xsd` for that URL and nothing else. Upstream's `phar://`
//! branches (a temporary copy of `xml.xsd`) have no counterpart, since the
//! schemas are part of the binary. An XLIFF 1.2 document is validated against
//! the subset schema first (upstream's, copied too), and against the full one
//! only when the subset refuses it. Upstream also reports the errors that
//! libxml kept from before the call; php-dom gives each call its own errors,
//! so there are none.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Util/XliffUtils.php

use std::fmt::Write as _;

use php2rs_compatibility_tools::dom::{
    Document, ErrorLevel, Refusal, RefusalReason, libxml_use_internal_errors,
    schema_validate_source,
};

use crate::exception::{Class, Error};

const XLIFF_20_NS: &str = "urn:oasis:names:tc:xliff:document:2.0";
const XLIFF_22_NS: &str = "urn:oasis:names:tc:xliff:document:2.2";
const XSI_NS: &str = "http://www.w3.org/2001/XMLSchema-instance";
const XSD_NS: &str = "http://www.w3.org/2001/XMLSchema";
/// The built-in simple types of XML Schema 1.0.
const XSD_TYPES: [&str; 45] = [
    "anySimpleType",
    "string",
    "boolean",
    "decimal",
    "float",
    "double",
    "duration",
    "dateTime",
    "time",
    "date",
    "gYearMonth",
    "gYear",
    "gMonthDay",
    "gDay",
    "gMonth",
    "hexBinary",
    "base64Binary",
    "anyURI",
    "QName",
    "NOTATION",
    "normalizedString",
    "token",
    "language",
    "NMTOKEN",
    "NMTOKENS",
    "Name",
    "NCName",
    "ID",
    "IDREF",
    "IDREFS",
    "ENTITY",
    "ENTITIES",
    "integer",
    "nonPositiveInteger",
    "negativeInteger",
    "long",
    "int",
    "short",
    "byte",
    "nonNegativeInteger",
    "unsignedLong",
    "unsignedInt",
    "unsignedShort",
    "unsignedByte",
    "positiveInteger",
];
const XLIFF_12: &[u8] = include_bytes!("../../resources/schemas/xliff-core-1.2-transitional.xsd");
const XLIFF_12_SUBSET: &[u8] = include_bytes!("../../resources/schemas/xliff-core-1.2-subset.xsd");
const XLIFF_20: &[u8] = include_bytes!("../../resources/schemas/xliff-core-2.0.xsd");
const XLIFF_22: &[u8] = include_bytes!("../../resources/schemas/xliff-core-2.2.xsd");
const XML_XSD: &[u8] = include_bytes!("../../resources/schemas/xml.xsd");

/// `__DIR__.'/../Resources/schemas/xml.xsd'`: where this crate keeps it.
const XML_XSD_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/resources/schemas/xml.xsd");

/// One entry of `validateSchema()`'s list (from `libxml_get_errors()`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XmlError {
    /// `'WARNING'` or `'ERROR'` (fatal errors are `'ERROR'` too).
    pub level: &'static str,
    pub code: u32,
    /// Trimmed.
    pub message: String,
    /// The document's URL, or `'n/a'`.
    pub file: String,
    pub line: u32,
    pub column: u32,
}

/// What a validation that php-dom could not run gives instead of errors:
/// a schema or document construct it does not model (decision 14's
/// counterpart for schemas), with its location.
pub type ValidationRefusal = Refusal;

/// `XliffUtils`: static methods only, as upstream.
pub struct XliffUtils {
    _private: (),
}

impl XliffUtils {
    /// `getVersionNumber($dom)`: the `version` attribute of the first
    /// `xliff` element that has one (an element named `xliff` with any
    /// namespace, an attribute `version` with any prefix, the first one), else `'1.2'`.
    /// Upstream's fallback to the `xmlns` attribute never applies: in PHP's
    /// DOM a namespace declaration is not an attribute.
    pub fn get_version_number(dom: &Document) -> String {
        for xliff in dom.get_elements_by_tag_name(dom.root(), "xliff") {
            if let Some(version) = named_item(dom.attributes(xliff), "version") {
                return version.to_owned();
            }
        }
        "1.2".to_owned()
    }

    /// `validateSchema($dom)`: libxml's errors, or none when the document
    /// is valid. `Err(Class::InvalidArgument)` for a version without a
    /// schema; a refusal when php-dom cannot validate the document.
    pub fn validate_schema(
        dom: &Document,
    ) -> Result<Result<Vec<XmlError>, ValidationRefusal>, Error> {
        let version = Self::get_version_number(dom);
        let internal_errors = libxml_use_internal_errors(Some(true));
        let document_file = std::env::current_dir().ok().map(|cwd| {
            let mut url = cwd.to_string_lossy().into_owned();
            url.push('/');
            url
        });

        // the subset compiles faster than the full XLIFF 1.2 schema, and the
        // documents it accepts are valid against the full schema too
        if version == "1.2"
            && schema_validate_source(
                dom,
                XLIFF_12_SUBSET,
                &mut |_: &str| None,
                document_file.as_deref(),
            )
            .is_ok_and(|result| result.valid)
        {
            libxml_use_internal_errors(Some(internal_errors));
            return Ok(Ok(Vec::new()));
        }

        let schema = match get_schema(&version) {
            // Keep accepting XLIFF 2.2 files written with the legacy 2.0 namespace.
            Ok(schema)
                if version == "2.2"
                    && dom.document_element().and_then(|e| dom.namespace_uri(e))
                        == Some(XLIFF_20_NS) =>
            {
                str_replace(&schema, XLIFF_22_NS.as_bytes(), XLIFF_20_NS.as_bytes())
            }
            Ok(schema) => schema,
            Err(e) => {
                // upstream throws with the setting still on
                return Err(e);
            }
        };
        let new_path = Self::get_file_url(XML_XSD_PATH.as_bytes());
        let mut resolve = |location: &str| -> Option<Vec<u8>> {
            (location.as_bytes() == new_path.as_slice()).then(|| XML_XSD.to_vec())
        };

        let result =
            match schema_validate_source(dom, &schema, &mut resolve, document_file.as_deref()) {
                Ok(result) => result,
                Err(refusal) => {
                    libxml_use_internal_errors(Some(internal_errors));
                    return Ok(
                        match xsi_type_error(dom, &schema, &refusal, document_file) {
                            Some(error) => Ok(vec![error]),
                            None => Err(refusal),
                        },
                    );
                }
            };

        libxml_use_internal_errors(Some(internal_errors));
        if !result.valid {
            return Ok(Ok(result
                .errors
                .into_iter()
                .map(|e| XmlError {
                    level: if e.level == ErrorLevel::Warning {
                        "WARNING"
                    } else {
                        "ERROR"
                    },
                    code: e.code,
                    message: e.message.trim().to_owned(),
                    file: e
                        .file
                        .filter(|f| !f.is_empty() && f != "0")
                        .unwrap_or_else(|| "n/a".to_owned()),
                    line: e.line,
                    column: e.column,
                })
                .collect()));
        }

        // $dom->normalizeDocument(): an identity on what php-dom parses
        // (php-dom README).
        Ok(Ok(Vec::new()))
    }

    /// `getErrorsAsString($xmlErrors)`. Upstream compares the level
    /// (`'WARNING'` or `'ERROR'`) with the integer `LIBXML_ERR_WARNING`,
    /// which never matches: every line says `ERROR`.
    pub fn get_errors_as_string(errors: &[XmlError]) -> String {
        let mut out = String::new();
        for error in errors {
            // Writing to a String cannot fail.
            let _ = writeln!(
                out,
                "[ERROR {}] {} (in {} - line {}, column {})",
                error.code, error.message, error.file, error.line, error.column
            );
        }
        out
    }

    /// `getFileUrl($path)` (private upstream; `XliffUtilsTest` reaches it by
    /// reflection): `file:///` and the path's `/`-separated parts through
    /// `rawurlencode()`.
    pub fn get_file_url(path: &[u8]) -> Vec<u8> {
        let mut url = b"file:///".to_vec();
        let normalized;
        let mut parts: Vec<&[u8]> = if cfg!(windows) {
            normalized = path
                .iter()
                .map(|&b| if b == b'\\' { b'/' } else { b })
                .collect::<Vec<u8>>();
            normalized.split(|&b| b == b'/').collect()
        } else {
            path.split(|&b| b == b'/').collect()
        };
        if cfg!(windows) && !parts.is_empty() {
            url.extend_from_slice(parts.remove(0));
            url.push(b'/');
        }
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                url.push(b'/');
            }
            rawurlencode(part, &mut url);
        }
        url
    }
}

/// `$attributes->getNamedItem($name)`: the first attribute, in document
/// order, whose local name is `name`, whatever its prefix (recorded).
fn named_item<'a>(
    attributes: &'a [php2rs_compatibility_tools::dom::Attribute],
    name: &str,
) -> Option<&'a str> {
    attributes
        .iter()
        .find(|a| a.local_name == name)
        .map(|a| a.value.as_str())
}

/// `getSchema($xliffVersion)`.
fn get_schema(version: &str) -> Result<Vec<u8>, Error> {
    let (source, xml_uri): (&[u8], &[u8]) = match version {
        "1.2" => (XLIFF_12, b"http://www.w3.org/2001/xml.xsd"),
        // XLIFF 2.1 documents are validated against the 2.0 schema, as
        // upstream does.
        "2.0" | "2.1" => (XLIFF_20, b"informativeCopiesOf3rdPartySchemas/w3c/xml.xsd"),
        "2.2" => (XLIFF_22, b"informativeCopiesOf3rdPartySchemas/w3c/xml.xsd"),
        _ => {
            return Err(Error::new(
                Class::InvalidArgument,
                format!("No support implemented for loading XLIFF version \"{version}\"."),
            ));
        }
    };
    let new_path = XliffUtils::get_file_url(XML_XSD_PATH.as_bytes());
    Ok(str_replace(source, xml_uri, &new_path))
}

fn str_replace(haystack: &[u8], search: &[u8], replace: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(haystack.len());
    let mut i = 0;
    while i < haystack.len() {
        if haystack[i..].starts_with(search) {
            out.extend_from_slice(replace);
            i += search.len();
        } else {
            out.push(haystack[i]);
            i += 1;
        }
    }
    out
}

/// `rawurlencode()`: everything but `A-Z a-z 0-9 - _ . ~` as `%XX`.
fn rawurlencode(bytes: &[u8], out: &mut Vec<u8>) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for &b in bytes {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b);
        } else {
            out.extend_from_slice(&[b'%', HEX[usize::from(b >> 4)], HEX[usize::from(b & 15)]]);
        }
    }
}

/// libxml's error for an `xsi:type` attribute that names a simple type of
/// XML Schema (not derived from the element's type) or a type that the schema
/// does not have. php-dom does not model `xsi:type` and stops there, so this
/// is the only error given. `None` for a type of the schema itself: the
/// refusal stays.
fn xsi_type_error(
    dom: &Document,
    schema: &[u8],
    refusal: &Refusal,
    document_file: Option<String>,
) -> Option<XmlError> {
    let RefusalReason::UnsupportedInstance { what } = &refusal.reason else {
        return None;
    };
    if what != "xsi:type" {
        return None;
    }
    let (element, value) = dom
        .get_elements_by_tag_name(dom.root(), "*")
        .into_iter()
        .filter(|&element| dom.line(element) == refusal.line)
        .find_map(|element| {
            dom.attributes(element)
                .iter()
                .find(|a| a.local_name == "type" && a.namespace_uri.as_deref() == Some(XSI_NS))
                .map(|a| (element, a.value.trim()))
        })?;

    let (prefix, name) = match value.split_once(':') {
        Some((prefix, name)) => (Some(prefix), name),
        None => (None, value),
    };
    let namespace = dom.lookup_namespace_uri(element, prefix);
    let (code, problem) = if namespace == Some(XSD_NS) && XSD_TYPES.contains(&name) {
        (
            1852,
            format!(
                "The type definition '{{{XSD_NS}}}{name}', specified by xsi:type, is blocked or \
                 not validly derived from the type definition of the element declaration."
            ),
        )
    } else {
        let declaration = format!("name=\"{name}\"");
        if namespace != Some(XSD_NS)
            && schema
                .windows(declaration.len())
                .any(|window| window == declaration.as_bytes())
        {
            return None;
        }
        let shown = namespace.map_or_else(|| name.to_owned(), |uri| format!("{{{uri}}}{name}"));
        (
            1851,
            format!(
                "The QName value '{shown}' of the xsi:type attribute does not resolve to a type \
                 definition."
            ),
        )
    };

    let element_name = dom.local_name(element).unwrap_or_default();
    let element_name = dom.namespace_uri(element).map_or_else(
        || element_name.to_owned(),
        |uri| format!("{{{uri}}}{element_name}"),
    );
    Some(XmlError {
        level: "ERROR",
        code,
        message: format!("Element '{element_name}', attribute '{{{XSI_NS}}}type': {problem}"),
        file: document_file.unwrap_or_else(|| "n/a".to_owned()),
        line: refusal.line,
        column: 0,
    })
}
