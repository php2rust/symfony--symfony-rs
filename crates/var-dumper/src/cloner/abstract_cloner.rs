//! Port of Symfony\Component\VarDumper\Cloner\AbstractCloner.php: the
//! casters, the limits, and casting an object or a resource to the array
//! a dump shows.
//!
//! The default casters are the ones whose caster classes are ported:
//! `Caster::castPhpIncompleteClass()`, `StubCaster`'s, `ExceptionCaster`'s
//! (exceptions, traces, frames, `FlattenException`,
//! `SilencedErrorContext`), `ReflectionCaster`'s, `DateCaster`'s and
//! `SplCaster`'s, `SymfonyCaster`'s uid and Messenger stamp casters, and the resource casters; the extension casters are
//! not. PHP's error handler around a clone and the garbage collector
//! switch have no counterpart.
//!
//! Upstream: symfony/var-dumper Cloner/AbstractCloner.php Cloner/ClonerInterface.php

use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpString, Thrown, Value};

use super::data::Data;
use super::stub::{Kind, Stub, StubObject};
use super::var_cloner::object_id;
use crate::caster::caster::Caster;
use crate::caster::{
    date_caster, dom_caster, exception_caster, reflection_caster, resource_caster, spl_caster,
    stub_caster, symfony_caster, xml_reader_caster,
};
use crate::exception::throwing_caster_exception;
use crate::reflection;

/// A caster: `($object, $array, $stub, $isNested, $filter)` gives the new
/// array, or the exception it threw.
pub type CasterFn =
    Arc<dyn Fn(&Value, PhpArray, &mut Stub, bool, i64) -> Result<PhpArray, Thrown> + Send + Sync>;

/// A caster from a function.
pub fn caster(
    f: impl Fn(&Value, PhpArray, &mut Stub, bool, i64) -> Result<PhpArray, Thrown>
    + Send
    + Sync
    + 'static,
) -> CasterFn {
    Arc::new(f)
}

/// `ClonerInterface`: clones a PHP value.
pub trait ClonerInterface {
    /// `cloneVar($var)`.
    fn clone_var(&mut self, var: &Value) -> Data;
}

const STUB_CASTER_CUT_INTERNALS: [&str; 11] = [
    "Doctrine\\Common\\Persistence\\ObjectManager",
    "Doctrine\\Persistence\\ObjectManager",
    "Symfony\\Bridge\\Monolog\\Logger",
    "Symfony\\Component\\DependencyInjection\\ContainerInterface",
    "Symfony\\Component\\EventDispatcher\\EventDispatcherInterface",
    "Symfony\\Component\\VarDumper\\Cloner\\AbstractCloner",
    "PHPUnit_Framework_MockObject_MockObject",
    "PHPUnit\\Framework\\MockObject\\MockObject",
    "PHPUnit\\Framework\\MockObject\\Stub",
    "Prophecy\\Prophecy\\ProphecySubjectInterface",
    "Mockery\\MockInterface",
];

