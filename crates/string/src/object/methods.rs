//! The public methods of `UnicodeString`, `CodePointString` and
//! `ByteString`.
//!
//! As PHP's Reflection lists them: name, declaring class, parameters (name,
//! type, default as `var_export()` writes it, variadic). Calls are checked
//! and their arguments coerced against these; the `TypeError` texts name the
//! declaring class and the type. A test of twig/string-extra's port compares
//! them with the recording.
//!
//! Upstream: symfony/string UnicodeString.php AbstractUnicodeString.php AbstractString.php

/// `Symfony\Component\String\UnicodeString`.
pub const UNICODE: &str = "Symfony\\Component\\String\\UnicodeString";
/// `Symfony\Component\String\CodePointString`.
pub const CODE_POINT: &str = "Symfony\\Component\\String\\CodePointString";
/// `Symfony\Component\String\ByteString`.
pub const BYTE: &str = "Symfony\\Component\\String\\ByteString";
/// `Symfony\Component\String\AbstractUnicodeString`.
pub const ABSTRACT_UNICODE: &str = "Symfony\\Component\\String\\AbstractUnicodeString";
/// `Symfony\Component\String\AbstractString`.
pub const ABSTRACT: &str = "Symfony\\Component\\String\\AbstractString";

/// A declared parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Param {
    pub name: &'static str,
    /// The declared type, as `(string) ReflectionType` gives it; `""`
    /// when there is none.
    pub ty: &'static str,
    /// The default value, as `var_export()` writes it.
    pub default: Option<&'static str>,
    pub variadic: bool,
}

/// A public method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Method {
    pub name: &'static str,
    /// The class that declares it.
    pub class: &'static str,
    pub is_static: bool,
    pub params: &'static [Param],
}

impl Method {
    /// The parameters a call must pass (those before the first optional
    /// or variadic one).
    #[must_use]
    pub fn required(&self) -> usize {
        self.params
            .iter()
            .take_while(|p| p.default.is_none() && !p.variadic)
            .count()
    }
}

const fn p(
    name: &'static str,
    ty: &'static str,
    default: Option<&'static str>,
    variadic: bool,
) -> Param {
    Param {
        name,
        ty,
        default,
        variadic,
    }
}

const fn m(
    name: &'static str,
    class: &'static str,
    is_static: bool,
    params: &'static [Param],
) -> Method {
    Method {
        name,
        class,
        is_static,
        params,
    }
}

