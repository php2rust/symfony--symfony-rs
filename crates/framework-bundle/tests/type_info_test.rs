//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\TypeInfoTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `TypeInfo`
//! test case (`functional_app`). `ReflectionProperty` needs the class in
//! type-info's class table: the test declares `app/TypeInfo/Dummy.php` as
//! PHP reflects it. phpstan/phpdoc-parser is a dependency of the port, so
//! the test is never skipped. The types are also compared with PHP's
//! (`data/functional/TypeInfo.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/TypeInfoTest.php
#![allow(non_snake_case)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::php_array;
use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_type_info::Type;
use symfony_type_info::class_table::{self, ClassKind, ClassSource};
use symfony_type_info::reflection::Subject;
use symfony_type_info::services::resolver_of;
use symfony_type_info::type_resolver::TypeResolverInterface;

use super::functional_app::{data, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\TypeInfoTest";

/// `Dummy::class`.
const DUMMY: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\app\\TypeInfo\\Dummy";

/// `app/TypeInfo/Dummy.php`, as PHP reflects it.
fn dummy() -> ClassInfo {
    let info = ClassInfo::new(DUMMY)
        .property(PropertyInfo::new("name").typed("string"))
        .property(PropertyInfo::new("customAlias").typed("mixed"));
    if class_table::get(DUMMY).is_none() {
        class_table::declare_with_source(
            info.clone(),
            ClassKind::Class,
            ClassSource {
                file_name: Some("Tests/Functional/app/TypeInfo/Dummy.php".to_owned()),
                property_doc_comments: vec![(
                    "customAlias".to_owned(),
                    "/**\n     * @var CustomAlias\n     */".to_owned(),
                )],
                ..ClassSource::default()
            },
        );
    }
    info
}

#[test]
fn testComponent() {
    let recorded = &data("TypeInfo").expect("recorded")["kernels"]["config.yml"]["type_info_runs"];
    with_test_case(CLASS, "testComponent", |case| {
        case.boot_kernel(&php_array!["test_case" => "TypeInfo"])
            .expect("bootKernel");
        let resolver: Arc<dyn TypeResolverInterface> = case
            .with_test_container(|container| {
                container.get("type_info.resolver", InvalidBehavior::Exception)
            })
            .expect("getContainer")
            .as_ref()
            .and_then(resolver_of)
            .expect("type_info.resolver");
        let dummy = dummy();
        let property = |name: &str| dummy.get_property(name).expect("property");

        let name = resolver
            .resolve(&Subject::Property(property("name")), None)
            .expect("resolve");
        assert_eq!(Type::string(), name);
        assert_eq!(recorded["name"].as_str(), Some(name.to_string().as_str()));

        let int = resolver
            .resolve(&Subject::String("int"), None)
            .expect("resolve");
        assert_eq!(Type::int(), int);
        assert_eq!(recorded["int"].as_str(), Some(int.to_string().as_str()));

        // `Kernel::VERSION_ID >= 70400`.
        let custom_alias = resolver
            .resolve(&Subject::Property(property("customAlias")), None)
            .expect("resolve");
        assert_eq!(Type::int(), custom_alias);
        assert_eq!(
            recorded["customAlias"].as_str(),
            Some(custom_alias.to_string().as_str())
        );
        let alias = resolver
            .resolve(&Subject::String("CustomAlias"), None)
            .expect("resolve");
        assert_eq!(Type::int(), alias);
        assert_eq!(
            recorded["CustomAlias"].as_str(),
            Some(alias.to_string().as_str())
        );
    });
}
