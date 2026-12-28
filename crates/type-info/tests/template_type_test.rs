//! Port of TemplateTypeTest.php.
//!
//! Upstream: symfony/type-info Tests/Type/TemplateTypeTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_type_info::ty::{BuiltinType, TemplateType};
use php2rs_rustfony_type_info::{Type, TypeIdentifier};

use crate::common::{TestResult, arr, i, k, list, s};

#[test]
fn testAccepts() -> TestResult {
    let t = Type::Template(TemplateType::new(
        "T",
        Type::Builtin(BuiltinType::new(TypeIdentifier::Bool)),
    ));
    assert!(!t.accepts(&s("string"))?);
    assert!(t.accepts(&Value::Bool(true))?);
    Ok(())
}

#[test]
fn testAcceptsChecksTheValueAgainstTheBound() -> TestResult {
    let ints = Type::Template(TemplateType::new("T", Type::list(Some(Type::int()))?));
    let strings = || list(vec![s("a")]);
    assert!(ints.accepts(&list(vec![Value::Int(1), Value::Int(2)]))?);
    assert!(!ints.accepts(&strings())?);
    assert!(!ints.accepts(&arr(&[(i(1), Value::Int(1))]))?);
    assert!(!Type::nullable(ints.clone())?.accepts(&strings())?);
    assert!(!Type::list(Some(ints))?.accepts(&list(vec![strings()]))?);

    let shape = Type::array_shape(vec![(k("a"), Type::int().into())], true, None, None)?;
    let shape = Type::Template(TemplateType::new("T", shape));
    assert!(!shape.accepts(&arr(&[(k("a"), s("b"))]))?);
    assert!(Type::template("T", None).accepts(&Value::Null)?);
    Ok(())
}