/// The method `name` (PHP matches method names without case).
#[must_use]
pub fn find(methods: &'static [Method], name: &str) -> Option<&'static Method> {
    methods.iter().find(|m| m.name.eq_ignore_ascii_case(name))
}

/// `UnicodeString`'s public methods, in `get_class_methods()` order.
pub static UNICODE_STRING: &[Method] = &[
    m(
        "__construct",
        UNICODE,
        false,
        &[p("string", "string", Some("''"), false)],
    ),
    m(
        "append",
        UNICODE,
        false,
        &[p("suffix", "string", None, true)],
    ),
    m(
        "chunk",
        UNICODE,
        false,
        &[p("length", "int", Some("1"), false)],
    ),
    m(
        "endsWith",
        UNICODE,
        false,
        &[p(
            "suffix",
            "Traversable|Symfony\\Component\\String\\AbstractString|array|string",
            None,
            false,
        )],
    ),
    m(
        "equalsTo",
        UNICODE,
        false,
        &[p(
            "string",
            "Traversable|Symfony\\Component\\String\\AbstractString|array|string",
            None,
            false,
        )],
    ),
    m(
        "indexOf",
        UNICODE,
        false,
        &[
            p(
                "needle",
                "Traversable|Symfony\\Component\\String\\AbstractString|array|string",
                None,
                false,
            ),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m(
        "indexOfLast",
        UNICODE,
        false,
        &[
            p(
                "needle",
                "Traversable|Symfony\\Component\\String\\AbstractString|array|string",
                None,
                false,
            ),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m(
        "join",
        UNICODE,
        false,
        &[
            p("strings", "array", None, false),
            p("lastGlue", "?string", Some("NULL"), false),
        ],
    ),
    m("length", UNICODE, false, &[]),
    m(
        "normalize",
        UNICODE,
        false,
        &[p("form", "int", Some("16"), false)],
    ),
    m(
        "prepend",
        UNICODE,
        false,
        &[p("prefix", "string", None, true)],
    ),
    m(
        "replace",
        UNICODE,
        false,
        &[
            p("from", "string", None, false),
            p("to", "string", None, false),
        ],
    ),
    m(
        "replaceMatches",
        UNICODE,
        false,
        &[
            p("fromRegexp", "string", None, false),
            p("to", "callable|string", None, false),
        ],
    ),
    m(
        "slice",
        UNICODE,
        false,
        &[
            p("start", "int", Some("0"), false),
            p("length", "?int", Some("NULL"), false),
        ],
    ),
    m(
        "splice",
        UNICODE,
        false,
        &[
            p("replacement", "string", None, false),
            p("start", "int", Some("0"), false),
            p("length", "?int", Some("NULL"), false),
        ],
    ),
    m(
        "split",
        UNICODE,
        false,
        &[
            p("delimiter", "string", None, false),
            p("limit", "?int", Some("NULL"), false),
            p("flags", "?int", Some("NULL"), false),
        ],
    ),
    m(
        "startsWith",
        UNICODE,
        false,
        &[p(
            "prefix",
            "Traversable|Symfony\\Component\\String\\AbstractString|array|string",
            None,
            false,
        )],
    ),
    m(
        "trim",
        UNICODE,
        false,
        &[p(
            "chars",
            "string",
            Some("' \u{9}\u{a}\u{d}' . \"\\0\" . '\u{b}\u{c}\u{a0}\u{feff}'"),
            false,
        )],
    ),
    m(
        "trimEnd",
        UNICODE,
        false,
        &[p(
            "chars",
            "string",
            Some("' \u{9}\u{a}\u{d}' . \"\\0\" . '\u{b}\u{c}\u{a0}\u{feff}'"),
            false,
        )],
    ),
    m(
        "trimPrefix",
        UNICODE,
        false,
        &[p("prefix", "", None, false)],
    ),
    m(
        "trimStart",
        UNICODE,
        false,
        &[p(
            "chars",
            "string",
            Some("' \u{9}\u{a}\u{d}' . \"\\0\" . '\u{b}\u{c}\u{a0}\u{feff}'"),
            false,
        )],
    ),
    m(
        "trimSuffix",
        UNICODE,
        false,
        &[p("suffix", "", None, false)],
    ),
    m(
        "__unserialize",
        UNICODE,
        false,
        &[p("data", "array", None, false)],
    ),
    m("__clone", UNICODE, false, &[]),
    m(
        "fromCodePoints",
        ABSTRACT_UNICODE,
        true,
        &[p("codes", "int", None, true)],
    ),
    m(
        "ascii",
        ABSTRACT_UNICODE,
        false,
        &[p("rules", "array", Some("array (\u{a})"), false)],
    ),
    m("camel", ABSTRACT_UNICODE, false, &[]),
    m(
        "codePointsAt",
        ABSTRACT_UNICODE,
        false,
        &[p("offset", "int", None, false)],
    ),
    m(
        "folded",
        ABSTRACT_UNICODE,
        false,
        &[p("compat", "bool", Some("true"), false)],
    ),
    m("lower", ABSTRACT_UNICODE, false, &[]),
    m(
        "localeLower",
        ABSTRACT_UNICODE,
        false,
        &[p("locale", "string", None, false)],
    ),
    m(
        "match",
        ABSTRACT_UNICODE,
        false,
        &[
            p("regexp", "string", None, false),
            p("flags", "int", Some("0"), false),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m(
        "padBoth",
        ABSTRACT_UNICODE,
        false,
        &[
            p("length", "int", None, false),
            p("padStr", "string", Some("' '"), false),
        ],
    ),
    m(
        "padEnd",
        ABSTRACT_UNICODE,
        false,
        &[
            p("length", "int", None, false),
            p("padStr", "string", Some("' '"), false),
        ],
    ),
    m(
        "padStart",
        ABSTRACT_UNICODE,
        false,
        &[
            p("length", "int", None, false),
            p("padStr", "string", Some("' '"), false),
        ],
    ),
    m("reverse", ABSTRACT_UNICODE, false, &[]),
    m("snake", ABSTRACT_UNICODE, false, &[]),
    m(
        "title",
        ABSTRACT_UNICODE,
        false,
        &[p("allWords", "bool", Some("false"), false)],
    ),
    m(
        "localeTitle",
        ABSTRACT_UNICODE,
        false,
        &[p("locale", "string", None, false)],
    ),
    m("upper", ABSTRACT_UNICODE, false, &[]),
    m(
        "localeUpper",
        ABSTRACT_UNICODE,
        false,
        &[p("locale", "string", None, false)],
    ),
    m(
        "width",
        ABSTRACT_UNICODE,
        false,
        &[p("ignoreAnsiDecoration", "bool", Some("true"), false)],
    ),
    m(
        "unwrap",
        ABSTRACT,
        true,
        &[p("values", "array", None, false)],
    ),
    m("wrap", ABSTRACT, true, &[p("values", "array", None, false)]),
    m(
        "after",
        ABSTRACT,
        false,
        &[
            p("needle", "Traversable|array|string", None, false),
            p("includeNeedle", "bool", Some("false"), false),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m(
        "afterLast",
        ABSTRACT,
        false,
        &[
            p("needle", "Traversable|array|string", None, false),
            p("includeNeedle", "bool", Some("false"), false),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m(
        "before",
        ABSTRACT,
        false,
        &[
            p("needle", "Traversable|array|string", None, false),
            p("includeNeedle", "bool", Some("false"), false),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m(
        "beforeLast",
        ABSTRACT,
        false,
        &[
            p("needle", "Traversable|array|string", None, false),
            p("includeNeedle", "bool", Some("false"), false),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m(
        "bytesAt",
        ABSTRACT,
        false,
        &[p("offset", "int", None, false)],
    ),
    m("collapseWhitespace", ABSTRACT, false, &[]),
    m(
        "containsAny",
        ABSTRACT,
        false,
        &[p("needle", "Traversable|array|string", None, false)],
    ),
    m(
        "ensureEnd",
        ABSTRACT,
        false,
        &[p("suffix", "string", None, false)],
    ),
    m(
        "ensureStart",
        ABSTRACT,
        false,
        &[p("prefix", "string", None, false)],
    ),
    m("ignoreCase", ABSTRACT, false, &[]),
    m("isEmpty", ABSTRACT, false, &[]),
    m("jsonSerialize", ABSTRACT, false, &[]),
    m(
        "repeat",
        ABSTRACT,
        false,
        &[p("multiplier", "int", None, false)],
    ),
    m("kebab", ABSTRACT, false, &[]),
    m("pascal", ABSTRACT, false, &[]),
    m(
        "toByteString",
        ABSTRACT,
        false,
        &[p("toEncoding", "?string", Some("NULL"), false)],
    ),
    m("toCodePointString", ABSTRACT, false, &[]),
    m("toString", ABSTRACT, false, &[]),
    m("toUnicodeString", ABSTRACT, false, &[]),
    m(
        "truncate",
        ABSTRACT,
        false,
        &[
            p("length", "int", None, false),
            p("ellipsis", "string", Some("''"), false),
            p(
                "cut",
                "Symfony\\Component\\String\\TruncateMode|bool",
                Some("\\Symfony\\Component\\String\\TruncateMode::Char"),
                false,
            ),
        ],
    ),
    m(
        "wordwrap",
        ABSTRACT,
        false,
        &[
            p("width", "int", Some("75"), false),
            p("break", "string", Some("'\u{a}'"), false),
            p("cut", "bool", Some("false"), false),
        ],
    ),
    m("__serialize", ABSTRACT, false, &[]),
    m("__toString", ABSTRACT, false, &[]),
];

/// `CodePointString`'s public methods, in `get_class_methods()` order.
pub static CODE_POINT_STRING: &[Method] = &[
    m(
        "__construct",
        CODE_POINT,
        false,
        &[p("string", "string", Some("''"), false)],
    ),
    m(
        "append",
        CODE_POINT,
        false,
        &[p("suffix", "string", None, true)],
    ),
    m(
        "chunk",
        CODE_POINT,
        false,
        &[p("length", "int", Some("1"), false)],
    ),
    m(
        "codePointsAt",
        CODE_POINT,
        false,
        &[p("offset", "int", None, false)],
    ),
    m(
        "endsWith",
        CODE_POINT,
        false,
        &[p(
            "suffix",
            "Traversable|Symfony\\Component\\String\\AbstractString|array|string",
            None,
            false,
        )],
    ),
    m(
        "equalsTo",
        CODE_POINT,
        false,
        &[p(
            "string",
            "Traversable|Symfony\\Component\\String\\AbstractString|array|string",
            None,
            false,
        )],
    ),
    m(
        "indexOf",
        CODE_POINT,
        false,
        &[
            p(
                "needle",
                "Traversable|Symfony\\Component\\String\\AbstractString|array|string",
                None,
                false,
            ),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m(
        "indexOfLast",
        CODE_POINT,
        false,
        &[
            p(
                "needle",
                "Traversable|Symfony\\Component\\String\\AbstractString|array|string",
                None,
                false,
            ),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m("length", CODE_POINT, false, &[]),
    m(
        "prepend",
        CODE_POINT,
        false,
        &[p("prefix", "string", None, true)],
    ),
    m(
        "replace",
        CODE_POINT,
        false,
        &[
            p("from", "string", None, false),
            p("to", "string", None, false),
        ],
    ),
    m(
        "slice",
        CODE_POINT,
        false,
        &[
            p("start", "int", Some("0"), false),
            p("length", "?int", Some("NULL"), false),
        ],
    ),
    m(
        "splice",
        CODE_POINT,
        false,
        &[
            p("replacement", "string", None, false),
            p("start", "int", Some("0"), false),
            p("length", "?int", Some("NULL"), false),
        ],
    ),
    m(
        "split",
        CODE_POINT,
        false,
        &[
            p("delimiter", "string", None, false),
            p("limit", "?int", Some("NULL"), false),
            p("flags", "?int", Some("NULL"), false),
        ],
    ),
    m(
        "startsWith",
        CODE_POINT,
        false,
        &[p(
            "prefix",
            "Traversable|Symfony\\Component\\String\\AbstractString|array|string",
            None,
            false,
        )],
    ),
    m(
        "fromCodePoints",
        ABSTRACT_UNICODE,
        true,
        &[p("codes", "int", None, true)],
    ),
    m(
        "ascii",
        ABSTRACT_UNICODE,
        false,
        &[p("rules", "array", Some("array (\u{a})"), false)],
    ),
    m("camel", ABSTRACT_UNICODE, false, &[]),
    m(
        "folded",
        ABSTRACT_UNICODE,
        false,
        &[p("compat", "bool", Some("true"), false)],
    ),
    m(
        "join",
        ABSTRACT_UNICODE,
        false,
        &[
            p("strings", "array", None, false),
            p("lastGlue", "?string", Some("NULL"), false),
        ],
    ),
    m("lower", ABSTRACT_UNICODE, false, &[]),
    m(
        "localeLower",
        ABSTRACT_UNICODE,
        false,
        &[p("locale", "string", None, false)],
    ),
    m(
        "match",
        ABSTRACT_UNICODE,
        false,
        &[
            p("regexp", "string", None, false),
            p("flags", "int", Some("0"), false),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m(
        "normalize",
        ABSTRACT_UNICODE,
        false,
        &[p("form", "int", Some("16"), false)],
    ),
    m(
        "padBoth",
        ABSTRACT_UNICODE,
        false,
        &[
            p("length", "int", None, false),
            p("padStr", "string", Some("' '"), false),
        ],
    ),
    m(
        "padEnd",
        ABSTRACT_UNICODE,
        false,
        &[
            p("length", "int", None, false),
            p("padStr", "string", Some("' '"), false),
        ],
    ),
    m(
        "padStart",
        ABSTRACT_UNICODE,
        false,
        &[
            p("length", "int", None, false),
            p("padStr", "string", Some("' '"), false),
        ],
    ),
    m(
        "replaceMatches",
        ABSTRACT_UNICODE,
        false,
        &[
            p("fromRegexp", "string", None, false),
            p("to", "callable|string", None, false),
        ],
    ),
    m("reverse", ABSTRACT_UNICODE, false, &[]),
    m("snake", ABSTRACT_UNICODE, false, &[]),
    m(
        "title",
        ABSTRACT_UNICODE,
        false,
        &[p("allWords", "bool", Some("false"), false)],
    ),
    m(
        "localeTitle",
        ABSTRACT_UNICODE,
        false,
        &[p("locale", "string", None, false)],
    ),
    m(
        "trim",
        ABSTRACT_UNICODE,
        false,
        &[p(
            "chars",
            "string",
            Some("' \u{9}\u{a}\u{d}' . \"\\0\" . '\u{b}\u{c}\u{a0}\u{feff}'"),
            false,
        )],
    ),
    m(
        "trimEnd",
        ABSTRACT_UNICODE,
        false,
        &[p(
            "chars",
            "string",
            Some("' \u{9}\u{a}\u{d}' . \"\\0\" . '\u{b}\u{c}\u{a0}\u{feff}'"),
            false,
        )],
    ),
    m(
        "trimPrefix",
        ABSTRACT_UNICODE,
        false,
        &[p("prefix", "", None, false)],
    ),
    m(
        "trimStart",
        ABSTRACT_UNICODE,
        false,
        &[p(
            "chars",
            "string",
            Some("' \u{9}\u{a}\u{d}' . \"\\0\" . '\u{b}\u{c}\u{a0}\u{feff}'"),
            false,
        )],
    ),
    m(
        "trimSuffix",
        ABSTRACT_UNICODE,
        false,
        &[p("suffix", "", None, false)],
    ),
    m("upper", ABSTRACT_UNICODE, false, &[]),
    m(
        "localeUpper",
        ABSTRACT_UNICODE,
        false,
        &[p("locale", "string", None, false)],
    ),
    m(
        "width",
        ABSTRACT_UNICODE,
        false,
        &[p("ignoreAnsiDecoration", "bool", Some("true"), false)],
    ),
    m(
        "unwrap",
        ABSTRACT,
        true,
        &[p("values", "array", None, false)],
    ),
    m("wrap", ABSTRACT, true, &[p("values", "array", None, false)]),
    m(
        "after",
        ABSTRACT,
        false,
        &[
            p("needle", "Traversable|array|string", None, false),
            p("includeNeedle", "bool", Some("false"), false),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m(
        "afterLast",
        ABSTRACT,
        false,
        &[
            p("needle", "Traversable|array|string", None, false),
            p("includeNeedle", "bool", Some("false"), false),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m(
        "before",
        ABSTRACT,
        false,
        &[
            p("needle", "Traversable|array|string", None, false),
            p("includeNeedle", "bool", Some("false"), false),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m(
        "beforeLast",
        ABSTRACT,
        false,
        &[
            p("needle", "Traversable|array|string", None, false),
            p("includeNeedle", "bool", Some("false"), false),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m(
        "bytesAt",
        ABSTRACT,
        false,
        &[p("offset", "int", None, false)],
    ),
    m("collapseWhitespace", ABSTRACT, false, &[]),
    m(
        "containsAny",
        ABSTRACT,
        false,
        &[p("needle", "Traversable|array|string", None, false)],
    ),
    m(
        "ensureEnd",
        ABSTRACT,
        false,
        &[p("suffix", "string", None, false)],
    ),
    m(
        "ensureStart",
        ABSTRACT,
        false,
        &[p("prefix", "string", None, false)],
    ),
    m("ignoreCase", ABSTRACT, false, &[]),
    m("isEmpty", ABSTRACT, false, &[]),
    m("jsonSerialize", ABSTRACT, false, &[]),
    m(
        "repeat",
        ABSTRACT,
        false,
        &[p("multiplier", "int", None, false)],
    ),
    m("kebab", ABSTRACT, false, &[]),
    m("pascal", ABSTRACT, false, &[]),
    m(
        "toByteString",
        ABSTRACT,
        false,
        &[p("toEncoding", "?string", Some("NULL"), false)],
    ),
    m("toCodePointString", ABSTRACT, false, &[]),
    m("toString", ABSTRACT, false, &[]),
    m("toUnicodeString", ABSTRACT, false, &[]),
    m(
        "truncate",
        ABSTRACT,
        false,
        &[
            p("length", "int", None, false),
            p("ellipsis", "string", Some("''"), false),
            p(
                "cut",
                "Symfony\\Component\\String\\TruncateMode|bool",
                Some("\\Symfony\\Component\\String\\TruncateMode::Char"),
                false,
            ),
        ],
    ),
    m(
        "wordwrap",
        ABSTRACT,
        false,
        &[
            p("width", "int", Some("75"), false),
            p("break", "string", Some("'\u{a}'"), false),
            p("cut", "bool", Some("false"), false),
        ],
    ),
    m("__serialize", ABSTRACT, false, &[]),
    m("__clone", ABSTRACT, false, &[]),
    m("__toString", ABSTRACT, false, &[]),
];

/// `ByteString`'s public methods, in `get_class_methods()` order.
pub static BYTE_STRING: &[Method] = &[
    m(
        "__construct",
        BYTE,
        false,
        &[p("string", "string", Some("''"), false)],
    ),
    m(
        "fromRandom",
        BYTE,
        true,
        &[
            p("length", "int", Some("16"), false),
            p("alphabet", "?string", Some("NULL"), false),
        ],
    ),
    m("bytesAt", BYTE, false, &[p("offset", "int", None, false)]),
    m("append", BYTE, false, &[p("suffix", "string", None, true)]),
    m("camel", BYTE, false, &[]),
    m(
        "chunk",
        BYTE,
        false,
        &[p("length", "int", Some("1"), false)],
    ),
    m(
        "endsWith",
        BYTE,
        false,
        &[p(
            "suffix",
            "Traversable|Symfony\\Component\\String\\AbstractString|array|string",
            None,
            false,
        )],
    ),
    m(
        "equalsTo",
        BYTE,
        false,
        &[p(
            "string",
            "Traversable|Symfony\\Component\\String\\AbstractString|array|string",
            None,
            false,
        )],
    ),
    m("folded", BYTE, false, &[]),
    m(
        "indexOf",
        BYTE,
        false,
        &[
            p(
                "needle",
                "Traversable|Symfony\\Component\\String\\AbstractString|array|string",
                None,
                false,
            ),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m(
        "indexOfLast",
        BYTE,
        false,
        &[
            p(
                "needle",
                "Traversable|Symfony\\Component\\String\\AbstractString|array|string",
                None,
                false,
            ),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m("isUtf8", BYTE, false, &[]),
    m(
        "join",
        BYTE,
        false,
        &[
            p("strings", "array", None, false),
            p("lastGlue", "?string", Some("NULL"), false),
        ],
    ),
    m("length", BYTE, false, &[]),
    m("lower", BYTE, false, &[]),
    m(
        "match",
        BYTE,
        false,
        &[
            p("regexp", "string", None, false),
            p("flags", "int", Some("0"), false),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m(
        "padBoth",
        BYTE,
        false,
        &[
            p("length", "int", None, false),
            p("padStr", "string", Some("' '"), false),
        ],
    ),
    m(
        "padEnd",
        BYTE,
        false,
        &[
            p("length", "int", None, false),
            p("padStr", "string", Some("' '"), false),
        ],
    ),
    m(
        "padStart",
        BYTE,
        false,
        &[
            p("length", "int", None, false),
            p("padStr", "string", Some("' '"), false),
        ],
    ),
    m("prepend", BYTE, false, &[p("prefix", "string", None, true)]),
    m(
        "replace",
        BYTE,
        false,
        &[
            p("from", "string", None, false),
            p("to", "string", None, false),
        ],
    ),
    m(
        "replaceMatches",
        BYTE,
        false,
        &[
            p("fromRegexp", "string", None, false),
            p("to", "callable|string", None, false),
        ],
    ),
    m("reverse", BYTE, false, &[]),
    m(
        "slice",
        BYTE,
        false,
        &[
            p("start", "int", Some("0"), false),
            p("length", "?int", Some("NULL"), false),
        ],
    ),
    m("snake", BYTE, false, &[]),
    m(
        "splice",
        BYTE,
        false,
        &[
            p("replacement", "string", None, false),
            p("start", "int", Some("0"), false),
            p("length", "?int", Some("NULL"), false),
        ],
    ),
    m(
        "split",
        BYTE,
        false,
        &[
            p("delimiter", "string", None, false),
            p("limit", "?int", Some("NULL"), false),
            p("flags", "?int", Some("NULL"), false),
        ],
    ),
    m(
        "startsWith",
        BYTE,
        false,
        &[p(
            "prefix",
            "Traversable|Symfony\\Component\\String\\AbstractString|array|string",
            None,
            false,
        )],
    ),
    m(
        "title",
        BYTE,
        false,
        &[p("allWords", "bool", Some("false"), false)],
    ),
    m(
        "toUnicodeString",
        BYTE,
        false,
        &[p("fromEncoding", "?string", Some("NULL"), false)],
    ),
    m(
        "toCodePointString",
        BYTE,
        false,
        &[p("fromEncoding", "?string", Some("NULL"), false)],
    ),
    m(
        "trim",
        BYTE,
        false,
        &[p(
            "chars",
            "string",
            Some("' \u{9}\u{a}\u{d}' . \"\\0\" . '\u{b}\u{c}'"),
            false,
        )],
    ),
    m(
        "trimEnd",
        BYTE,
        false,
        &[p(
            "chars",
            "string",
            Some("' \u{9}\u{a}\u{d}' . \"\\0\" . '\u{b}\u{c}'"),
            false,
        )],
    ),
    m(
        "trimStart",
        BYTE,
        false,
        &[p(
            "chars",
            "string",
            Some("' \u{9}\u{a}\u{d}' . \"\\0\" . '\u{b}\u{c}'"),
            false,
        )],
    ),
    m("upper", BYTE, false, &[]),
    m(
        "width",
        BYTE,
        false,
        &[p("ignoreAnsiDecoration", "bool", Some("true"), false)],
    ),
    m(
        "unwrap",
        ABSTRACT,
        true,
        &[p("values", "array", None, false)],
    ),
    m("wrap", ABSTRACT, true, &[p("values", "array", None, false)]),
    m(
        "after",
        ABSTRACT,
        false,
        &[
            p("needle", "Traversable|array|string", None, false),
            p("includeNeedle", "bool", Some("false"), false),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m(
        "afterLast",
        ABSTRACT,
        false,
        &[
            p("needle", "Traversable|array|string", None, false),
            p("includeNeedle", "bool", Some("false"), false),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m(
        "before",
        ABSTRACT,
        false,
        &[
            p("needle", "Traversable|array|string", None, false),
            p("includeNeedle", "bool", Some("false"), false),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m(
        "beforeLast",
        ABSTRACT,
        false,
        &[
            p("needle", "Traversable|array|string", None, false),
            p("includeNeedle", "bool", Some("false"), false),
            p("offset", "int", Some("0"), false),
        ],
    ),
    m("collapseWhitespace", ABSTRACT, false, &[]),
    m(
        "containsAny",
        ABSTRACT,
        false,
        &[p("needle", "Traversable|array|string", None, false)],
    ),
    m(
        "ensureEnd",
        ABSTRACT,
        false,
        &[p("suffix", "string", None, false)],
    ),
    m(
        "ensureStart",
        ABSTRACT,
        false,
        &[p("prefix", "string", None, false)],
    ),
    m("ignoreCase", ABSTRACT, false, &[]),
    m("isEmpty", ABSTRACT, false, &[]),
    m("jsonSerialize", ABSTRACT, false, &[]),
    m(
        "repeat",
        ABSTRACT,
        false,
        &[p("multiplier", "int", None, false)],
    ),
    m("kebab", ABSTRACT, false, &[]),
    m("pascal", ABSTRACT, false, &[]),
    m(
        "toByteString",
        ABSTRACT,
        false,
        &[p("toEncoding", "?string", Some("NULL"), false)],
    ),
    m("toString", ABSTRACT, false, &[]),
    m(
        "trimPrefix",
        ABSTRACT,
        false,
        &[p("prefix", "", None, false)],
    ),
    m(
        "trimSuffix",
        ABSTRACT,
        false,
        &[p("suffix", "", None, false)],
    ),
    m(
        "truncate",
        ABSTRACT,
        false,
        &[
            p("length", "int", None, false),
            p("ellipsis", "string", Some("''"), false),
            p(
                "cut",
                "Symfony\\Component\\String\\TruncateMode|bool",
                Some("\\Symfony\\Component\\String\\TruncateMode::Char"),
                false,
            ),
        ],
    ),
    m(
        "wordwrap",
        ABSTRACT,
        false,
        &[
            p("width", "int", Some("75"), false),
            p("break", "string", Some("'\u{a}'"), false),
            p("cut", "bool", Some("false"), false),
        ],
    ),
    m("__serialize", ABSTRACT, false, &[]),
    m("__clone", ABSTRACT, false, &[]),
    m("__toString", ABSTRACT, false, &[]),
];
