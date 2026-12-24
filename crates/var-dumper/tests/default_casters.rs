//! Port of Symfony\Component\VarDumper\Tests\Cloner\VarClonerTest.php:
//! `testAddCaster`.
//!
//! `AbstractCloner::addDefaultCasters()` changes the casters of every
//! cloner of the process, here as in PHP, so the test runs in a binary of
//! its own: the other tests run in parallel threads of theirs.
//!
//! Upstream: symfony/var-dumper Tests/Cloner/VarClonerTest.php

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

use std::sync::LazyLock;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use php2rs_rustfony_var_dumper::caster::date_caster;
use php2rs_rustfony_var_dumper::cloner::abstract_cloner::{add_default_casters, caster};
use php2rs_rustfony_var_dumper::cloner::var_cloner::VarCloner;
use php2rs_rustfony_var_dumper::test::var_dumper_test_trait::string_matches_format;
use php2rs_rustfony_var_dumper::{CliDumper, ClonerInterface, DataDumperInterface};

/// `new class { public string $p1 = 'p1'; }` (and `$p2`).
#[derive(Debug)]
struct Anonymous {
    info: &'static LazyLock<ClassInfo>,
    property: &'static str,
}

impl PhpObject for Anonymous {
    fn class(&self) -> &str {
        &self.info.name
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(self.info)
    }

    fn properties(&self) -> PhpArray {
        let mut a = PhpArray::new();
        a.insert(self.property, Value::from(self.property));
        a
    }
}

const O1: &str = "class@anonymous\0/upstream/Tests/Cloner/VarClonerTest.php:22$0";
const O2: &str = "class@anonymous\0/upstream/Tests/Cloner/VarClonerTest.php:25$1";

static O1_INFO: LazyLock<ClassInfo> =
    LazyLock::new(|| ClassInfo::new(O1).property(PropertyInfo::new("p1").typed("string")));
static O2_INFO: LazyLock<ClassInfo> =
    LazyLock::new(|| ClassInfo::new(O2).property(PropertyInfo::new("p2").typed("string")));

#[test]
fn testAddCaster() {
    let o1 = Value::new_object(Anonymous {
        info: &O1_INFO,
        property: "p1",
    });
    let o2 = Value::new_object(Anonymous {
        info: &O2_INFO,
        property: "p2",
    });

    add_default_casters([
        (
            O1.to_owned(),
            caster(|_, mut array, _, _, _| {
                array.insert("p1", Value::Int(123));
                Ok(array)
            }),
        ),
        // Test we can override the default casters
        (
            "DateTimeInterface".to_owned(),
            caster(|obj, array, stub, is_nested, filter| {
                let mut array = date_caster::cast_date_time(obj, array, stub, is_nested, filter)?;
                array.insert("foo", Value::from("bar"));
                Ok(array)
            }),
        ),
    ]);
    let mut cloner = VarCloner::default();
    cloner.add_casters([(
        O2.to_owned(),
        caster(|_, mut array, _, _, _| {
            array.insert("p2", Value::Int(456));
            Ok(array)
        }),
    )]);

    let mut dumper = CliDumper::new(None, None, 0);
    dumper.set_colors(false);
    // `new \DateTime('Mon Jan 4 15:26:20 2010 +0100')`: php2rust-date does
    // not read that format; this text gives the same instant and offset
    let date_time =
        DateTime::object(DateTimeImmutable::new("2010-01-04 15:26:20 +01:00", None).unwrap());
    let data = cloner.clone_var(&Value::Array(PhpArray::list([o1, o2, date_time])));
    let out = dumper.dump(&data, true).unwrap().unwrap();
    // preg_replace('/[ \t]+$/m', '', $out)
    let out = String::from_utf8_lossy(out.as_bytes())
        .split('\n')
        .map(|line| line.trim_end_matches([' ', '\t']))
        .collect::<Vec<_>>()
        .join("\n");

    let expected = "array:3 [
  0 => class@anonymous {#%d
    +p1: 123
  }
  1 => class@anonymous {#%d
    +p2: 456
  }
  2 => DateTime @1262615180 {#%d
    date: 2010-01-04 15:26:20.0 +01:00
    +foo: \"bar\"
  }
]";
    assert!(
        string_matches_format(expected.as_bytes(), out.as_bytes()),
        "--- expected\n{expected}\n--- actual\n{out}"
    );
}
