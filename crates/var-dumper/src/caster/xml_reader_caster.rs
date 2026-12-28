//! Port of Symfony\Component\VarDumper\Caster\XmlReaderCaster.php: casts
//! `XMLReader` (this crate's [`crate::xml_reader::XmlReader`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Caster/XmlReaderCaster.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};

use super::caster::Caster;
use super::{const_stub, enum_stub, link_stub};
use crate::cloner::stub::Stub;
use crate::xml_reader::{DEFAULTATTRS, LOADDTD, SUBST_ENTITIES, VALIDATE};

/// `XmlReaderCaster::NODE_TYPES`: the `XMLReader` node type constants.
const NODE_TYPES: &[(i64, &str)] = &[
    (0, "NONE"),
    (1, "ELEMENT"),
    (2, "ATTRIBUTE"),
    (3, "TEXT"),
    (4, "CDATA"),
    (5, "ENTITY_REF"),
    (6, "ENTITY"),
    (7, "PI (Processing Instruction)"),
    (8, "COMMENT"),
    (9, "DOC"),
    (10, "DOC_TYPE"),
    (11, "DOC_FRAGMENT"),
    (12, "NOTATION"),
    (13, "WHITESPACE"),
    (14, "SIGNIFICANT_WHITESPACE"),
    (15, "END_ELEMENT"),
    (16, "END_ENTITY"),
    (17, "XML_DECLARATION"),
];

/// `$reader->$name`.
fn read(reader: &php2rs_compatibility_tools::value::Object, name: &str) -> Value {
    reader.property(name.as_bytes()).unwrap_or(Value::Null)
}

/// The four parser properties, all false when reading them throws an
/// `Error` (no document loaded).
fn parser_properties(
    reader: &php2rs_compatibility_tools::value::Object,
) -> Result<PhpArray, Thrown> {
    let names = [
        ("LOADDTD", LOADDTD),
        ("DEFAULTATTRS", DEFAULTATTRS),
        ("VALIDATE", VALIDATE),
        ("SUBST_ENTITIES", SUBST_ENTITIES),
    ];
    let mut properties = PhpArray::new();
    for (name, property) in names {
        let value = match reader.call_method("getParserProperty", &[Value::Int(property)]) {
            Some(Ok(value)) => value,
            Some(Err(e)) if e.class == "Error" => {
                return Ok(names
                    .iter()
                    .map(|(n, _)| (Key::from(*n), Value::Bool(false)))
                    .collect());
            }
            Some(Err(e)) => return Err(e),
            None => Value::Bool(false),
        };
        properties.insert(name, value);
    }
    Ok(properties)
}

/// `castXmlReader()`.
///
/// # Errors
///
/// What reading the parser properties threw, other than an `Error`.
pub fn cast_xml_reader(
    reader: &Value,
    a: PhpArray,
    stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let Some(object) = reader.as_object() else {
        return Ok(a);
    };
    let properties = parser_properties(object)?;

    let props = Key::from_bytes(format!("{}parserProperties", Caster::PREFIX_VIRTUAL).as_bytes());
    let node_type = read(object, "nodeType");
    let name = NODE_TYPES
        .iter()
        .find(|(v, _)| Value::Int(*v) == node_type)
        .map_or("", |(_, n)| n);
    let base_uri = read(object, "baseURI");
    let mut info = PhpArray::new();
    info.insert("localName", read(object, "localName"));
    info.insert("prefix", read(object, "prefix"));
    info.insert(
        "nodeType",
        const_stub::new(name, Some(node_type.clone())).to_value(),
    );
    info.insert("depth", read(object, "depth"));
    info.insert("isDefault", read(object, "isDefault"));
    info.insert(
        "isEmptyElement",
        if node_type == Value::Int(0) {
            Value::Null
        } else {
            read(object, "isEmptyElement")
        },
    );
    info.insert("xmlLang", read(object, "xmlLang"));
    info.insert("attributeCount", read(object, "attributeCount"));
    info.insert("value", read(object, "value"));
    info.insert("namespaceURI", read(object, "namespaceURI"));
    info.insert(
        "baseURI",
        if base_uri.is_truthy() {
            link_stub::new(&crate::string(&base_uri), 0, None).to_value()
        } else {
            base_uri
        },
    );
    let (filtered, count) = Caster::filter(&properties, Caster::EXCLUDE_EMPTY, &[]);
    if filtered.is_empty() {
        info.insert(props, Value::Array(filtered));
    } else {
        let enum_stub = enum_stub::new(filtered, true);
        enum_stub.lock().cut = count;
        info.insert(props, enum_stub.to_value());
    }

    let (mut a, _) = Caster::filter(&a, Caster::EXCLUDE_UNINITIALIZED, &[]);
    let (info, count) = Caster::filter(&info, Caster::EXCLUDE_EMPTY, &[]);
    // +2 because hasValue and hasAttributes are always filtered
    stub.cut += count + 2;

    for (k, v) in info.iter() {
        if !a.contains_key(k) {
            a.insert(k.clone(), v.clone());
        }
    }
    Ok(a)
}
