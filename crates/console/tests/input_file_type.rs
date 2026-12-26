//! `InputFileTypeTest`, with upstream's names and rows. The methods and
//! properties of the two fixture classes are declared with their types,
//! doc comments and the imports of their files.
//!
//! Upstream: symfony/console Tests/Input/File/InputFileTypeTest.php Tests/Fixtures/InputFileTypeFixture.php Tests/Fixtures/InputFileTypeAliasFixture.php

use std::sync::Arc;

use php2rs_rustfony_console::attribute::reflection::doc_block_type_resolver::FileContext;
use php2rs_rustfony_console::attribute::reflection::reflection_member::{
    Parameter, ReflectionMember,
};
use php2rs_rustfony_console::input::file::input_file::INPUT_FILE_CLASS;
use php2rs_rustfony_console::input::file::input_file_type::{
    is_input_file, is_input_file_collection,
};
use rstest::rstest;

use super::resolver_support::invoke;

const FIXTURE: &str = "Symfony\\Component\\Console\\Tests\\Fixtures\\InputFileTypeFixture";

/// The member in the file of `InputFileTypeFixture`.
fn in_fixture(member: Parameter) -> Parameter {
    member.in_file(&Arc::new(FileContext::new(
        "Symfony\\Component\\Console\\Tests\\Fixtures",
        &[
            INPUT_FILE_CLASS,
            &format!("{INPUT_FILE_CLASS} as AliasedFile"),
        ],
    )))
}

/// The member in the file of `InputFileTypeAliasFixture`, where the short
/// name `InputFile` is another class.
fn in_alias_fixture(member: Parameter) -> Parameter {
    member.in_file(&Arc::new(FileContext::new(
        "Symfony\\Component\\Console\\Tests\\Fixtures",
        &["Symfony\\Component\\Console\\Command\\Command as InputFile"],
    )))
}

/// `$type $files` with `@param $doc $files`.
fn files(ty: &str, doc: &str) -> Parameter {
    Parameter::new("files")
        .typed(ty)
        .documented(&format!("/**\n * @param {doc} $files\n */"))
}

#[rstest]
#[case::variadic(in_fixture(Parameter::new("files").typed(INPUT_FILE_CLASS).variadic()), true)]
#[case::short_name(in_fixture(files("array", "InputFile[]")), true)]
#[case::list(in_fixture(files("array", "list<InputFile>")), true)]
#[case::array(in_fixture(files("array", "array<int, InputFile>")), true)]
#[case::non_empty_list(in_fixture(files("array", "non-empty-list<InputFile>")), true)]
#[case::or_null(in_fixture(files("?array", "InputFile[]|null")), true)]
#[case::aliased_import(in_fixture(files("array", "AliasedFile[]")), true)]
#[case::iterable_typed_member_is_not_a_collection(
    in_fixture(files("iterable", "iterable<InputFile>")),
    false
)]
#[case::fully_qualified_name(
    in_alias_fixture(files("array", &format!("\\{INPUT_FILE_CLASS}[]"))),
    true
)]
#[case::single_file_is_not_a_collection(
    in_fixture(Parameter::new("file").typed(INPUT_FILE_CLASS)),
    false
)]
#[case::plain_array_without_phpdoc(in_fixture(Parameter::new("tags").typed("array")), false)]
#[case::array_of_strings(in_fixture(files("array", "string[]")), false)]
#[case::short_name_resolving_to_another_class(
    in_alias_fixture(files("array", "InputFile[]")),
    false
)]
fn testIsInputFileCollection(#[case] parameter: Parameter, #[case] expected: bool) {
    assert_eq!(
        expected,
        is_input_file_collection(&ReflectionMember::new(&parameter, &invoke()))
    );
}

#[test]
fn testIsInputFile() {
    for (parameter, expected) in [
        (Parameter::new("file").typed(INPUT_FILE_CLASS), true),
        (
            Parameter::new("files").typed(INPUT_FILE_CLASS).variadic(),
            false,
        ),
        (files("array", "InputFile[]"), false),
    ] {
        let parameter = in_fixture(parameter);
        assert_eq!(
            expected,
            is_input_file(&ReflectionMember::new(&parameter, &invoke())),
            "{parameter:?}"
        );
    }
}

#[test]
fn testDetectsPropertyVarTag() {
    let property = in_fixture(
        Parameter::new("propertyArray")
            .typed("array")
            .documented("/**\n * @var InputFile[]\n */"),
    );

    assert!(is_input_file_collection(&ReflectionMember::property(
        &property, FIXTURE
    )));
}

#[test]
fn testDetectsPromotedProperty() {
    let property = in_fixture(
        Parameter::new("promoted")
            .typed("array")
            .documented("/** @var InputFile[] */"),
    );

    assert!(is_input_file_collection(&ReflectionMember::property(
        &property, FIXTURE
    )));
}