#[expect(
    clippy::too_many_lines,
    reason = "one table, as $defaultCasters is upstream"
)]
fn initial_default_casters() -> Vec<(String, CasterFn)> {
    let mut casters: Vec<(String, CasterFn)> = vec![
        (
            "__PHP_Incomplete_Class".to_owned(),
            caster(|c, a, stub, nested, _| {
                Ok(Caster::cast_php_incomplete_class(c, a, stub, nested))
            }),
        ),
        (
            "Symfony\\Component\\VarDumper\\Caster\\CutStub".to_owned(),
            caster(|c, a, stub, nested, _| Ok(stub_caster::cast_stub(c, a, stub, nested))),
        ),
        (
            "Symfony\\Component\\VarDumper\\Caster\\CutArrayStub".to_owned(),
            caster(|c, a, stub, nested, _| Ok(stub_caster::cast_cut_array(c, a, stub, nested))),
        ),
        (
            "Symfony\\Component\\VarDumper\\Caster\\ClassDumpStub".to_owned(),
            caster(|c, a, stub, nested, _| Ok(stub_caster::cast_class_dump(c, a, stub, nested))),
        ),
        (
            "Symfony\\Component\\VarDumper\\Caster\\ConstStub".to_owned(),
            caster(|c, a, stub, nested, _| Ok(stub_caster::cast_stub(c, a, stub, nested))),
        ),
        (
            "Symfony\\Component\\VarDumper\\Caster\\EnumStub".to_owned(),
            caster(|c, a, stub, nested, _| Ok(stub_caster::cast_enum(c, a, stub, nested))),
        ),
        (
            "Symfony\\Component\\VarDumper\\Caster\\ScalarStub".to_owned(),
            caster(|c, a, stub, _, _| Ok(stub_caster::cast_scalar(c, a, stub))),
        ),
    ];
    casters.extend([
        (
            "Symfony\\Component\\VarDumper\\Caster\\TraceStub".to_owned(),
            caster(|c, a, stub, nested, _| {
                Ok(exception_caster::cast_trace_stub(c, a, stub, nested))
            }),
        ),
        (
            "Symfony\\Component\\VarDumper\\Caster\\FrameStub".to_owned(),
            caster(|c, a, _, nested, _| Ok(exception_caster::cast_frame_stub(c, a, nested))),
        ),
        (
            exception_caster::FLATTEN_EXCEPTION.to_owned(),
            caster(|_, a, _, nested, _| Ok(exception_caster::cast_flatten_exception(a, nested))),
        ),
        (
            "ErrorException".to_owned(),
            caster(|_, a, _, _, _| Ok(exception_caster::cast_error_exception(a))),
        ),
        (
            "Exception".to_owned(),
            caster(|_, a, stub, _, filter| Ok(exception_caster::cast_exception(a, stub, filter))),
        ),
        (
            "Error".to_owned(),
            caster(|_, a, stub, _, filter| Ok(exception_caster::cast_error(a, stub, filter))),
        ),
        (
            exception_caster::SILENCED_ERROR_CONTEXT.to_owned(),
            caster(|_, a, _, _, _| Ok(exception_caster::cast_silenced_error_context(a))),
        ),
    ]);
    casters.extend([
        (
            "Symfony\\Component\\Uid\\Ulid".to_owned(),
            caster(|c, a, _, _, _| symfony_caster::cast_ulid(c, a)),
        ),
        (
            "Symfony\\Component\\Uid\\Uuid".to_owned(),
            caster(|c, a, _, _, _| symfony_caster::cast_uuid(c, a)),
        ),
        (
            symfony_caster::ERROR_DETAILS_STAMP.to_owned(),
            caster(|_, a, _, _, _| Ok(symfony_caster::cast_error_details_stamp(a))),
        ),
        (
            symfony_caster::HANDLED_STAMP.to_owned(),
            caster(|_, a, _, _, _| Ok(symfony_caster::cast_handled_stamp(a))),
        ),
        (
            symfony_caster::SENT_STAMP.to_owned(),
            caster(|_, a, _, _, _| Ok(symfony_caster::cast_sent_stamp(a))),
        ),
    ]);
    casters.push((
        "Closure".to_owned(),
        caster(|c, a, stub, _, filter| Ok(reflection_caster::cast_closure(c, a, stub, filter))),
    ));
    casters.extend(
        [
            ("ReflectionType", caster(reflection_caster::cast_type)),
            (
                "ReflectionAttribute",
                caster(reflection_caster::cast_attribute),
            ),
            ("ReflectionClass", caster(reflection_caster::cast_class)),
            (
                "ReflectionClassConstant",
                caster(reflection_caster::cast_class_constant),
            ),
            (
                "ReflectionFunctionAbstract",
                caster(reflection_caster::cast_function_abstract),
            ),
            ("ReflectionMethod", caster(reflection_caster::cast_method)),
            (
                "ReflectionParameter",
                caster(reflection_caster::cast_parameter),
            ),
            (
                "ReflectionProperty",
                caster(reflection_caster::cast_property),
            ),
        ]
        .map(|(class, c)| (class.to_owned(), c)),
    );
    casters.extend(
        [
            ("ArrayObject", caster(spl_caster::cast_spl_array)),
            ("ArrayIterator", caster(spl_caster::cast_spl_array)),
            (
                "SplDoublyLinkedList",
                caster(spl_caster::cast_doubly_linked_list),
            ),
            ("SplFileInfo", caster(spl_caster::cast_file_info)),
            ("SplFileObject", caster(spl_caster::cast_file_object)),
            ("SplHeap", caster(spl_caster::cast_heap)),
            ("SplObjectStorage", caster(spl_caster::cast_object_storage)),
            ("SplPriorityQueue", caster(spl_caster::cast_heap)),
            ("OuterIterator", caster(spl_caster::cast_outer_iterator)),
            ("WeakMap", caster(spl_caster::cast_weak_map)),
            ("WeakReference", caster(spl_caster::cast_weak_reference)),
        ]
        .map(|(class, c)| (class.to_owned(), c)),
    );
    casters.extend([
        (
            "DateTimeInterface".to_owned(),
            caster(date_caster::cast_date_time),
        ),
        (
            "DateInterval".to_owned(),
            caster(date_caster::cast_interval),
        ),
        (
            "DateTimeZone".to_owned(),
            caster(date_caster::cast_time_zone),
        ),
        ("DatePeriod".to_owned(), caster(date_caster::cast_period)),
    ]);
    casters.extend(
        [
            (
                "DOMException",
                caster(|_, a, _, _, _| Ok(dom_caster::cast_exception(a))),
            ),
            (
                "Dom\\Exception",
                caster(|_, a, _, _, _| Ok(dom_caster::cast_exception(a))),
            ),
            (
                "DOMImplementation",
                caster(|_, a, _, _, _| Ok(dom_caster::cast_implementation(a))),
            ),
            (
                "Dom\\Implementation",
                caster(|_, a, _, _, _| Ok(dom_caster::cast_implementation(a))),
            ),
            ("DOMDocument", caster(dom_caster::cast_document)),
            ("Dom\\XMLDocument", caster(dom_caster::cast_xml_document)),
            ("Dom\\HTMLDocument", caster(dom_caster::cast_html_document)),
        ]
        .map(|(class, c)| (class.to_owned(), c)),
    );
    casters.push((
        "XMLReader".to_owned(),
        caster(xml_reader_caster::cast_xml_reader),
    ));
    {
        use crate::caster::{curl_caster, doctrine_caster, pdo_caster, sqlite_caster};
        casters.extend(
            [
                (
                    "Doctrine\\Common\\Proxy\\Proxy",
                    caster(|o, a, stub, nested, filter| {
                        Ok(doctrine_caster::cast_common_proxy(
                            o, a, stub, nested, filter,
                        ))
                    }),
                ),
                (
                    "Doctrine\\ORM\\Proxy\\Proxy",
                    caster(|o, a, stub, nested, filter| {
                        Ok(doctrine_caster::cast_orm_proxy(o, a, stub, nested, filter))
                    }),
                ),
                (
                    "Doctrine\\ORM\\PersistentCollection",
                    caster(|o, a, stub, nested, filter| {
                        Ok(doctrine_caster::cast_persistent_collection(
                            o, a, stub, nested, filter,
                        ))
                    }),
                ),
                (
                    "CurlHandle",
                    caster(|o, a, stub, nested, filter| {
                        Ok(curl_caster::cast_curl(o, a, stub, nested, filter))
                    }),
                ),
                ("PDO", caster(pdo_caster::cast_pdo)),
                ("PDOStatement", caster(pdo_caster::cast_pdo_statement)),
                ("SQLite3Result", caster(sqlite_caster::cast_sqlite3_result)),
            ]
            .map(|(class, c)| (class.to_owned(), c)),
        );
    }
    #[cfg(feature = "intl")]
    {
        use crate::caster::intl_caster;
        casters.extend(
            [
                (
                    "MessageFormatter",
                    caster(intl_caster::cast_message_formatter),
                ),
                (
                    "NumberFormatter",
                    caster(intl_caster::cast_number_formatter),
                ),
                ("IntlTimeZone", caster(intl_caster::cast_intl_time_zone)),
                ("IntlCalendar", caster(intl_caster::cast_intl_calendar)),
                (
                    "IntlDateFormatter",
                    caster(intl_caster::cast_intl_date_formatter),
                ),
            ]
            .map(|(class, c)| (class.to_owned(), c)),
        );
    }
    #[cfg(feature = "openssl")]
    {
        use crate::caster::openssl_caster;
        casters.extend(
            [
                (
                    "OpenSSLAsymmetricKey",
                    caster(openssl_caster::cast_openssl_asymmetric_key),
                ),
                (
                    "OpenSSLCertificateSigningRequest",
                    caster(openssl_caster::cast_openssl_csr),
                ),
            ]
            .map(|(class, c)| (class.to_owned(), c)),
        );
    }
    for class in dom_caster::CAST_DOM {
        casters.push(((*class).to_owned(), caster(dom_caster::cast_dom)));
    }
    casters.push((
        ":stream".to_owned(),
        caster(|r, a, stub, nested, _| resource_caster::cast_stream(r, a, stub, nested)),
    ));
    for class in STUB_CASTER_CUT_INTERNALS {
        casters.push((
            class.to_owned(),
            caster(|o, a, stub, nested, _| Ok(stub_caster::cut_internals(o, a, stub, nested))),
        ));
    }
    casters
}

