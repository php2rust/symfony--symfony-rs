//! Port of Symfony\Bridge\Monolog\Formatter\VarDumperFormatter.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Formatter/VarDumperFormatter.php

use std::any::Any;
use std::sync::{Mutex, PoisonError};

use monolog::LogRecord;
use monolog::formatter::FormatterInterface;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_var_dumper::{ClonerInterface, VarCloner};

/// `VarDumperFormatter`: the record as an array, its context and extra
/// cloned for the var-dumper.
pub struct VarDumperFormatter {
    cloner: Mutex<VarCloner>,
}

impl std::fmt::Debug for VarDumperFormatter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VarDumperFormatter").finish_non_exhaustive()
    }
}

impl Default for VarDumperFormatter {
    fn default() -> Self {
        Self::new(None)
    }
}

impl VarDumperFormatter {
    /// `new VarDumperFormatter($cloner)`.
    pub fn new(cloner: Option<VarCloner>) -> Self {
        Self {
            cloner: Mutex::new(cloner.unwrap_or_else(|| VarCloner::new(None))),
        }
    }

    /// `format($record)`.
    pub fn format_record(&self, record: &LogRecord) -> PhpArray {
        let mut cloner = self.cloner.lock().unwrap_or_else(PoisonError::into_inner);
        let mut array = record.to_array();
        let context = cloner.clone_var(&Value::Array(record.context.clone()));
        let extra = cloner.clone_var(&Value::Array(record.extra.clone()));
        array.insert("context", Value::new_object(context));
        array.insert("extra", Value::new_object(extra));
        array
    }
}

impl FormatterInterface for VarDumperFormatter {
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        Ok(Value::Array(self.format_record(record)))
    }

    /// `formatBatch($records)`: upstream sets `$record[$k]`, which a
    /// `LogRecord` refuses for any key but `extra` and `formatted`.
    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown> {
        let mut out = PhpArray::new();
        for (k, record) in (0_i64..).zip(records) {
            let formatted = self.format(record)?;
            let mut record = record.clone();
            record.offset_set(&k.to_string(), formatted)?;
            out.insert(Key::Int(k), Value::Array(record.to_array()));
        }
        Ok(Value::Array(out))
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
