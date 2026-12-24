//! The class descriptions of PHP 8.4's DOM classes: parents, interfaces
//! and declared properties with their types, as `ReflectionClass` lists
//! them (recorded from PHP 8.4.27), all virtual. PHP's `(array)` of a DOM
//! object is empty: a dump lists these declared properties, which `castDom()` then
//! reads.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::LazyLock;

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, PropertyKind};

/// One class: its name, its parent, the interfaces it adds, and the
/// properties it declares (`name`, type) in declaration order.
struct Declaration {
    name: &'static str,
    parent: Option<&'static str>,
    interfaces: &'static [&'static str],
    properties: &'static [(&'static str, &'static str)],
}

const ITERABLE: &[&str] = &["IteratorAggregate", "Traversable", "Countable"];

/// Parents come before their children.
const DECLARATIONS: &[Declaration] = &[
    Declaration {
        name: "DOMImplementation",
        parent: None,
        interfaces: &[],
        properties: &[],
    },
    Declaration {
        name: "DOMNode",
        parent: None,
        interfaces: &[],
        properties: &[
            ("nodeName", "string"),
            ("nodeValue", "?string"),
            ("nodeType", "int"),
            ("parentNode", "?DOMNode"),
            ("parentElement", "?DOMElement"),
            ("childNodes", "DOMNodeList"),
            ("firstChild", "?DOMNode"),
            ("lastChild", "?DOMNode"),
            ("previousSibling", "?DOMNode"),
            ("nextSibling", "?DOMNode"),
            ("attributes", "?DOMNamedNodeMap"),
            ("isConnected", "bool"),
            ("ownerDocument", "?DOMDocument"),
            ("namespaceURI", "?string"),
            ("prefix", "string"),
            ("localName", "?string"),
            ("baseURI", "?string"),
            ("textContent", "string"),
        ],
    },
    Declaration {
        name: "DOMElement",
        parent: Some("DOMNode"),
        interfaces: &["DOMParentNode", "DOMChildNode"],
        properties: &[
            ("tagName", "string"),
            ("className", "string"),
            ("id", "string"),
            ("schemaTypeInfo", "mixed"),
            ("firstElementChild", "?DOMElement"),
            ("lastElementChild", "?DOMElement"),
            ("childElementCount", "int"),
            ("previousElementSibling", "?DOMElement"),
            ("nextElementSibling", "?DOMElement"),
        ],
    },
    Declaration {
        name: "DOMDocument",
        parent: Some("DOMNode"),
        interfaces: &["DOMParentNode"],
        properties: &[
            ("doctype", "?DOMDocumentType"),
            ("implementation", "DOMImplementation"),
            ("documentElement", "?DOMElement"),
            ("actualEncoding", "?string"),
            ("encoding", "?string"),
            ("xmlEncoding", "?string"),
            ("standalone", "bool"),
            ("xmlStandalone", "bool"),
            ("version", "?string"),
            ("xmlVersion", "?string"),
            ("strictErrorChecking", "bool"),
            ("documentURI", "?string"),
            ("config", "mixed"),
            ("formatOutput", "bool"),
            ("validateOnParse", "bool"),
            ("resolveExternals", "bool"),
            ("preserveWhiteSpace", "bool"),
            ("recover", "bool"),
            ("substituteEntities", "bool"),
            ("firstElementChild", "?DOMElement"),
            ("lastElementChild", "?DOMElement"),
            ("childElementCount", "int"),
        ],
    },
    Declaration {
        name: "DOMCharacterData",
        parent: Some("DOMNode"),
        interfaces: &["DOMChildNode"],
        properties: &[
            ("data", "string"),
            ("length", "int"),
            ("previousElementSibling", "?DOMElement"),
            ("nextElementSibling", "?DOMElement"),
        ],
    },
    Declaration {
        name: "DOMText",
        parent: Some("DOMCharacterData"),
        interfaces: &[],
        properties: &[("wholeText", "string")],
    },
    Declaration {
        name: "DOMCdataSection",
        parent: Some("DOMText"),
        interfaces: &[],
        properties: &[],
    },
    Declaration {
        name: "DOMComment",
        parent: Some("DOMCharacterData"),
        interfaces: &[],
        properties: &[],
    },
    Declaration {
        name: "DOMAttr",
        parent: Some("DOMNode"),
        interfaces: &[],
        properties: &[
            ("name", "string"),
            ("specified", "bool"),
            ("value", "string"),
            ("ownerElement", "?DOMElement"),
            ("schemaTypeInfo", "mixed"),
        ],
    },
    Declaration {
        name: "DOMDocumentType",
        parent: Some("DOMNode"),
        interfaces: &[],
        properties: &[
            ("name", "string"),
            ("entities", "DOMNamedNodeMap"),
            ("notations", "DOMNamedNodeMap"),
            ("publicId", "string"),
            ("systemId", "string"),
            ("internalSubset", "?string"),
        ],
    },
    Declaration {
        name: "DOMProcessingInstruction",
        parent: Some("DOMNode"),
        interfaces: &[],
        properties: &[("target", "string"), ("data", "string")],
    },
    Declaration {
        name: "DOMXPath",
        parent: None,
        interfaces: &[],
        properties: &[
            ("document", "DOMDocument"),
            ("registerNodeNamespaces", "bool"),
        ],
    },
    Declaration {
        name: "DOMNodeList",
        parent: None,
        interfaces: ITERABLE,
        properties: &[("length", "int")],
    },
    Declaration {
        name: "DOMNamedNodeMap",
        parent: None,
        interfaces: ITERABLE,
        properties: &[("length", "int")],
    },
    Declaration {
        name: "Dom\\Implementation",
        parent: None,
        interfaces: &[],
        properties: &[],
    },
    Declaration {
        name: "Dom\\Node",
        parent: None,
        interfaces: &[],
        properties: &[
            ("nodeType", "int"),
            ("nodeName", "string"),
            ("baseURI", "string"),
            ("isConnected", "bool"),
            ("ownerDocument", "?Dom\\Document"),
            ("parentNode", "?Dom\\Node"),
            ("parentElement", "?Dom\\Element"),
            ("childNodes", "Dom\\NodeList"),
            ("firstChild", "?Dom\\Node"),
            ("lastChild", "?Dom\\Node"),
            ("previousSibling", "?Dom\\Node"),
            ("nextSibling", "?Dom\\Node"),
            ("nodeValue", "?string"),
            ("textContent", "?string"),
        ],
    },
    Declaration {
        name: "Dom\\Element",
        parent: Some("Dom\\Node"),
        interfaces: &["Dom\\ParentNode", "Dom\\ChildNode"],
        properties: &[
            ("namespaceURI", "?string"),
            ("prefix", "?string"),
            ("localName", "string"),
            ("tagName", "string"),
            ("id", "string"),
            ("className", "string"),
            ("classList", "Dom\\TokenList"),
            ("attributes", "Dom\\NamedNodeMap"),
            ("firstElementChild", "?Dom\\Element"),
            ("lastElementChild", "?Dom\\Element"),
            ("childElementCount", "int"),
            ("previousElementSibling", "?Dom\\Element"),
            ("nextElementSibling", "?Dom\\Element"),
            ("innerHTML", "string"),
            ("substitutedNodeValue", "string"),
        ],
    },
    Declaration {
        name: "Dom\\HTMLElement",
        parent: Some("Dom\\Element"),
        interfaces: &[],
        properties: &[],
    },
    Declaration {
        name: "Dom\\Document",
        parent: Some("Dom\\Node"),
        interfaces: &["Dom\\ParentNode"],
        properties: &[
            ("implementation", "Dom\\Implementation"),
            ("URL", "string"),
            ("documentURI", "string"),
            ("characterSet", "string"),
            ("charset", "string"),
            ("inputEncoding", "string"),
            ("doctype", "?Dom\\DocumentType"),
            ("documentElement", "?Dom\\Element"),
            ("firstElementChild", "?Dom\\Element"),
            ("lastElementChild", "?Dom\\Element"),
            ("childElementCount", "int"),
            ("body", "?Dom\\HTMLElement"),
            ("head", "?Dom\\HTMLElement"),
            ("title", "string"),
        ],
    },
    Declaration {
        name: "Dom\\XMLDocument",
        parent: Some("Dom\\Document"),
        interfaces: &[],
        properties: &[
            ("xmlEncoding", "string"),
            ("xmlStandalone", "bool"),
            ("xmlVersion", "string"),
            ("formatOutput", "bool"),
        ],
    },
    Declaration {
        name: "Dom\\HTMLDocument",
        parent: Some("Dom\\Document"),
        interfaces: &[],
        properties: &[],
    },
    Declaration {
        name: "Dom\\CharacterData",
        parent: Some("Dom\\Node"),
        interfaces: &["Dom\\ChildNode"],
        properties: &[
            ("previousElementSibling", "?Dom\\Element"),
            ("nextElementSibling", "?Dom\\Element"),
            ("data", "string"),
            ("length", "int"),
        ],
    },
    Declaration {
        name: "Dom\\Text",
        parent: Some("Dom\\CharacterData"),
        interfaces: &[],
        properties: &[("wholeText", "string")],
    },
    Declaration {
        name: "Dom\\CDATASection",
        parent: Some("Dom\\Text"),
        interfaces: &[],
        properties: &[],
    },
    Declaration {
        name: "Dom\\Comment",
        parent: Some("Dom\\CharacterData"),
        interfaces: &[],
        properties: &[],
    },
    Declaration {
        name: "Dom\\ProcessingInstruction",
        parent: Some("Dom\\CharacterData"),
        interfaces: &[],
        properties: &[("target", "string")],
    },
    Declaration {
        name: "Dom\\Attr",
        parent: Some("Dom\\Node"),
        interfaces: &[],
        properties: &[
            ("namespaceURI", "?string"),
            ("prefix", "?string"),
            ("localName", "string"),
            ("name", "string"),
            ("value", "string"),
            ("ownerElement", "?Dom\\Element"),
            ("specified", "bool"),
        ],
    },
    Declaration {
        name: "Dom\\DocumentType",
        parent: Some("Dom\\Node"),
        interfaces: &["Dom\\ChildNode"],
        properties: &[
            ("name", "string"),
            ("entities", "Dom\\DtdNamedNodeMap"),
            ("notations", "Dom\\DtdNamedNodeMap"),
            ("publicId", "string"),
            ("systemId", "string"),
            ("internalSubset", "?string"),
        ],
    },
    Declaration {
        name: "Dom\\XPath",
        parent: None,
        interfaces: &[],
        properties: &[
            ("document", "Dom\\Document"),
            ("registerNodeNamespaces", "bool"),
        ],
    },
    Declaration {
        name: "Dom\\NodeList",
        parent: None,
        interfaces: ITERABLE,
        properties: &[("length", "int")],
    },
    Declaration {
        name: "Dom\\NamedNodeMap",
        parent: None,
        interfaces: ITERABLE,
        properties: &[("length", "int")],
    },
    Declaration {
        name: "Dom\\DtdNamedNodeMap",
        parent: None,
        interfaces: ITERABLE,
        properties: &[("length", "int")],
    },
    Declaration {
        name: "Dom\\TokenList",
        parent: None,
        interfaces: ITERABLE,
        properties: &[("length", "int"), ("value", "string")],
    },
];

