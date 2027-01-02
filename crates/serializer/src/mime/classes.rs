//! How PHP reflects the classes of symfony/mime that the serializer
//! reads and creates: their private properties (types and defaults) and
//! the public methods the objects of [`super::MimeObject`] run, as
//! `ReflectionClass` shows them for symfony/mime v8.1.10 on PHP 8.4.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Once, PoisonError, RwLock};

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, Visibility,
};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_mime::header::{
    DateHeader, Headers, IdentificationHeader, MailboxHeader, MailboxListHeader,
    ParameterizedHeader, PathHeader, UnstructuredHeader,
};
use symfony_mime::part::{DataPart, TextPart};
use symfony_mime::raw_message::RawMessage;
use symfony_mime::{Email, Message};
use symfony_type_info::class_table::{self, ClassKind, ClassSource};

use crate::php;

/// `Symfony\Component\Mime\Address`.
pub const ADDRESS: &str = symfony_mime::address::CLASS;
/// `Symfony\Component\Mime\Group`.
pub const GROUP: &str = symfony_mime::group::CLASS;
/// `Symfony\Component\Mime\Part\AbstractPart`.
pub const ABSTRACT_PART: &str = "Symfony\\Component\\Mime\\Part\\AbstractPart";
/// `Symfony\Component\Mime\Header\HeaderInterface`.
pub const HEADER_INTERFACE: &str = "Symfony\\Component\\Mime\\Header\\HeaderInterface";
/// `Symfony\Component\Mime\Header\AbstractHeader`.
pub const ABSTRACT_HEADER: &str = "Symfony\\Component\\Mime\\Header\\AbstractHeader";
/// `Symfony\Component\Mime\Encoder\Rfc2231Encoder`.
pub const RFC2231_ENCODER: &str = "Symfony\\Component\\Mime\\Encoder\\Rfc2231Encoder";
/// `Symfony\Component\Mime\Encoder\EncoderInterface`.
const ENCODER_INTERFACE: &str = "Symfony\\Component\\Mime\\Encoder\\EncoderInterface";

fn private(name: &str, ty: Option<&str>, default: Option<Value>) -> PropertyInfo {
    let mut property = PropertyInfo::new(name).visibility(Visibility::Private);
    if let Some(ty) = ty {
        property = property.typed(ty);
    }
    if let Some(default) = default {
        property = property.default_value(default);
    }
    property
}

fn param(name: &str, ty: &str) -> ParameterInfo {
    let parameter = ParameterInfo::new(name);
    if ty.is_empty() {
        parameter
    } else {
        parameter.typed(ty)
    }
}

/// A public method: `parameters` and the return type (`""` for none).
fn method(name: &str, parameters: Vec<ParameterInfo>, returns: &str) -> MethodInfo {
    let mut method = MethodInfo::new(name);
    for parameter in parameters {
        method = method.parameter(parameter);
    }
    if !returns.is_empty() {
        method = method.returns(returns);
    }
    method
}

fn with_methods(mut info: ClassInfo, methods: Vec<MethodInfo>) -> ClassInfo {
    for m in methods {
        info = info.method(m);
    }
    info
}

const HEADERS_TYPE: &str = "Symfony\\Component\\Mime\\Header\\Headers";
const PART_TYPE: &str = "?Symfony\\Component\\Mime\\Part\\AbstractPart";
const ADDRESS_TYPE: &str = "Symfony\\Component\\Mime\\Address";

fn raw_message() -> ClassInfo {
    with_methods(
        ClassInfo::new(RawMessage::CLASS)
            .property(private("isGeneratorClosed", Some("bool"), None))
            .property(private("message", None, None)),
        vec![
            method("__construct", vec![param("message", "")], ""),
            method("toString", vec![], "string"),
        ],
    )
}

