//! Port of TemplateTypeTest.php.
//!
//! Upstream: symfony/type-info Tests/Type/TemplateTypeTest.php

use php_value::Value;
use symfony_type_info::ty::{BuiltinType, TemplateType};
use symfony_type_info::{Type, TypeIdentifier};

use crate::common::{TestResult, s};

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
