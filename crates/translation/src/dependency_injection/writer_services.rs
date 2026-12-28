//! The writer services of symfony/translation as PHP object values, with
//! the class registry constructors a container creates them with:
//! `translation.writer` (`addDumper()` calls) and the `translation.dumper.*`
//! services.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::ClassRegistry;
use symfony_dependency_injection::class_metadata::ClassMetadata;

use super::extractor_services::{downcast, string_argument, type_error};
use super::services::{argument, string_of};
use crate::dumper::{
    CsvFileDumper, DumperInterface, IcuResFileDumper, IniFileDumper, JsonFileDumper, MoFileDumper,
    PhpFileDumper, PoFileDumper, QtFileDumper, XliffFileDumper, YamlFileDumper,
};
use crate::exception::Error;
use crate::message_catalogue::MessageCatalogue;
use crate::writer::{TranslationWriter, TranslationWriterInterface};

/// `TranslationWriter::class`.
pub const TRANSLATION_WRITER: &str = "Symfony\\Component\\Translation\\Writer\\TranslationWriter";

/// `TranslationWriterInterface::class`.
pub const TRANSLATION_WRITER_INTERFACE: &str =
    "Symfony\\Component\\Translation\\Writer\\TranslationWriterInterface";

/// `XliffFileDumper::class`.
pub const XLIFF_FILE_DUMPER: &str = "Symfony\\Component\\Translation\\Dumper\\XliffFileDumper";

const DUMPER_INTERFACE: &str = "Symfony\\Component\\Translation\\Dumper\\DumperInterface";

/// A [`TranslationWriter`] held as a PHP object; `addDumper()` adds to it.
#[derive(Debug, Default)]
pub struct WriterObject(Mutex<TranslationWriter>);

impl WriterObject {
    /// The writer a value holds.
    pub fn of(value: &Value) -> Option<Arc<dyn TranslationWriterInterface>> {
        downcast::<Self>(value).map(|writer| writer as Arc<dyn TranslationWriterInterface>)
    }

    fn writer(&self) -> TranslationWriter {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl TranslationWriterInterface for WriterObject {
    fn write(
        &self,
        catalogue: &MessageCatalogue,
        format: &str,
        options: &PhpArray,
    ) -> Result<(), Error> {
        self.writer().write(catalogue, format, options)
    }

    fn get_formats(&self) -> Vec<String> {
        self.writer().get_formats()
    }
}

impl PhpObject for WriterObject {
    fn class(&self) -> &str {
        TRANSLATION_WRITER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [TRANSLATION_WRITER, TRANSLATION_WRITER_INTERFACE]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        ["addDumper", "getFormats"].map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("getFormats") {
            return Some(Ok(Value::Array(PhpArray::list(
                self.get_formats().into_iter().map(Value::from),
            ))));
        }
        if !name.eq_ignore_ascii_case("addDumper") {
            return None;
        }
        let dumper = arguments.get(1).cloned().unwrap_or_default();
        let Some(dumper) = DumperObject::of(&dumper) else {
            return Some(Err(type_error(
                "Symfony\\Component\\Translation\\Writer\\TranslationWriter::addDumper",
                2,
                "dumper",
                DUMPER_INTERFACE,
                &dumper,
            )));
        };
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .add_dumper(&string_argument(arguments, 0), dumper);
        Some(Ok(Value::Null))
    }
}

/// A dumper of `class` held as a PHP object.
pub struct DumperObject {
    class: String,
    dumper: Arc<dyn DumperInterface>,
    /// The dumper as an `XliffFileDumper`, if it is one.
    xliff: Option<XliffFileDumper>,
}

impl std::fmt::Debug for DumperObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DumperObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl DumperObject {
    /// `dumper` as a value of class `class`.
    pub fn value(class: &str, dumper: Arc<dyn DumperInterface>) -> Value {
        Value::Object(Arc::new(Self {
            class: class.to_owned(),
            dumper,
            xliff: None,
        }))
    }

    /// `dumper` as a value.
    pub fn xliff_value(dumper: XliffFileDumper) -> Value {
        Value::Object(Arc::new(Self {
            class: XLIFF_FILE_DUMPER.to_owned(),
            dumper: Arc::new(dumper.clone()),
            xliff: Some(dumper),
        }))
    }

    /// The `XliffFileDumper` a value holds.
    pub fn xliff_of(value: &Value) -> Option<XliffFileDumper> {
        downcast::<Self>(value)?.xliff.clone()
    }

    /// The dumper a value holds.
    pub fn of(value: &Value) -> Option<Arc<dyn DumperInterface>> {
        downcast::<Self>(value).map(|object| Arc::clone(&object.dumper))
    }
}

impl PhpObject for DumperObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class) || class.eq_ignore_ascii_case(DUMPER_INTERFACE)
    }
}

/// `$extension` of the dumpers whose files can have two extensions.
fn extension(arguments: &PhpArray, default: &str) -> String {
    argument(arguments, 0, "extension")
        .and_then(string_of)
        .unwrap_or_else(|| default.to_owned())
}

type NewDumper = fn(&PhpArray) -> Arc<dyn DumperInterface>;

/// The dumpers, by the name of their class.
const DUMPERS: [(&str, NewDumper); 9] = [
    ("CsvFileDumper", |_| Arc::new(CsvFileDumper::new())),
    ("IcuResFileDumper", |_| Arc::new(IcuResFileDumper::new())),
    ("IniFileDumper", |_| Arc::new(IniFileDumper::new())),
    ("JsonFileDumper", |_| Arc::new(JsonFileDumper::new())),
    ("MoFileDumper", |_| Arc::new(MoFileDumper::new())),
    ("PhpFileDumper", |_| Arc::new(PhpFileDumper::new())),
    ("PoFileDumper", |_| Arc::new(PoFileDumper::new())),
    ("QtFileDumper", |_| Arc::new(QtFileDumper::new())),
    ("YamlFileDumper", |arguments| {
        Arc::new(YamlFileDumper::new(&extension(arguments, "yml")))
    }),
];

/// Declares to `registry` the constructors of the writer and the dumpers.
/// The metadata the registry already has (recorded from PHP) is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    registry.add_implementation(
        ClassMetadata::class(TRANSLATION_WRITER)
            .with_constructor(|_| Ok(Value::Object(Arc::new(WriterObject::default())))),
    );
    registry.add_implementation(ClassMetadata::class(XLIFF_FILE_DUMPER).with_constructor(
        |arguments| {
            let dumper = XliffFileDumper::new(&extension(arguments, "xlf"));
            Ok(DumperObject::xliff_value(dumper))
        },
    ));
    for (name, new_dumper) in DUMPERS {
        let class = format!("Symfony\\Component\\Translation\\Dumper\\{name}");
        registry.add_implementation(
            ClassMetadata::class(&class)
                .with_constructor(move |a| Ok(DumperObject::value(&class, new_dumper(a)))),
        );
    }
}