fn message(parent: &ClassInfo) -> ClassInfo {
    with_methods(
        ClassInfo::new(Message::CLASS)
            .extends(parent)
            .property(private("headers", Some(HEADERS_TYPE), None))
            .property(private("body", Some(PART_TYPE), None)),
        vec![
            method(
                "__construct",
                vec![
                    param("headers", &format!("?{HEADERS_TYPE}")).optional(Value::Null),
                    param("body", PART_TYPE).optional(Value::Null),
                ],
                "",
            ),
            method("getBody", vec![], PART_TYPE),
            method("getHeaders", vec![], HEADERS_TYPE),
        ],
    )
}

fn email(parent: &ClassInfo) -> ClassInfo {
    with_methods(
        ClassInfo::new(Email::CLASS)
            .extends(parent)
            .property(private("text", None, Some(Value::Null)))
            .property(private("textCharset", Some("?string"), Some(Value::Null)))
            .property(private("html", None, Some(Value::Null)))
            .property(private("htmlCharset", Some("?string"), Some(Value::Null)))
            .property(private(
                "attachments",
                Some("array"),
                Some(Value::Array(PhpArray::new())),
            ))
            .property(private("cachedBody", Some(PART_TYPE), Some(Value::Null))),
        vec![
            method("getSubject", vec![], "?string"),
            method("getTextBody", vec![], ""),
            method("getTextCharset", vec![], "?string"),
            method("getHtmlBody", vec![], ""),
            method("getHtmlCharset", vec![], "?string"),
            method("getAttachments", vec![], "array"),
        ],
    )
}

fn abstract_part() -> ClassInfo {
    with_methods(
        ClassInfo::new(ABSTRACT_PART).property(private("headers", Some(HEADERS_TYPE), None)),
        vec![
            method("__construct", vec![], ""),
            method("getHeaders", vec![], HEADERS_TYPE),
        ],
    )
}

fn text_part(parent: &ClassInfo) -> ClassInfo {
    with_methods(
        ClassInfo::new(TextPart::CLASS)
            .extends(parent)
            .property(private("body", None, Some(Value::Null)))
            .property(private("charset", Some("?string"), None))
            .property(private("subtype", Some("string"), None))
            .property(private("disposition", Some("?string"), Some(Value::Null)))
            .property(private("name", Some("?string"), Some(Value::Null)))
            .property(private("encoding", Some("?string"), None))
            .property(private("seekable", Some("?bool"), Some(Value::Null))),
        vec![
            method(
                "__construct",
                vec![
                    param("body", ""),
                    param("charset", "?string").optional(Value::from("utf-8")),
                    param("subtype", "string").optional(Value::from("plain")),
                    param("encoding", "?string").optional(Value::Null),
                ],
                "",
            ),
            method("getBody", vec![], "string"),
            method("getDisposition", vec![], "?string"),
            method("getName", vec![], "?string"),
        ],
    )
}

fn data_part(parent: &ClassInfo) -> ClassInfo {
    with_methods(
        ClassInfo::new(DataPart::CLASS)
            .extends(parent)
            .property(private("filename", Some("?string"), Some(Value::Null)))
            .property(private("mediaType", Some("string"), None))
            .property(private("cid", Some("?string"), Some(Value::Null))),
        vec![
            method(
                "__construct",
                vec![
                    param("body", ""),
                    param("filename", "?string").optional(Value::Null),
                    param("contentType", "?string").optional(Value::Null),
                    param("encoding", "?string").optional(Value::Null),
                ],
                "",
            ),
            method("getFilename", vec![], "?string"),
            method("getContentType", vec![], "string"),
        ],
    )
}

/// `Symfony\Component\Mime\Part\AbstractMultipartPart`.
pub const ABSTRACT_MULTIPART_PART: &str = "Symfony\\Component\\Mime\\Part\\AbstractMultipartPart";
/// `Symfony\Component\Mime\Part\Multipart\AlternativePart`.
pub const ALTERNATIVE_PART: &str = "Symfony\\Component\\Mime\\Part\\Multipart\\AlternativePart";
/// `Symfony\Component\Mime\Part\Multipart\MixedPart`.
pub const MIXED_PART: &str = "Symfony\\Component\\Mime\\Part\\Multipart\\MixedPart";
/// `Symfony\Component\Mime\Part\Multipart\RelatedPart`.
pub const RELATED_PART: &str = "Symfony\\Component\\Mime\\Part\\Multipart\\RelatedPart";
/// `Symfony\Component\Mime\Part\File`.
pub const FILE: &str = "Symfony\\Component\\Mime\\Part\\File";

