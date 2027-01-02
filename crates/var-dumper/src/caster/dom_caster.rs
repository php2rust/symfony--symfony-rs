//! Port of Symfony\Component\VarDumper\Caster\DOMCaster.php: casts the
//! DOM classes, legacy and `Dom\`, to the array a dump shows.
//!
//! The DOM objects are this crate's [`crate::dom`] objects. The casters
//! that return their array unchanged (`castLength()`, `castCharacterData()`,
//! `castAttr()`, ...) are not registered upstream and are left out.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Caster/DOMCaster.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};

use super::caster::Caster;
use super::{const_stub, cut_stub, link_stub};
use crate::cloner::stub::Stub;
use crate::dom::read_property;

/// `DOMCaster::ERROR_CODES`: the `DOM_*_ERR` constants by value.
const ERROR_CODES: &[(i64, &str)] = &[
    (0, "DOM_PHP_ERR"),
    (1, "DOM_INDEX_SIZE_ERR"),
    (2, "DOMSTRING_SIZE_ERR"),
    (3, "DOM_HIERARCHY_REQUEST_ERR"),
    (4, "DOM_WRONG_DOCUMENT_ERR"),
    (5, "DOM_INVALID_CHARACTER_ERR"),
    (6, "DOM_NO_DATA_ALLOWED_ERR"),
    (7, "DOM_NO_MODIFICATION_ALLOWED_ERR"),
    (8, "DOM_NOT_FOUND_ERR"),
    (9, "DOM_NOT_SUPPORTED_ERR"),
    (10, "DOM_INUSE_ATTRIBUTE_ERR"),
    (11, "DOM_INVALID_STATE_ERR"),
    (12, "DOM_SYNTAX_ERR"),
    (13, "DOM_INVALID_MODIFICATION_ERR"),
    (14, "DOM_NAMESPACE_ERR"),
    (15, "DOM_INVALID_ACCESS_ERR"),
    (16, "DOM_VALIDATION_ERR"),
];

/// `DOMCaster::NODE_TYPES`: the `XML_*_NODE` constants by value.
const NODE_TYPES: &[(i64, &str)] = &[
    (1, "XML_ELEMENT_NODE"),
    (2, "XML_ATTRIBUTE_NODE"),
    (3, "XML_TEXT_NODE"),
    (4, "XML_CDATA_SECTION_NODE"),
    (5, "XML_ENTITY_REF_NODE"),
    (6, "XML_ENTITY_NODE"),
    (7, "XML_PI_NODE"),
    (8, "XML_COMMENT_NODE"),
    (9, "XML_DOCUMENT_NODE"),
    (10, "XML_DOCUMENT_TYPE_NODE"),
    (11, "XML_DOCUMENT_FRAG_NODE"),
    (12, "XML_NOTATION_NODE"),
    (13, "XML_HTML_DOCUMENT_NODE"),
    (14, "XML_DTD_NODE"),
    (15, "XML_ELEMENT_DECL_NODE"),
    (16, "XML_ATTRIBUTE_DECL_NODE"),
    (17, "XML_ENTITY_DECL_NODE"),
    (18, "XML_NAMESPACE_DECL_NODE"),
];

/// The class names upstream registers each caster for.
pub const CAST_DOM: &[&str] = &[
    "DOMStringList",
    "DOMNameList",
    "DOMImplementationList",
    "DOMNode",
    "Dom\\Node",
    "DOMNameSpaceNode",
    "DOMNodeList",
    "Dom\\NodeList",
    "DOMNamedNodeMap",
    // as upstream writes it: class names are matched with their case, so
    // `Dom\DtdNamedNodeMap` objects do not get this caster
    "Dom\\DTDNamedNodeMap",
    "DOMXPath",
    "Dom\\XPath",
    "Dom\\HTMLCollection",
    "Dom\\TokenList",
];

fn virtual_key(name: &str) -> Key {
    Key::from_bytes(format!("{}{name}", Caster::PREFIX_VIRTUAL).as_bytes())
}

