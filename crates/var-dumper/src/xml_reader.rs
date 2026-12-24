//! PHP's `XMLReader` as a PHP object, for `XmlReaderCaster`: `open()`,
//! `close()`, `setParserProperty()`, `getParserProperty()` and the
//! reader's properties before its first `read()` (PHP 8.4 declares them
//! virtual; recorded from PHP 8.4.27). `read()` and the other cursor
//! methods are not ported.
//!
//! Upstream: none

use std::path::Path;
use std::sync::{LazyLock, Mutex, PoisonError};

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, PropertyKind};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

/// `XMLReader::LOADDTD`.
pub const LOADDTD: i64 = 1;
/// `XMLReader::DEFAULTATTRS`.
pub const DEFAULTATTRS: i64 = 2;
/// `XMLReader::VALIDATE`.
pub const VALIDATE: i64 = 3;
/// `XMLReader::SUBST_ENTITIES`.
pub const SUBST_ENTITIES: i64 = 4;

/// The declared properties, in declaration order, with their types.
const PROPERTIES: &[(&str, &str)] = &[
    ("attributeCount", "int"),
    ("baseURI", "string"),
    ("depth", "int"),
    ("hasAttributes", "bool"),
    ("hasValue", "bool"),
    ("isDefault", "bool"),
    ("isEmptyElement", "bool"),
    ("localName", "string"),
    ("name", "string"),
    ("namespaceURI", "string"),
    ("nodeType", "int"),
    ("prefix", "string"),
    ("value", "string"),
    ("xmlLang", "string"),
];

static CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    let mut info = ClassInfo::new("XMLReader");
    for (name, ty) in PROPERTIES {
        let mut property = PropertyInfo::new(name)
            .typed(ty)
            .kind(PropertyKind::Virtual);
        "XMLReader".clone_into(&mut property.class);
        info.properties.push(property);
    }
    info.internal = true;
    info
});

/// What the reader has: the document it opened and its parser
/// properties (`LOADDTD`, `DEFAULTATTRS`, `VALIDATE`, `SUBST_ENTITIES`).
#[derive(Debug, Default)]
struct State {
    uri: Option<String>,
    properties: [bool; 4],
}

/// `new XMLReader()`.
#[derive(Debug, Default)]
pub struct XmlReader {
    state: Mutex<State>,
}

impl XmlReader {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$reader->open($uri)`: false when the file cannot be read.
    pub fn open(&self, uri: &str) -> bool {
        if !Path::new(uri).is_file() {
            return false;
        }
        let mut state = self.state();
        state.uri = Some(uri.to_owned());
        state.properties = [false; 4];
        true
    }

    /// `$reader->close()`.
    pub fn close(&self) -> bool {
        *self.state() = State::default();
        true
    }

    /// The index of `property`, or the `ValueError` of `method`.
    fn property_index(method: &str, property: i64) -> Result<usize, Thrown> {
        usize::try_from(property - 1)
            .ok()
            .filter(|i| *i < 4)
            .ok_or_else(|| {
                Thrown::new(
                    "ValueError",
                    format!(
                        "XMLReader::{method}(): Argument #1 ($property) must be a valid parser property"
                    ),
                    0,
                )
            })
    }

    fn loaded(&self) -> Result<(), Thrown> {
        if self.state().uri.is_none() {
            return Err(Thrown::new(
                "Error",
                "Cannot access parser properties before loading data",
                0,
            ));
        }
        Ok(())
    }

    /// `$reader->getParserProperty($property)`.
    ///
    /// # Errors
    ///
    /// `Error` before a document is open; `ValueError` for an unknown
    /// property.
    pub fn get_parser_property(&self, property: i64) -> Result<bool, Thrown> {
        self.loaded()?;
        let at = Self::property_index("getParserProperty", property)?;
        Ok(self.state().properties.get(at).copied().unwrap_or(false))
    }

    /// `$reader->setParserProperty($property, $value)`.
    ///
    /// # Errors
    ///
    /// As [`XmlReader::get_parser_property`].
    pub fn set_parser_property(&self, property: i64, value: bool) -> Result<bool, Thrown> {
        self.loaded()?;
        let at = Self::property_index("setParserProperty", property)?;
        let mut state = self.state();
        if let Some(p) = state.properties.get_mut(at) {
            *p = value;
        }
        drop(state);
        Ok(true)
    }

    /// `$reader->$name` before the first `read()`.
    pub fn read(name: &str) -> Option<Value> {
        let (_, ty) = PROPERTIES.iter().find(|(n, _)| *n == name)?;
        Some(match *ty {
            "int" => Value::Int(0),
            "bool" => Value::Bool(false),
            _ => Value::from(""),
        })
    }
}

fn int_argument(arguments: &[Value], at: usize) -> i64 {
    arguments.get(at).map_or(0, php_value::ops::to_int)
}

impl PhpObject for XmlReader {
    fn class(&self) -> &'static str {
        "XMLReader"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&CLASS)
    }

    fn property(&self, name: &[u8]) -> Option<Value> {
        Self::read(&String::from_utf8_lossy(name))
    }

    fn methods(&self) -> Vec<String> {
        ["open", "close", "getParserProperty", "setParserProperty"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let result = match name.to_ascii_lowercase().as_str() {
            "open" => {
                let uri = arguments.first().map_or_else(String::new, |v| {
                    String::from_utf8_lossy(&crate::string(v)).into_owned()
                });
                Ok(Value::Bool(self.open(&uri)))
            }
            "close" => Ok(Value::Bool(self.close())),
            "getparserproperty" => self
                .get_parser_property(int_argument(arguments, 0))
                .map(Value::Bool),
            "setparserproperty" => self
                .set_parser_property(
                    int_argument(arguments, 0),
                    arguments.get(1).is_some_and(Value::is_truthy),
                )
                .map(Value::Bool),
            _ => return None,
        };
        Some(result)
    }
}