fn abstract_multipart_part(parent: &ClassInfo) -> ClassInfo {
    with_methods(
        ClassInfo::new(ABSTRACT_MULTIPART_PART)
            .extends(parent)
            .property(private("boundary", Some("?string"), Some(Value::Null)))
            .property(private(
                "parts",
                Some("array"),
                Some(Value::Array(PhpArray::new())),
            )),
        vec![
            method(
                "__construct",
                vec![param("parts", ABSTRACT_PART).variadic()],
                "",
            ),
            method("getParts", vec![], "array"),
        ],
    )
}

fn related_part(parent: &ClassInfo) -> ClassInfo {
    with_methods(
        ClassInfo::new(RELATED_PART)
            .extends(parent)
            .property(private("mainPart", Some(ABSTRACT_PART), None)),
        vec![
            method(
                "__construct",
                vec![
                    param("mainPart", ABSTRACT_PART),
                    param("part", ABSTRACT_PART),
                    param("parts", ABSTRACT_PART).variadic(),
                ],
                "",
            ),
            method("getParts", vec![], "array"),
        ],
    )
}

/// `Symfony\Component\Mime\Part\File`: a path, read when a part is
/// rendered.
fn file() -> ClassInfo {
    with_methods(
        ClassInfo::new(FILE)
            .property(private("path", Some("string"), None))
            .property(private("filename", Some("?string"), None)),
        vec![
            method(
                "__construct",
                vec![
                    param("path", "string"),
                    param("filename", "?string").optional(Value::Null),
                ],
                "",
            ),
            method("getPath", vec![], "string"),
            method("getContentType", vec![], "string"),
            method("getSize", vec![], "int"),
            method("getFilename", vec![], "string"),
        ],
    )
}

fn headers() -> ClassInfo {
    with_methods(
        ClassInfo::new(Headers::CLASS)
            .property(private(
                "headers",
                Some("array"),
                Some(Value::Array(PhpArray::new())),
            ))
            .property(private("lineLength", Some("int"), Some(Value::Int(76)))),
        vec![
            method(
                "__construct",
                vec![param("headers", HEADER_INTERFACE).variadic()],
                "",
            ),
            method("setMaxLineLength", vec![param("lineLength", "int")], "void"),
            method("getMaxLineLength", vec![], "int"),
            method("add", vec![param("header", HEADER_INTERFACE)], "static"),
            method(
                "addTextHeader",
                vec![param("name", "string"), param("value", "string")],
                "static",
            ),
            method("has", vec![param("name", "string")], "bool"),
            method(
                "get",
                vec![param("name", "string")],
                &format!("?{HEADER_INTERFACE}"),
            ),
            method("getNames", vec![], "array"),
            method("remove", vec![param("name", "string")], "void"),
        ],
    )
}

/// The methods `HeaderInterface` declares, as `AbstractHeader` has them.
fn abstract_header() -> ClassInfo {
    with_methods(
        ClassInfo::new(ABSTRACT_HEADER)
            .implements(HEADER_INTERFACE)
            .property(private("name", Some("string"), None))
            .property(private("lineLength", Some("int"), Some(Value::Int(76))))
            .property(private("lang", Some("?string"), Some(Value::Null)))
            .property(private(
                "charset",
                Some("string"),
                Some(Value::from("utf-8")),
            )),
        vec![
            method("__construct", vec![param("name", "string")], ""),
            method("setCharset", vec![param("charset", "string")], "void"),
            method("getCharset", vec![], "?string"),
            method("setLanguage", vec![param("lang", "string")], "void"),
            method("getLanguage", vec![], "?string"),
            method("getName", vec![], "string"),
            method("setMaxLineLength", vec![param("lineLength", "int")], "void"),
            method("getMaxLineLength", vec![], "int"),
            method("toString", vec![], "string"),
        ],
    )
}

