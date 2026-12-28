//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\PropertyInfoTest.php.
//!
//! The kernel is the `Serializer` test case's (`data/functional/Serializer.json`
//! is its recording); the test's `Dummy` class, a setter with a `@param int[]`
//! `PHPDoc`, is declared here.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/PropertyInfoTest.php

use std::sync::Once;

use php2rs_compatibility_tools::value::reflection::{ClassInfo, MethodInfo, ParameterInfo};
use php2rs_compatibility_tools::value::{Value, php_array};
use symfony_property_info::Context;
use symfony_property_info::dependency_injection::extractor_objects::PropertyInfoExtractorObject;
use symfony_type_info::class_table::{self, ClassKind, ClassSource};
use symfony_type_info::{IsList, Type};

use super::functional_app::{Case, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\PropertyInfoTest";

/// The test file's `Dummy`.
const DUMMY: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Dummy";

/// Declares `class Dummy { /** @param int[] $codes */ public function
/// setCodes(array $codes) {} }`, once.
fn declare_dummy() {
    static DECLARED: Once = Once::new();
    DECLARED.call_once(|| {
        let info = ClassInfo::new(DUMMY).method(
            MethodInfo::new("setCodes").parameter(ParameterInfo::new("codes").typed("array")),
        );
        let source = ClassSource {
            method_doc_comments: vec![(
                "setCodes".to_owned(),
                "/**\n     * @param int[] $codes\n     */".to_owned(),
            )],
            ..ClassSource::default()
        };
        class_table::declare_with_source(info, ClassKind::Class, source);
    });
}

/// `static::getContainer()->get($id)`.
fn get(case: &Case, id: &str) -> Value {
    let Value::Object(container) = case.get_container().expect("getContainer") else {
        panic!("the test container is an object");
    };
    container
        .call_method("get", &[Value::from(id)])
        .expect("get")
        .unwrap_or_else(|e| panic!("get({id}): {e:?}"))
}

#[test]
fn testPhpDocPriority() {
    declare_dummy();
    with_test_case(CLASS, "testPhpDocPriority", |case| {
        case.boot_kernel(&php_array!["test_case" => "Serializer"])
            .expect("bootKernel");

        let property_info = PropertyInfoExtractorObject::of(&get(case, "property_info"))
            .expect("property_info is a PropertyInfoExtractorInterface");

        let expected = Type::array(Some(Type::int()), None, IsList::No).expect("a type");
        assert_eq!(
            property_info
                .get_type(DUMMY, "codes", &Context::default())
                .expect("getType"),
            Some(expected)
        );
    });
}
