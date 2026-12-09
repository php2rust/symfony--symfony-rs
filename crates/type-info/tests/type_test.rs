//! Port of TypeTest.php.
//!
//! Upstream: symfony/type-info Tests/TypeTest.php

use symfony_type_info::{IsList, Traversal, Type, TypeIdentifier};

use crate::common::TestResult;

#[test]
fn testIsIdentifiedBy() -> TestResult {
    let object = [TypeIdentifier::Object.into()];
    assert!(
        Type::intersection(vec![
            Type::object_of("Iterator"),
            Type::object_of("Stringable")
        ])?
        .is_identified_by(&object)
    );
    assert!(
        Type::union(vec![Type::int(), Type::string()])?
            .is_identified_by(&[TypeIdentifier::Int.into()])
    );
    assert!(
        Type::collection(Type::object_of("Iterator"), None, None, IsList::No)?
            .is_identified_by(&object)
    );
    assert!(
        Type::generic(Type::object_of("Iterator"), vec![Type::string()])?.is_identified_by(&object)
    );
    assert!(
        Type::nullable(Type::union(vec![
            Type::collection(Type::object_of("Iterator"), None, None, IsList::No)?,
            Type::string(),
        ])?)?
        .is_identified_by(&object)
    );
    Ok(())
}

#[test]
fn testIsNullable() -> TestResult {
    assert!(Type::null().is_nullable());
    assert!(Type::mixed().is_nullable());
    assert!(Type::nullable(Type::int())?.is_nullable());
    assert!(!Type::int().is_nullable());
    Ok(())
}

#[test]
fn testIsSatisfiedBy() -> TestResult {
    let int_or_string = Type::union(vec![Type::int(), Type::string()])?;
    assert!(int_or_string.is_satisfied_by(&|t| t.to_string() == "int"));
    assert!(int_or_string.is_satisfied_by(&|t| t.as_union().is_some()));
    let list = Type::list(Some(Type::int()))?;
    assert!(list.is_satisfied_by(&|t| {
        t.as_collection()
            .is_some_and(|c| c.get_collection_value_type().to_string() == "int")
    }));
    assert!(!list.is_satisfied_by(&|t| t.to_string() == "int"));
    Ok(())
}

#[test]
fn testTraverse() -> TestResult {
    assert_eq!(Type::int().traverse(Traversal::All), [Type::int()]);

    let int_or_string = Type::union(vec![Type::int(), Type::string()])?;
    assert_eq!(
        int_or_string.traverse(Traversal::All),
        [int_or_string.clone(), Type::int(), Type::string()]
    );
    assert_eq!(
        int_or_string.traverse(Traversal::Wrapped),
        std::slice::from_ref(&int_or_string)
    );

    let generic = Type::generic(Type::object_of("Traversable"), vec![Type::string()])?;
    assert_eq!(
        generic.traverse(Traversal::All),
        [generic.clone(), Type::object_of("Traversable")]
    );
    assert_eq!(
        generic.traverse(Traversal::Composite),
        std::slice::from_ref(&generic)
    );

    let nullable = Type::nullable(Type::int())?;
    assert_eq!(
        nullable.traverse(Traversal::All),
        [nullable.clone(), Type::int(), Type::null()]
    );
    assert_eq!(
        nullable.traverse(Traversal::Wrapped),
        [nullable.clone(), Type::int()]
    );
    assert_eq!(
        nullable.traverse(Traversal::Composite),
        [nullable.clone(), Type::int(), Type::null()]
    );
    assert_eq!(
        nullable.traverse(Traversal::None),
        std::slice::from_ref(&nullable)
    );
    Ok(())
}
