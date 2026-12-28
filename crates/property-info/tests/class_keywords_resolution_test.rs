//! Port of ClassKeywordsResolutionTest.php.
//!
//! Upstream: symfony/property-info Tests/Extractor/ClassKeywordsResolutionTest.php

use php2rs_rustfony_property_info::extractor::{PhpDocExtractor, PhpStanExtractor};
use php2rs_rustfony_property_info::{
    ConstructorArgumentTypeExtractor, Context, PropertyTypeExtractor,
};
use rstest::rstest;
use symfony_type_info::{Exception, IsList, Type};

use crate::common::{declare_fixtures, fixture};

fn expected_type(this: &str, called: &str, parent: &str) -> Result<Type, Exception> {
    let this = || Type::object_of(this);
    let called = || Type::object_of(called);
    let parent = || Type::object_of(parent);
    Type::union(vec![
        this(),
        called(),
        parent(),
        Type::list(Some(Type::union(vec![this(), called(), parent()])?))?,
        Type::array(
            Some(Type::nullable(called())?),
            Some(Type::string()),
            IsList::No,
        )?,
        Type::collection(
            Type::object_of("ArrayObject"),
            Some(parent()),
            Some(Type::int()),
            IsList::No,
        )?,
    ])
}

#[rstest]
#[case::php_doc(PhpDocExtractor::default())]
#[case::php_stan(PhpStanExtractor::default())]
fn testSelfStaticAndParentAreResolvedTheSameWayByAllExtractors(
    #[case] extractor: impl PropertyTypeExtractor + ConstructorArgumentTypeExtractor,
    #[values(
        "Extractor\\KeywordsParent",
        "Extractor\\KeywordsChild",
        "Extractor\\OtherNamespace\\KeywordsChild"
    )]
    class: &str,
) -> Result<(), Exception> {
    declare_fixtures();
    let class = fixture(class);
    let expected = Some(expected_type(
        &fixture("Extractor\\KeywordsParent"),
        &class,
        &fixture("Extractor\\KeywordsGrandParent"),
    )?);
    for property in [
        "prop",
        "promoted",
        "accessor",
        "mutator",
        "traitProp",
        "traitAccessor",
        "traitMutator",
    ] {
        let actual = extractor.get_type(&class, property, &Context::default())?;
        assert_eq!(expected, actual, "{property}");
    }
    for property in ["promoted", "argument"] {
        let actual = extractor.get_type_from_constructor(&class, property)?;
        assert_eq!(expected, actual, "constructor {property}");
    }
    Ok(())
}
