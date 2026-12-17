//! What the profiler needs of a data collector beyond
//! `DataCollectorInterface`: PHP's `clone`, `serialize()` (its class and
//! `__serialize()`), `instanceof LateDataCollectorInterface` and
//! `LoggerDataCollector::countErrors()`; and the getters the profiler's
//! templates call.
//!
//! Upstream: none

use std::any::Any;
use std::sync::{Arc, Mutex};

use php_value::{PhpArray, Thrown, Value};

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

/// A collector shared by the profiler or a profile and its callers (PHP
/// objects are handles).
pub type Collector = Arc<Mutex<Box<dyn ProfiledCollector>>>;

/// A [`Collector`] that holds `collector`.
pub fn collector(collector: Box<dyn ProfiledCollector>) -> Collector {
    Arc::new(Mutex::new(collector))
}
