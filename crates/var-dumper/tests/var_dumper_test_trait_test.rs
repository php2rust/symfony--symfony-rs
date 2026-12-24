//! Port of Symfony\Component\VarDumper\Tests\Test\VarDumperTestTraitTest.php.
//!
//! Upstream: symfony/var-dumper Tests/Test/VarDumperTestTraitTest.php

use std::fmt::Write as _;
use std::sync::Arc;

use php2rs_compatibility_tools::value::date_create::date_create;
use php2rs_compatibility_tools::value::datetime::DateTimeImmutable;
use php2rs_compatibility_tools::value::object::ArrayObject;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use php2rs_rustfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;
use php2rs_rustfony_var_dumper::{CliDumper, caster};

#[test]
fn testItComparesLargeData() {
    let how_many = 700;
    let mut data = PhpArray::new();
    for i in 0..=how_many {
        data.insert(
            i,
            Value::Array(PhpArray::list(
                ["a", "b", "c", "d"].into_iter().map(Value::from),
            )),
        );
    }

    let mut expected = format!("array:{} [\n", how_many + 1);
    for i in 0..=how_many {
        write!(
            expected,
            concat!(
                "  {} => array:4 [\n",
                "    0 => \"a\"\n",
                "    1 => \"b\"\n",
                "    2 => \"c\"\n",
                "    3 => \"d\"\n",
                "  ]\n",
            ),
            i
        )
        .unwrap();
    }
    expected.push_str("]\n");

    VarDumperTestTrait::new().assert_dump_equals(
        &Value::from(expected.as_str()),
        &Value::Array(data),
        0,
        "",
    );
}

#[test]
fn testAllowsNonScalarExpectation() {
    let object = || {
        let mut a = PhpArray::new();
        a.insert("bim", Value::from("bam"));
        Value::new_object(ArrayObject::new(a))
    };
    VarDumperTestTrait::new().assert_dump_equals(&object(), &object(), 0, "");
}

#[test]
fn testItCanBeConfigured() {
    let mut this = VarDumperTestTrait::new();
    let casters = vec![(
        "DateTimeInterface".to_owned(),
        caster(|date, _a, stub, _is_nested, _filter| {
            stub.class = Value::from("DateTimeImmutable");
            let mut a = PhpArray::new();
            if let Value::Object(o) = date
                && let Some(date) = <dyn PhpObject>::downcast_ref::<DateTimeImmutable>(o.as_ref())
            {
                a.insert("date", Value::from(date.format("d/m/Y").as_str()));
            }
            Ok(a)
        }),
    )];
    this.set_up_var_dumper(
        casters.clone(),
        Some(CliDumper::DUMP_LIGHT_ARRAY | CliDumper::DUMP_COMMA_SEPARATOR),
    );

    assert_eq!(
        Some(CliDumper::DUMP_LIGHT_ARRAY | CliDumper::DUMP_COMMA_SEPARATOR),
        this.flags()
    );
    assert_eq!(casters.len(), this.casters().len());
    for ((name, f), (other_name, other)) in casters.iter().zip(this.casters()) {
        assert_eq!(name, other_name);
        assert!(Arc::ptr_eq(f, other));
    }

    let date = date_create(b"2019-07-09T0:00:00+00:00", None)
        .unwrap()
        .unwrap();
    this.assert_dump_equals(
        &Value::from(concat!(
            "[\n",
            "  1,\n",
            "  2,\n",
            "  DateTimeImmutable {\n",
            "    +date: \"09/07/2019\"\n",
            "  }\n",
            "]",
        )),
        &Value::Array(PhpArray::list([
            Value::Int(1),
            Value::Int(2),
            Value::new_object(date),
        ])),
        0,
        "",
    );

    this.tear_down_var_dumper();

    assert_eq!(None, this.flags());
    assert!(this.casters().is_empty());
}
