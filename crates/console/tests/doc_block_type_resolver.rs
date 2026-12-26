//! `DocBlockTypeResolverTest`, with upstream's names and rows. A closure's
//! or a property's doc comment is declared with [`Parameter::documented`].
//!
//! Upstream: symfony/console Tests/Attribute/Reflection/DocBlockTypeResolverTest.php

use php2rs_rustfony_console::attribute::reflection::doc_block_type_resolver::resolve_array_item_class;
use php2rs_rustfony_console::attribute::reflection::reflection_member::{
    Parameter, ReflectionMember,
};
use rstest::rstest;

use super::resolver_support::closure;

#[rstest]
#[case::list(Some("Foo"), r"list<\Foo>")]
#[case::array_with_key(Some("Foo"), r"array<int, \Foo>")]
#[case::array_with_union_key(Some("Foo"), r"array<int|string, \Foo>")]
#[case::non_empty_list(Some("Foo"), r"non-empty-list<\Foo>")]
#[case::array_with_key_and_no_space(Some("Foo"), r"array<int,\Foo>")]
#[case::list_with_leading_space(Some("Foo"), r"list< \Foo>")]
#[case::list_of_nullable(Some("Foo"), r"list<?\Foo>")]
#[case::list_of_item_or_null(Some("Foo"), r"list<\Foo|null>")]
#[case::array_with_key_of_nullable(Some("Foo"), r"array<int, ?\Foo>")]
#[case::list_of_union(None, r"list<\Foo|\Bar>")]
#[case::array_with_key_of_union(None, r"array<int, \Foo|\Bar>")]
fn testResolveArrayItemClass(#[case] expected: Option<&str>, #[case] ty: &str) {
    let parameter = Parameter::new("x")
        .typed("array")
        .documented(&format!("/** @param {ty} $x */"));

    assert_eq!(
        expected,
        resolve_array_item_class(&ReflectionMember::new(&parameter, &closure())).as_deref()
    );
}

#[rstest]
#[case::list(Some("Foo"), "array", r"list<\Foo>")]
#[case::array_suffix(Some("Foo"), "array", r"\Foo[]")]
#[case::nullable_array_suffix(Some("Foo"), "?array", r"\Foo[]|null")]
#[case::union_of_arrays(None, "array", r"\Foo[]|\Bar[]")]
#[case::union_of_lists(None, "array", r"list<\Foo>|list<\Bar>")]
fn testResolvePropertyArrayItemClass(
    #[case] expected: Option<&str>,
    #[case] ty: &str,
    #[case] documented: &str,
) {
    let property = Parameter::new("property")
        .typed(ty)
        .documented(&format!("/** @var {documented} */"));
    let class =
        "Symfony\\Component\\Console\\Tests\\Attribute\\Reflection\\DocBlockTypeResolverFixture";

    assert_eq!(
        expected,
        resolve_array_item_class(&ReflectionMember::property(&property, class)).as_deref()
    );
}
