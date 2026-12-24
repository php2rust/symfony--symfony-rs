//! Port of Symfony\Component\VarDumper\Cloner\DumperInterface.php: what
//! [`Data::dump`](super::data::Data::dump) calls for each item.
//!
//! Upstream: symfony/var-dumper Cloner/DumperInterface.php

use php2rs_compatibility_tools::value::{PhpString, Value};

use super::cursor::Cursor;

/// `DumperInterface`: dumps the items of a cloned structure.
pub trait DumperInterface {
    /// `dumpScalar()`: a scalar value (`string|int|float|bool|null`).
    fn dump_scalar(&mut self, cursor: &mut Cursor, r#type: &str, value: &Value);

    /// `dumpString()`: a string; `bin` for a non-UTF-8 one, `cut` the number
    /// of characters cut.
    fn dump_string(&mut self, cursor: &mut Cursor, str: &PhpString, bin: bool, cut: i64);

    /// `enterHash()`: an array, an object or a resource starts (`class` is
    /// `string|int|null`).
    fn enter_hash(&mut self, cursor: &mut Cursor, r#type: i64, class: &Value, has_child: bool);

    /// `leaveHash()`: it ends.
    fn leave_hash(
        &mut self,
        cursor: &mut Cursor,
        r#type: i64,
        class: &Value,
        has_child: bool,
        cut: i64,
    );
}