/// A header class: its parent, constructor parameters, properties and
/// methods.
fn header(
    class: &str,
    parent: &ClassInfo,
    constructor: Vec<ParameterInfo>,
    properties: Vec<PropertyInfo>,
    methods: Vec<MethodInfo>,
) -> ClassInfo {
    let mut info = ClassInfo::new(class).extends(parent);
    for property in properties {
        info = info.property(property);
    }
    let mut all = vec![
        method("__construct", constructor, ""),
        method("getBodyAsString", vec![], "string"),
    ];
    all.extend(methods);
    with_methods(info, all)
}

fn unstructured(parent: &ClassInfo) -> ClassInfo {
    header(
        UnstructuredHeader::CLASS,
        parent,
        vec![param("name", "string"), param("value", "string")],
        vec![private("value", Some("string"), None)],
        vec![
            method("setBody", vec![param("body", "mixed")], "void"),
            method("getBody", vec![], "string"),
            method("getValue", vec![], "string"),
            method("setValue", vec![param("value", "string")], "void"),
        ],
    )
}

fn parameterized(parent: &ClassInfo) -> ClassInfo {
    header(
        ParameterizedHeader::CLASS,
        parent,
        vec![
            param("name", "string"),
            param("value", "string"),
            param("parameters", "array").optional(Value::Array(PhpArray::new())),
        ],
        vec![
            private(
                "encoder",
                Some(&format!("?{RFC2231_ENCODER}")),
                Some(Value::Null),
            ),
            private(
                "parameters",
                Some("array"),
                Some(Value::Array(PhpArray::new())),
            ),
        ],
        vec![
            method(
                "setParameter",
                vec![param("parameter", "string"), param("value", "?string")],
                "void",
            ),
            method("getParameter", vec![param("parameter", "string")], "string"),
            method("setParameters", vec![param("parameters", "array")], "void"),
            method("getParameters", vec![], "array"),
        ],
    )
}

fn date(parent: &ClassInfo) -> ClassInfo {
    header(
        DateHeader::CLASS,
        parent,
        vec![param("name", "string"), param("date", "DateTimeInterface")],
        vec![private("dateTime", Some("DateTimeImmutable"), None)],
        vec![
            method("setBody", vec![param("body", "mixed")], "void"),
            method("getBody", vec![], "DateTimeImmutable"),
            method("getDateTime", vec![], "DateTimeImmutable"),
            method(
                "setDateTime",
                vec![param("dateTime", "DateTimeInterface")],
                "void",
            ),
        ],
    )
}

/// `MailboxHeader` and `PathHeader`: one address.
fn address_header(class: &str, parent: &ClassInfo) -> ClassInfo {
    header(
        class,
        parent,
        vec![param("name", "string"), param("address", ADDRESS_TYPE)],
        vec![private("address", Some(ADDRESS_TYPE), None)],
        vec![
            method("setBody", vec![param("body", "mixed")], "void"),
            method("getBody", vec![], ADDRESS_TYPE),
            method("setAddress", vec![param("address", ADDRESS_TYPE)], "void"),
            method("getAddress", vec![], ADDRESS_TYPE),
        ],
    )
}

fn mailbox_list(parent: &ClassInfo) -> ClassInfo {
    header(
        MailboxListHeader::CLASS,
        parent,
        vec![param("name", "string"), param("addresses", "array")],
        vec![private(
            "addresses",
            Some("array"),
            Some(Value::Array(PhpArray::new())),
        )],
        vec![
            method("setBody", vec![param("body", "mixed")], "void"),
            method("getBody", vec![], "array"),
            method("setAddresses", vec![param("addresses", "array")], "void"),
            method("addAddresses", vec![param("addresses", "array")], "void"),
            method(
                "addAddress",
                vec![param("address", &format!("{ADDRESS_TYPE}|{GROUP}"))],
                "void",
            ),
            method("getAddresses", vec![], "array"),
            method("getAddressList", vec![], "array"),
        ],
    )
}

