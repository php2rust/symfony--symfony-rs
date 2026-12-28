//! Port of Symfony\Component\HttpKernel\DataCollector\MemoryDataCollector.php.
//!
//! A Rust process has neither PHP's `memory_get_peak_usage(true)` nor its
//! `memory_limit` setting: the memory is the process's peak resident size
//! (`VmHWM` of `/proc/self/status`, 0 where it cannot be read) and the
//! limit is the one given to [`MemoryDataCollector::with_memory_limit`],
//! `'-1'` (no limit) by default.
//!
//! Upstream: symfony/http-kernel DataCollector/MemoryDataCollector.php

use std::any::Any;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;

use super::{DataCollector, DataCollectorInterface};
use crate::exception::Throwable;
use crate::profiler::ProfiledCollector;
use crate::template_getters;

/// `MemoryDataCollector`.
#[derive(Debug, Clone)]
pub struct MemoryDataCollector {
    base: DataCollector,
    memory_limit: String,
}

impl Default for MemoryDataCollector {
    fn default() -> Self {
        Self::new()
    }
}

/// The collector's class.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\DataCollector\\MemoryDataCollector";

/// The peak resident memory of this process in bytes.
fn memory_get_peak_usage() -> i64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            let line = status.lines().find(|l| l.starts_with("VmHWM:"))?;
            line.split_whitespace().nth(1)?.parse::<i64>().ok()
        })
        .map_or(0, |kib| kib.saturating_mul(1024))
}

/// `intval($value, $base)` for base 8 or 16: leading whitespace, a sign,
/// for base 16 a `0x` prefix, then the digits of the base.
fn intval(value: &str, base: u32) -> i64 {
    let value = value.trim_start_matches([' ', '\t', '\n', '\r', '\x0B', '\x0C']);
    let (negative, value) = match value.as_bytes().first() {
        Some(b'-') => (true, &value[1..]),
        Some(b'+') => (false, &value[1..]),
        _ => (false, value),
    };
    let value = if 16 == base {
        value
            .strip_prefix("0x")
            .or_else(|| value.strip_prefix("0X"))
            .unwrap_or(value)
    } else {
        value
    };
    let mut number: i64 = 0;
    for c in value.chars() {
        let Some(digit) = c.to_digit(base) else {
            break;
        };
        number = number
            .saturating_mul(i64::from(base))
            .saturating_add(i64::from(digit));
    }
    if negative { -number } else { number }
}

impl MemoryDataCollector {
    /// `new MemoryDataCollector()`.
    pub fn new() -> Self {
        Self::with_memory_limit("-1")
    }

    /// With the `memory_limit` setting PHP would read.
    pub fn with_memory_limit(memory_limit: &str) -> Self {
        let mut collector = Self {
            base: DataCollector::new(),
            memory_limit: memory_limit.to_owned(),
        };
        collector.reset();
        collector
    }

    /// The collector made again from its `__serialize()` data.
    pub fn from_serialized(data: &PhpArray) -> Self {
        let mut collector = Self::new();
        collector.base.unserialize(data);
        collector
    }

    fn data(&self, key: &str) -> Value {
        match &self.base.data {
            Value::Array(data) => data.get(&Key::from(key)).cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        }
    }

    fn set_data(&mut self, key: &str, value: Value) {
        if let Value::Array(data) = &mut self.base.data {
            data.insert(key, value);
        }
    }

    /// `getMemory()`.
    pub fn get_memory(&self) -> i64 {
        php2rs_compatibility_tools::value::numeric::int_cast(&self.data("memory"))
    }

    /// `getMemoryLimit()`: an `int`, or a `float` past `PHP_INT_MAX`.
    pub fn get_memory_limit(&self) -> Value {
        self.data("memory_limit")
    }

    /// `updateMemoryUsage()`.
    pub fn update_memory_usage(&mut self) {
        self.set_data("memory", Value::Int(memory_get_peak_usage()));
    }

    /// `convertToBytes($memoryLimit)` (private upstream; its test calls it
    /// by reflection).
    pub fn convert_to_bytes(memory_limit: &str) -> Value {
        if "-1" == memory_limit {
            return Value::Int(-1);
        }

        let memory_limit = memory_limit.to_ascii_lowercase();
        let max = memory_limit.trim_start_matches('+');
        let max = if max.starts_with("0x") {
            intval(max, 16)
        } else if max.starts_with('0') {
            intval(max, 8)
        } else {
            php2rs_compatibility_tools::value::numeric::string_to_int(max.as_bytes())
        };

        let shifts = match memory_limit.as_bytes().last() {
            Some(b't') => 4,
            Some(b'g') => 3,
            Some(b'm') => 2,
            Some(b'k') => 1,
            _ => 0,
        };
        let mut bytes = Value::Int(max);
        for _ in 0..shifts {
            bytes = match bytes {
                Value::Int(i) => i.checked_mul(1024).map_or_else(
                    || {
                        Value::Float(
                            php2rs_compatibility_tools::value::numeric::float_cast(&Value::Int(i))
                                * 1024.0,
                        )
                    },
                    Value::Int,
                ),
                Value::Float(f) => Value::Float(f * 1024.0),
                other => other,
            };
        }
        bytes
    }
}

impl DataCollectorInterface for MemoryDataCollector {
    fn collect(
        &mut self,
        _request: &Request,
        _response: &Response,
        _exception: Option<&Throwable>,
    ) {
        self.update_memory_usage();
    }

    fn get_name(&self) -> String {
        "memory".to_owned()
    }

    fn reset(&mut self) {
        let mut data = PhpArray::new();
        data.insert("memory", Value::Int(0));
        data.insert("memory_limit", Self::convert_to_bytes(&self.memory_limit));
        self.base.data = Value::Array(data);
    }
}

impl ProfiledCollector for MemoryDataCollector {
    fn class(&self) -> &str {
        CLASS
    }

    template_getters! { self, _arguments;
        "getMemory" => Value::Int(self.get_memory()),
        "getMemoryLimit" => self.get_memory_limit(),
    }

    fn serialize(&self) -> PhpArray {
        self.base.serialize()
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    /// `lateCollect()`.
    fn late_collect(&mut self) -> bool {
        self.update_memory_usage();
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