static DEFAULT_CASTERS: RwLock<Option<Vec<(String, CasterFn)>>> = RwLock::new(None);

/// `AbstractCloner::$defaultCasters`.
pub fn default_casters() -> Vec<(String, CasterFn)> {
    DEFAULT_CASTERS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(initial_default_casters)
        .clone()
}

/// `AbstractCloner::addDefaultCasters()`: a caster for a type already
/// listed replaces it, in its place.
pub fn add_default_casters(casters: impl IntoIterator<Item = (String, CasterFn)>) {
    let mut defaults = DEFAULT_CASTERS
        .write()
        .unwrap_or_else(PoisonError::into_inner);
    let defaults = defaults.get_or_insert_with(initial_default_casters);
    for (r#type, callback) in casters {
        if let Some(found) = defaults.iter_mut().find(|(t, _)| *t == r#type) {
            found.1 = callback;
        } else {
            defaults.push((r#type, callback));
        }
    }
}

/// What `castObject()` keeps per class: the number of types to try, the
/// types (the class, its parents, its interfaces, `*`), whether it has
/// `__debugInfo()`, and its file and line.
#[derive(Clone)]
struct ClassInfo {
    parents: Vec<String>,
    has_debug_info: bool,
    file_info: PhpArray,
}

/// The state every cloner has: casters and limits.
#[derive(Clone)]
pub struct AbstractCloner {
    pub(crate) max_items: i64,
    pub(crate) max_string: i64,
    pub(crate) min_depth: i64,
    casters: Vec<(String, Vec<CasterFn>)>,
    class_info: HashMap<String, ClassInfo>,
    pub(crate) filter: i64,
    /// `$previousExceptions`: the `PreviousExceptionStub`s of the current
    /// clone, by exception and number of shared frames.
    pub(crate) previous_exceptions: HashMap<(i64, i64), Value>,
}

impl AbstractCloner {
    /// `new ...Cloner($casters)`: the default casters when `casters` is
    /// `None`.
    pub fn new(casters: Option<Vec<(String, CasterFn)>>) -> Self {
        let mut cloner = Self {
            max_items: 2500,
            max_string: -1,
            min_depth: 1,
            casters: Vec::new(),
            class_info: HashMap::new(),
            filter: 0,
            previous_exceptions: HashMap::new(),
        };
        cloner.add_casters(casters.unwrap_or_else(default_casters));
        cloner
    }

    /// `addCasters()`: adds casters for types, after any already there.
    pub fn add_casters(&mut self, casters: impl IntoIterator<Item = (String, CasterFn)>) {
        for (r#type, callback) in casters {
            if let Some(found) = self.casters.iter_mut().find(|(t, _)| *t == r#type) {
                found.1.push(callback);
            } else {
                self.casters.push((r#type, vec![callback]));
            }
        }
    }

    /// `setMaxItems()`: the maximum number of items past the first level
    /// (-1 for no limit).
    pub const fn set_max_items(&mut self, max_items: i64) {
        self.max_items = max_items;
    }

    /// `setMaxString()`: the maximum cloned length of strings (-1 for no
    /// limit).
    pub const fn set_max_string(&mut self, max_string: i64) {
        self.max_string = max_string;
    }

    /// `setMinDepth()`: the depth up to which items are cloned whatever
    /// `max_items` is.
    pub const fn set_min_depth(&mut self, min_depth: i64) {
        self.min_depth = min_depth;
    }

    fn casters_for(&self, r#type: &str) -> &[CasterFn] {
        self.casters
            .iter()
            .find(|(t, _)| t == r#type)
            .map_or(&[], |(_, c)| c.as_slice())
    }

    fn class_info(
        &mut self,
        obj: &php2rs_compatibility_tools::value::Object,
        class: &str,
    ) -> ClassInfo {
        if let Some(info) = self.class_info.get(class) {
            return info.clone();
        }
        let mut parents = vec![class.to_owned()];
        let stub = StubObject::from_object(obj);
        if let Some(info) = obj.class_info() {
            parents.extend(info.parents.iter().cloned());
            parents.extend(info.interfaces.iter().cloned());
        } else if let Some(stub) = &stub {
            parents.extend(stub.kind().parents().iter().map(|p| (*p).to_owned()));
        }
        // interfaces the object knows it implements without class info
        for (r#type, _) in &self.casters {
            if r#type != "*"
                && !r#type.starts_with(':')
                && !parents.iter().any(|p| p.eq_ignore_ascii_case(r#type))
                && obj.instance_of(r#type)
            {
                parents.push(r#type.clone());
            }
        }
        parents.push("*".to_owned());

        let has_debug_info = obj
            .methods()
            .iter()
            .any(|m| m.eq_ignore_ascii_case("__debugInfo"));

        let internal = obj.class_info().is_some_and(|i| i.internal);
        let mut file_info = PhpArray::new();
        if !internal
            && stub.is_none()
            && let Some(location) = reflection::class_location(class)
        {
            file_info.insert("file", Value::String(PhpString::from(location.file)));
            file_info.insert("line", Value::Int(location.line));
        }
        let info = ClassInfo {
            parents,
            has_debug_info,
            file_info,
        };
        self.class_info.insert(class.to_owned(), info.clone());
        info
    }

    /// `castObject()`: the object in `stub.value` as an array, run through
    /// the casters of its types (`*` first, its class last).
    pub(crate) fn cast_object(&mut self, stub: &mut Stub, is_nested: bool) -> PhpArray {
        let obj = match &stub.value {
            Value::Object(o) => o.clone(),
            _ => return PhpArray::new(),
        };
        let previous = previous_exception(&stub.value);
        if let Some((exception, shared_frames)) = &previous {
            let key = (object_id(exception), *shared_frames);
            if let Some(seen) = self.previous_exceptions.get(&key) {
                stub.value = seen.clone();
                return PhpArray::new();
            }
            self.previous_exceptions.insert(key, stub.value.clone());
            stub.class = Value::from(exception.class());
        }
        let obj = previous.map_or(obj, |(exception, _)| exception);
        let class = stub.class_str();
        if class.contains("@anonymous\0") {
            stub.class = Value::from(php2rs_compatibility_tools::value::value::debug_class_name(
                &class,
            ));
        }
        let info = self.class_info(&obj, &class);
        for (k, v) in info.file_info.iter() {
            if !stub.attr.contains_key(k) {
                stub.attr.insert(k.clone(), v.clone());
            }
        }

        let debug_class = stub.class_str();
        let mut a = Caster::cast_object(&obj, &class, info.has_debug_info, Some(&debug_class));
        let object_value = Value::Object(obj);
        for p in info.parents.iter().rev() {
            for callback in self.casters_for(p).to_vec() {
                match callback(&object_value, a.clone(), stub, is_nested, self.filter) {
                    Ok(next) => a = next,
                    Err(e) => return thrown(stub, &e, &a),
                }
            }
        }
        a
    }

    /// `castResource()`: the resource in `stub.value` through the casters
    /// of `:<type>`.
    pub(crate) fn cast_resource(&self, stub: &mut Stub, is_nested: bool) -> PhpArray {
        let mut a = PhpArray::new();
        let res = stub.value.clone();
        let r#type = format!(":{}", stub.class_str());
        for callback in self.casters_for(&r#type).to_vec() {
            match callback(&res, a.clone(), stub, is_nested, self.filter) {
                Ok(next) => a = next,
                Err(e) => return thrown(stub, &e, &a),
            }
        }
        a
    }
}

/// `['⚠' => new ThrowingCasterException($e)] + $a`, the key virtual for
/// an object.
fn thrown(stub: &Stub, e: &Thrown, a: &PhpArray) -> PhpArray {
    let prefix = if stub.r#type == Stub::TYPE_OBJECT {
        Caster::PREFIX_VIRTUAL
    } else {
        ""
    };
    let mut out = PhpArray::new();
    out.insert(
        Key::from_bytes(format!("{prefix}⚠").as_bytes()),
        throwing_caster_exception::new(e),
    );
    for (k, v) in a.iter() {
        if !out.contains_key(k) {
            out.insert(k.clone(), v.clone());
        }
    }
    out
}

/// The exception that a `PreviousExceptionStub` stands for, with the
/// number of frames it shares with the exception it is previous to.
fn previous_exception(value: &Value) -> Option<(Object, i64)> {
    let previous = StubObject::from_value(value)?;
    let Kind::PreviousExceptionStub(shared_frames) = *previous.kind() else {
        return None;
    };
    match previous.get().value {
        Value::Object(exception) => Some((exception, shared_frames)),
        _ => None,
    }
}
