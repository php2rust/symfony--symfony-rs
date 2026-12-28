//! What the profiler needs of a data collector beyond
//! `DataCollectorInterface`: PHP's `clone`, `serialize()` (its class and
//! `__serialize()`), `instanceof LateDataCollectorInterface` and
//! `LoggerDataCollector::countErrors()`; and the getters the profiler's
//! templates call, with the object that gives them to a template
//! ([`collector_value`]).
//!
//! Upstream: none

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::data_collector::DataCollectorInterface;

/// A data collector the profiler holds and a profile stores.
pub trait ProfiledCollector: DataCollectorInterface + Send + Any {
    /// The collector's PHP class, as `serialize()` names it.
    fn class(&self) -> &str;

    /// `__serialize()`: the properties `serialize()` writes.
    fn serialize(&self) -> PhpArray;

    /// `clone $collector`.
    fn clone_collector(&self) -> Box<dyn ProfiledCollector>;

    /// `lateCollect()` for a `LateDataCollectorInterface`; `false` for
    /// another collector.
    fn late_collect(&mut self) -> bool {
        false
    }

    /// `countErrors()` for a `LoggerDataCollector`; `None` for another
    /// collector.
    fn count_errors(&self) -> Option<i64> {
        None
    }

    /// `getDumpsCount()` for a `DumpDataCollector`; `None` for another
    /// collector.
    fn dumps_count(&self) -> Option<i64> {
        None
    }

    /// The PHP methods that the profiler's templates call on the collector
    /// (`collector.calls`: `getCalls()`), beyond `getName()`.
    fn template_methods(&self) -> Vec<&'static str> {
        Vec::new()
    }

    /// Calls `name` (one of [`template_methods`]) with `arguments`;
    /// `None` for a method the collector does not have.
    ///
    /// [`template_methods`]: ProfiledCollector::template_methods
    fn call_template_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, Thrown>> {
        let _ = (name, arguments);
        None
    }

    /// The collector, for a downcast to its type.
    fn as_any(&self) -> &dyn Any;

    /// The collector, for a downcast to its type that changes it.
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

/// What [`ProfiledCollector::call_template_method`] gives.
pub type TemplateResult = Option<Result<Value, Thrown>>;

/// The arguments of a template's method call.
pub type TemplateArguments = [Value];

/// The two template methods of a [`ProfiledCollector`], from the getters
/// that the templates call: each name (matched without case, as PHP does)
/// and its value.
///
/// ```ignore
/// impl ProfiledCollector for MemoryDataCollector {
///     template_getters! { self, _arguments;
///         "getMemory" => Value::Int(self.get_memory()),
///     }
///     // ...
/// }
/// ```
#[macro_export]
macro_rules! template_getters {
    ($self:ident, $arguments:ident; $($name:literal => $value:expr),+ $(,)?) => {
        fn template_methods(&self) -> ::std::vec::Vec<&'static str> {
            ::std::vec![$($name),+]
        }

        fn call_template_method(
            &$self,
            name: &str,
            $arguments: &$crate::profiler::collector::TemplateArguments,
        ) -> $crate::profiler::collector::TemplateResult {
            $(
                if name.eq_ignore_ascii_case($name) {
                    return Some(Ok($value));
                }
            )+
            None
        }
    };
}

/// The string of a template method's argument `position`; `None` when it
/// is null or not given.
pub fn string_argument(arguments: &[Value], position: usize) -> Option<String> {
    arguments
        .get(position)
        .filter(|value| !value.is_null())
        .and_then(Value::to_php_string)
        .map(|value| value.to_string_lossy().into_owned())
}

/// A string, or `null`.
pub fn optional_string(value: Option<impl Into<PhpString>>) -> Value {
    value.map_or(Value::Null, |value| Value::String(value.into()))
}

/// A collector shared by the profiler or a profile and its callers (PHP
/// objects are handles).
pub type Collector = Arc<Mutex<Box<dyn ProfiledCollector>>>;

/// A [`Collector`] that holds `collector`.
pub fn collector(collector: Box<dyn ProfiledCollector>) -> Collector {
    Arc::new(Mutex::new(collector))
}

/// A collector as a PHP object for the templates: its class, and the
/// collector itself for the Twig runtime.
#[derive(Clone)]
pub struct CollectorObject {
    class: String,
    collector: Collector,
}

impl fmt::Debug for CollectorObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CollectorObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl CollectorObject {
    /// The collector a PHP value holds.
    pub fn of(value: &Value) -> Option<Collector> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.collector))
    }
}

impl PhpObject for CollectorObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        let collector = self
            .collector
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        std::iter::once("getName")
            .chain(collector.template_methods())
            .map(str::to_owned)
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let collector = self
            .collector
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if name.eq_ignore_ascii_case("getName") {
            return Some(Ok(Value::from(collector.get_name())));
        }
        collector.call_template_method(name, arguments)
    }
}

/// `collector` of the panel templates: the collector's class, `getName()`
/// and the getters it gives the templates.
pub fn collector_value(collector: Collector) -> Value {
    let class = collector
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .class()
        .to_owned();
    Value::new_object(CollectorObject { class, collector })
}