fn identification(parent: &ClassInfo) -> ClassInfo {
    header(
        IdentificationHeader::CLASS,
        parent,
        vec![param("name", "string"), param("ids", "array|string")],
        vec![
            private("ids", Some("array"), Some(Value::Array(PhpArray::new()))),
            private(
                "idsAsAddresses",
                Some("array"),
                Some(Value::Array(PhpArray::new())),
            ),
        ],
        vec![
            method("setBody", vec![param("body", "mixed")], "void"),
            method("getBody", vec![], "array"),
            method("setId", vec![param("id", "array|string")], "void"),
            method("getId", vec![], "?string"),
            method("setIds", vec![param("ids", "array")], "void"),
            method("getIds", vec![], "array"),
        ],
    )
}

fn address() -> ClassInfo {
    with_methods(
        ClassInfo::new(ADDRESS)
            .property(private("address", Some("string"), None))
            .property(private("name", Some("string"), None)),
        vec![
            method(
                "__construct",
                vec![
                    param("address", "string"),
                    param("name", "string").optional(Value::from("")),
                ],
                "",
            ),
            method("getAddress", vec![], "string"),
            method("getName", vec![], "string"),
            method("toString", vec![], "string"),
        ],
    )
}

fn group() -> ClassInfo {
    with_methods(
        ClassInfo::new(GROUP)
            .property(private("name", Some("string"), None))
            .property(private("addresses", Some("array"), None)),
        vec![
            method(
                "__construct",
                vec![
                    param("name", "string"),
                    param("addresses", "array").optional(Value::Array(PhpArray::new())),
                ],
                "",
            ),
            method("getName", vec![], "string"),
            method("getAddresses", vec![], "array"),
        ],
    )
}

/// The classes, by lower-case name, and whether each is abstract.
static CLASSES: LazyLock<HashMap<String, (Arc<ClassInfo>, bool)>> = LazyLock::new(|| {
    let raw = raw_message();
    let message = message(&raw);
    let email = email(&message);
    let part = abstract_part();
    let text = text_part(&part);
    let data = data_part(&text);
    let multipart = abstract_multipart_part(&part);
    let alternative = ClassInfo::new(ALTERNATIVE_PART).extends(&multipart);
    let mixed = ClassInfo::new(MIXED_PART).extends(&multipart);
    let related = related_part(&multipart);
    let base = abstract_header();
    let unstructured = unstructured(&base);
    let parameterized = parameterized(&unstructured);
    let encoder = ClassInfo::new(RFC2231_ENCODER).implements(ENCODER_INTERFACE);
    let list = [
        (raw, false),
        (message, false),
        (email, false),
        (part, true),
        (text, false),
        (data, false),
        (alternative, false),
        (mixed, false),
        (related, false),
        (file(), false),
        (multipart, true),
        (headers(), false),
        (date(&base), false),
        (address_header(MailboxHeader::CLASS, &base), false),
        (address_header(PathHeader::CLASS, &base), false),
        (mailbox_list(&base), false),
        (identification(&base), false),
        (base, true),
        (unstructured, false),
        (parameterized, false),
        (address(), false),
        (group(), false),
        (encoder, false),
    ];
    list.into_iter()
        .map(|(info, is_abstract)| {
            (
                info.name.to_ascii_lowercase(),
                (Arc::new(info), is_abstract),
            )
        })
        .collect()
});

/// How PHP reflects `class`, one of the classes here.
pub fn info(class: &str) -> Option<Arc<ClassInfo>> {
    let key = class.trim_start_matches('\\').to_ascii_lowercase();
    CLASSES.get(&key).map(|(info, _)| info.clone()).or_else(|| {
        EMAIL_SUBCLASSES
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .cloned()
    })
}