static CLASSES: LazyLock<HashMap<&'static str, ClassInfo>> = LazyLock::new(|| {
    let mut classes: HashMap<&'static str, ClassInfo> = HashMap::new();
    for declaration in DECLARATIONS {
        let mut info = ClassInfo::new(declaration.name);
        if let Some(parent) = declaration.parent.and_then(|p| classes.get(p)) {
            info = info.extends(parent);
        }
        for interface in declaration.interfaces {
            if !info.interfaces.iter().any(|i| i == interface) {
                info = info.implements(interface);
            }
        }
        for (name, ty) in declaration.properties {
            // PHP 8.4 declares them virtual: they have no storage
            let mut property = PropertyInfo::new(name)
                .typed(ty)
                .kind(PropertyKind::Virtual);
            declaration.name.clone_into(&mut property.class);
            info.properties.push(property);
        }
        info.internal = true;
        classes.insert(declaration.name, info);
    }
    classes
});

/// The description of the DOM class `name`.
pub(crate) fn class_info(name: &str) -> Option<&'static ClassInfo> {
    CLASSES.get(name)
}

/// `$object instanceof $class` for an object of the DOM class `name`.
pub(crate) fn instance_of(name: &str, class: &str) -> bool {
    class_info(name).is_some_and(|info| {
        info.name.eq_ignore_ascii_case(class)
            || info.parents.iter().any(|p| p.eq_ignore_ascii_case(class))
            || info
                .interfaces
                .iter()
                .any(|i| i.eq_ignore_ascii_case(class))
    })
}
