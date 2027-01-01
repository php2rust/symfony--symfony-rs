//! Port of Symfony\Component\DependencyInjection\Argument\RewindableGenerator.php.
//!
//! A generator that starts again on each iteration: the closure gives a
//! new iterator of `key => value` pairs each time (a creation error is an
//! `Err` item), and the count is a number or a callable called once, on
//! the first `count()`.
//!
//! Upstream: symfony/dependency-injection Argument/RewindableGenerator.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::iteration::{Generator as PhpGenerator, PhpIterator};
use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use crate::exception::{Result, to_thrown};

/// `Symfony\Component\DependencyInjection\Argument\RewindableGenerator`.
pub const REWINDABLE_GENERATOR_CLASS: &str =
    "Symfony\\Component\\DependencyInjection\\Argument\\RewindableGenerator";

/// One run of the generator: `key => value` pairs.
pub type Generator = Box<dyn Iterator<Item = Result<(Value, Value)>>>;

type GeneratorFn = Arc<dyn Fn() -> Generator + Send + Sync>;
type CountFn = Arc<dyn Fn() -> Result<i64> + Send + Sync>;

enum Count {
    Known(i64),
    Lazy(CountFn),
}

/// `RewindableGenerator` (`\IteratorAggregate`, `\Countable`).
pub struct RewindableGenerator {
    generator: GeneratorFn,
    count: Mutex<Count>,
}

impl fmt::Debug for RewindableGenerator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "RewindableGenerator#{:p}", std::ptr::from_ref(self))
    }
}

/// One `foreach` over the pairs of a [`Generator`]: each turn makes only
/// its own pair, so a service that the loop does not reach is not made.
struct Turns {
    pairs: Generator,
    /// The pair of this turn: `None` before the first one and after the
    /// last one.
    current: Option<(Value, Value)>,
}

impl PhpIterator for Turns {
    fn rewind(&mut self) -> std::result::Result<(), Thrown> {
        self.next()
    }

    fn valid(&mut self) -> std::result::Result<bool, Thrown> {
        Ok(self.current.is_some())
    }

    fn current(&mut self) -> std::result::Result<Value, Thrown> {
        Ok(self
            .current
            .as_ref()
            .map_or(Value::Null, |(_, v)| v.clone()))
    }

    fn key(&mut self) -> std::result::Result<Value, Thrown> {
        Ok(self
            .current
            .as_ref()
            .map_or(Value::Null, |(k, _)| k.clone()))
    }

    fn next(&mut self) -> std::result::Result<(), Thrown> {
        self.current = None;
        self.current = self.pairs.next().transpose().map_err(to_thrown)?;
        Ok(())
    }
}

/// `foreach` over a new run.
pub(crate) fn turns(pairs: Generator) -> Box<dyn PhpIterator> {
    Box::new(Turns {
        pairs,
        current: None,
    })
}

/// `getIterator()` called by PHP code: a `\Generator` that runs at its
/// first use. It is an object of PHP, which can go to another thread, so
/// that use makes all pairs.
pub(crate) fn generator_object(run: impl FnOnce() -> Generator + Send + 'static) -> Value {
    PhpGenerator::object(std::iter::once_with(run).flat_map(|pairs| {
        pairs
            .map(|pair| pair.map_err(to_thrown))
            .collect::<Vec<_>>()
    }))
}

impl PhpObject for RewindableGenerator {
    fn class(&self) -> &str {
        REWINDABLE_GENERATOR_CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        Self::instance_of(class)
    }

    fn methods(&self) -> Vec<String> {
        vec!["getIterator".to_owned(), "count".to_owned()]
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<std::result::Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "getiterator" => {
                let run = Arc::clone(&self.generator);
                Some(Ok(generator_object(move || run())))
            }
            "count" => Some(self.php_count()?.map(Value::Int)),
            _ => None,
        }
    }

    fn iterator(&self) -> Option<std::result::Result<Box<dyn PhpIterator>, Thrown>> {
        Some(Ok(turns(self.get_iterator())))
    }

    fn php_count(&self) -> Option<std::result::Result<i64, Thrown>> {
        Some(self.count().map_err(to_thrown))
    }
}

impl RewindableGenerator {
    /// `new RewindableGenerator($generator, $count)` with a known count.
    pub fn new(generator: impl Fn() -> Generator + Send + Sync + 'static, count: i64) -> Self {
        Self {
            generator: Arc::new(generator),
            count: Mutex::new(Count::Known(count)),
        }
    }

    /// `new RewindableGenerator($generator, $count)` with a count
    /// callable.
    pub fn with_count_callback(
        generator: impl Fn() -> Generator + Send + Sync + 'static,
        count: impl Fn() -> Result<i64> + Send + Sync + 'static,
    ) -> Self {
        Self {
            generator: Arc::new(generator),
            count: Mutex::new(Count::Lazy(Arc::new(count))),
        }
    }

    /// A generator over fixed pairs, as an `\ArrayIterator` is.
    pub fn from_pairs(pairs: Vec<(Value, Value)>) -> Self {
        let count = i64::try_from(pairs.len()).unwrap_or(i64::MAX);
        Self::new(
            move || -> Generator { Box::new(pairs.clone().into_iter().map(Ok)) },
            count,
        )
    }

    /// The generator as an object value.
    pub fn into_value(self) -> Value {
        Value::Object(Arc::new(self))
    }

    /// `$generator instanceof $class`.
    pub fn instance_of(class: &str) -> bool {
        matches!(
            class.trim_start_matches('\\'),
            REWINDABLE_GENERATOR_CLASS | "IteratorAggregate" | "Traversable" | "Countable"
        )
    }

    /// `getIterator()`: a new run.
    pub fn get_iterator(&self) -> Generator {
        (self.generator)()
    }

    /// `count()`.
    pub fn count(&self) -> Result<i64> {
        let callback = match &*self.count.lock().unwrap_or_else(PoisonError::into_inner) {
            Count::Known(count) => return Ok(*count),
            Count::Lazy(callback) => callback.clone(),
        };
        let count = callback()?;
        *self.count.lock().unwrap_or_else(PoisonError::into_inner) = Count::Known(count);
        Ok(count)
    }
}
