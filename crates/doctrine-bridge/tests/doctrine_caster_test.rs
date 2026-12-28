//! Port of Symfony\Component\VarDumper\Tests\Caster\DoctrineCasterTest.php.
//! The test is symfony/var-dumper's; it lives here because it needs the
//! ORM's `PersistentCollection` (var-dumper does not depend on the ORM).
//!
//! `$this->createStub(EntityManagerInterface::class)` is a decorator over
//! a SQLite entity manager whose PHP object is a PHPUnit stub class (an
//! instance of `PHPUnit\Framework\MockObject\Stub`, with PHPUnit's
//! `__phpunit_state` property).
//!
//! Upstream: symfony/var-dumper Tests/Caster/DoctrineCasterTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rust_doctrine_collections::ArrayCollection;
use php2rust_doctrine_orm::decorator::entity_manager_decorator::{
    Decorated, EntityManagerDecorator,
};
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::mapping::class_metadata::ClassMetadata;
use php2rust_doctrine_orm::persistent_collection::PersistentCollection;
use php2rust_doctrine_orm::php_view::{ClassView, ENTITY_MANAGER_INTERFACES};
use symfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;

use crate::doctrine_test_helper::create_test_entity_manager;

/// The class name PHPUnit gives the stub.
const STUB_CLASS: &str = "EntityManagerInterface_Stub_8c3f1a2b";

/// `$this->createStub(EntityManagerInterface::class)`.
struct EntityManagerStub(Arc<dyn EntityManagerInterface>);

impl EntityManagerDecorator for EntityManagerStub {
    fn wrapped(&self) -> &Arc<dyn EntityManagerInterface> {
        &self.0
    }

    fn php_object(&self) -> Object {
        let mut state = PhpArray::new();
        state.insert(
            format!("\0{STUB_CLASS}\0__phpunit_state").as_str(),
            Value::Object(
                ClassView::new("PHPUnit\\Framework\\MockObject\\TestDoubleState", &[]).object(),
            ),
        );
        let mut instance_of = vec![
            "PHPUnit\\Framework\\MockObject\\Stub",
            "PHPUnit\\Framework\\MockObject\\StubInternal",
        ];
        instance_of.extend_from_slice(ENTITY_MANAGER_INTERFACES);
        ClassView::new(STUB_CLASS, &instance_of)
            .with_properties(state)
            .object()
    }
}

#[test]
fn testCastPersistentCollection() {
    let class_metadata = Arc::new(ClassMetadata::new(
        "Symfony\\Component\\VarDumper\\Tests\\Caster\\DoctrineCasterTest",
        None,
        None,
    ));

    let wrapped: Arc<dyn EntityManagerInterface> = create_test_entity_manager(None);
    let entity_manager: Arc<dyn EntityManagerInterface> =
        Arc::new(Decorated(EntityManagerStub(wrapped)));
    let entity_manager_class = STUB_CLASS;
    let mut elements = PhpArray::new();
    elements.insert(0, Value::from("test"));
    let collection = PersistentCollection::new(
        Some(&entity_manager),
        Some(class_metadata),
        ArrayCollection::new(elements),
    );

    // Collections >= 2
    let expected = format!(
        "Doctrine\\ORM\\PersistentCollection {{
%A
  -backRefFieldName: null
  -isDirty: false
  -em: {entity_manager_class} {{ …%d}}
  -typeClass: Doctrine\\ORM\\Mapping\\ClassMetadata {{ …}}
%A"
    );

    VarDumperTestTrait::new().assert_dump_matches_format(
        &Value::from(expected),
        &collection.value(),
        0,
        "",
    );
}