fn name_of(table: &[(i64, &'static str)], value: &Value) -> Option<&'static str> {
    let Value::Int(value) = value else {
        return None;
    };
    table
        .iter()
        .find(|(v, _)| v == value)
        .map(|(_, name)| *name)
}

/// `castException()`.
pub fn cast_exception(mut a: PhpArray) -> PhpArray {
    let k = Key::from_bytes(format!("{}code", Caster::PREFIX_PROTECTED).as_bytes());
    if let Some(code) = a.get(&k).cloned()
        && let Some(name) = name_of(ERROR_CODES, &code)
    {
        a.insert(k, const_stub::new(name, Some(code)).to_value());
    }
    a
}

/// `castImplementation()`.
pub fn cast_implementation(mut a: PhpArray) -> PhpArray {
    for (k, v) in [("Core", "1.0"), ("XML", "2.0")] {
        let key = virtual_key(k);
        if !a.contains_key(&key) {
            a.insert(key, Value::from(v));
        }
    }
    a
}

/// `$a += [Caster::PREFIX_VIRTUAL.$key => $dom->$method()]`, unless the
/// filter excludes verbose data.
fn add_saved(
    dom: &Value,
    mut a: PhpArray,
    filter: i64,
    key: &str,
    method: &str,
) -> Result<PhpArray, Thrown> {
    if filter & Caster::EXCLUDE_VERBOSE != 0 {
        return Ok(a);
    }
    let Some(object) = dom.as_object() else {
        return Ok(a);
    };
    let key = virtual_key(key);
    if !a.contains_key(&key)
        && let Some(saved) = object.call_method(method, &[])
    {
        a.insert(key, saved?);
    }
    Ok(a)
}

/// `castDocument()`: the document's XML with `formatOutput` on.
///
/// # Errors
///
/// What `saveXML()` threw.
pub fn cast_document(
    dom: &Value,
    a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    filter: i64,
) -> Result<PhpArray, Thrown> {
    add_saved(dom, a, filter, "xml", "saveXML")
}

/// `castXMLDocument()`.
///
/// # Errors
///
/// What `saveXML()` threw.
pub fn cast_xml_document(
    dom: &Value,
    a: PhpArray,
    stub: &mut Stub,
    is_nested: bool,
    filter: i64,
) -> Result<PhpArray, Thrown> {
    cast_document(dom, a, stub, is_nested, filter)
}

/// `castHTMLDocument()`.
///
/// # Errors
///
/// What `saveHTML()` threw.
pub fn cast_html_document(
    dom: &Value,
    a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    filter: i64,
) -> Result<PhpArray, Thrown> {
    add_saved(dom, a, filter, "html", "saveHTML")
}

/// `castDom()`: each property read from the object, nodes cut, the node
/// type as its constant, URIs as links, and the items of a list.
///
/// # Errors
///
/// What iterating the object threw.
pub fn cast_dom(
    dom: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let Some(object) = dom.as_object() else {
        return Ok(a);
    };
    let entity = object.class() == "DOMEntity" || object.instance_of("DOMEntity");
    let keys: Vec<Key> = a.iter().map(|(k, _)| k.clone()).collect();
    for k in keys {
        let name = String::from_utf8_lossy(&k.bytes()).into_owned();
        if name.starts_with('\0')
            || (name == "encoding" && entity)
            || ["actualEncoding", "config", "standalone", "version"].contains(&name.as_str())
        {
            continue;
        }

        let Some(v) = read_property(object, &name) else {
            continue;
        };
        let is_node = v
            .as_object()
            .is_some_and(|o| o.instance_of("DOMNode") || o.instance_of("Dom\\Node"));
        let v = if is_node {
            cut_stub::new(&v).to_value()
        } else if name == "nodeType" {
            match name_of(NODE_TYPES, &v) {
                Some(constant) => const_stub::new(constant, Some(v)).to_value(),
                None => v,
            }
        } else if (name == "baseURI" || name == "documentURI") && v.is_truthy() {
            link_stub::new(&crate::string(&v), 0, None).to_value()
        } else {
            v
        };
        a.insert(k, v);
    }

    if object.instance_of("IteratorAggregate")
        && let Some(items) = object.traverse()
    {
        for (k, v) in items? {
            let k = String::from_utf8_lossy(&crate::string(&k)).into_owned();
            a.insert(virtual_key(&k), v);
        }
    }

    Ok(a)
}