/// The registered subclasses of `Email`, by lower-case name.
static EMAIL_SUBCLASSES: LazyLock<RwLock<HashMap<String, Arc<ClassInfo>>>> =
    LazyLock::new(RwLock::default);

/// Declares `class`, a subclass of `Email` with the private
/// `properties` (name, type, default), in the class table, and registers
/// how to create its objects.
pub fn declare_email_subclass(class: &str, properties: &[(&str, Option<&str>, Value)]) {
    declare();
    let Some(email) = info(Email::CLASS) else {
        return;
    };
    let mut subclass = ClassInfo::new(class).extends(&email);
    for (name, ty, default) in properties {
        subclass = subclass.property(private(name, *ty, Some(default.clone())));
    }
    class_table::declare_with_source(subclass.clone(), ClassKind::Class, ClassSource::default());
    let subclass = Arc::new(subclass);
    EMAIL_SUBCLASSES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(class.to_ascii_lowercase(), subclass.clone());
    php::register_class(
        class,
        Arc::new(move || super::MimeObject::object(subclass.clone())),
    );
}

/// The doc comments of a class's methods that give the types of what
/// the serializer denormalizes (`Address[]`, `AbstractPart[]`,
/// `DataPart[]`). The names are fully qualified: PHP resolves them with
/// the use statements of the class's file, which phpDocumentor reads from
/// disk, and these classes have no file.
fn source(class: &str) -> ClassSource {
    const ADDRESSES: &str = "list<\\Symfony\\Component\\Mime\\Address>";
    const ENTRIES: &str =
        "array<\\Symfony\\Component\\Mime\\Address|\\Symfony\\Component\\Mime\\Group>";
    let docs: Vec<(&str, String)> = match class {
        _ if class == MailboxListHeader::CLASS => vec![
            (
                "__construct",
                format!("/**\n     * @param {ENTRIES} $addresses\n     */"),
            ),
            (
                "setBody",
                format!("/**\n     * @param {ENTRIES} $body\n     */"),
            ),
            (
                "getBody",
                format!("/**\n     * @return {ADDRESSES}\n     */"),
            ),
            (
                "setAddresses",
                format!("/**\n     * @param {ENTRIES} $addresses\n     */"),
            ),
            (
                "addAddresses",
                format!("/**\n     * @param {ENTRIES} $addresses\n     */"),
            ),
            (
                "getAddresses",
                format!("/**\n     * @return {ADDRESSES}\n     */"),
            ),
        ],
        GROUP => vec![
            (
                "__construct",
                format!("/**\n     * @param array<\\{ADDRESS}|string> $addresses\n     */"),
            ),
            (
                "getAddresses",
                format!("/**\n     * @return \\{ADDRESS}[]\n     */"),
            ),
        ],
        ABSTRACT_MULTIPART_PART => vec![(
            "getParts",
            format!("/**\n     * @return \\{ABSTRACT_PART}[]\n     */"),
        )],
        _ if class == Email::CLASS => vec![(
            "getAttachments",
            format!("/**\n     * @return \\{}[]\n     */", DataPart::CLASS),
        )],
        _ => Vec::new(),
    };
    ClassSource {
        method_doc_comments: docs
            .into_iter()
            .map(|(method, doc)| (method.to_owned(), doc))
            .collect(),
        ..ClassSource::default()
    }
}

/// Declares the classes in the class table (once) and registers how to
/// create their objects.
pub fn declare() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        class_table::declare_interface(HEADER_INTERFACE, &[]);
        class_table::declare_interface(ENCODER_INTERFACE, &[]);
        for (info, is_abstract) in CLASSES.values() {
            class_table::declare_with_source(
                ClassInfo::clone(info),
                ClassKind::Class,
                ClassSource {
                    is_abstract: *is_abstract,
                    ..source(&info.name)
                },
            );
            if !is_abstract {
                let info = info.clone();
                php::register_class(
                    &info.name.clone(),
                    Arc::new(move || super::MimeObject::object(info.clone())),
                );
            }
        }
    });
}
