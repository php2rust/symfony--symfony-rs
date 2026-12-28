//! Port of TypeInfoFormTypeGuesserCacheWarmerTest.php.
//!
//! Upstream: symfony/form Tests/CacheWarmer/TypeInfoFormTypeGuesserCacheWarmerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::cache_warmer::TypeInfoFormTypeGuesserCacheWarmer;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{date_time_type, integer_type, number_type};
use php2rs_rustfony_form::form_type_guesser_interface::FormTypeGuesserInterface;
use php2rs_rustfony_form::guess::{LOW_CONFIDENCE, MEDIUM_CONFIDENCE, TypeGuess, ValueGuess};
use php2rs_rustfony_form::type_info_form_type_guesser::TypeInfoFormTypeGuesser;
use symfony_bundle_test::VarDir;
use symfony_cache::{ArrayAdapter, PhpArrayAdapter};

use crate::fixtures::classes::{self, TYPE_INFO_CASE as CASE, TYPE_INFO_CHILD_CASE as CHILD_CASE};
use crate::type_info_form_type_guesser_test::NeverResolver;

const MISSING: &str = "Symfony\\Component\\Form\\Tests\\Fixtures\\Missing";

/// `new TypeInfoFormTypeGuesserCacheWarmer($fields,
/// $this->dir.'/form_type_guesser.php')`, and the file.
fn warmer(
    dir: &VarDir,
    fields: &[(&str, &[&str])],
) -> (TypeInfoFormTypeGuesserCacheWarmer, String) {
    classes::load();
    let file = format!("{}/form_type_guesser.php", dir.path());
    let fields = fields
        .iter()
        .map(|(class, fields)| {
            (
                (*class).to_owned(),
                fields.iter().map(|field| (*field).to_owned()).collect(),
            )
        })
        .collect();
    (
        TypeInfoFormTypeGuesserCacheWarmer::new(fields, file.clone(), None),
        file,
    )
}

/// The guesser that never resolves a type, on the warmed file.
fn warmed_guesser(file: &str, fallback_pool: &ArrayAdapter) -> TypeInfoFormTypeGuesser {
    TypeInfoFormTypeGuesser::new(
        Some(Arc::new(NeverResolver)),
        Some(Arc::new(PhpArrayAdapter::create(
            file,
            fallback_pool.clone(),
        ))),
    )
}

fn guess(type_: &str, options: PhpArray) -> Result<TypeGuess, Error> {
    TypeGuess::new(type_, options, MEDIUM_CONFIDENCE)
}

#[test]
fn testGuessesAreReadFromTheWarmedFile() -> Result<(), Error> {
    let dir = VarDir::new();
    let (warmer, file) = warmer(
        &dir,
        &[
            (CASE, &["nullableInt", "dateTime", "string", "undefined"]),
            (CHILD_CASE, &["privateInt"]),
            (MISSING, &["property"]),
        ],
    );
    warmer.warm_up(&dir.path(), Some(&dir.path())).unwrap();

    let fallback_pool = ArrayAdapter::new();
    let guesser = warmed_guesser(&file, &fallback_pool);

    assert_eq!(
        Some(&guess(integer_type::CLASS, PhpArray::new())?),
        guesser.guess_type(CASE, "nullableInt")?.as_deref()
    );
    assert_eq!(
        Some(&ValueGuess::new(Value::Bool(false), LOW_CONFIDENCE)?),
        guesser.guess_required(CASE, "nullableInt")?.as_deref()
    );
    assert_eq!(
        Some(&guess(date_time_type::CLASS, arr!["input" => "datetime"])?),
        guesser.guess_type(CASE, "dateTime")?.as_deref()
    );
    assert_eq!(None, guesser.guess_required(CASE, "dateTime")?.as_deref());
    assert_eq!(None, guesser.guess_type(CASE, "string")?.as_deref());
    assert_eq!(None, guesser.guess_type(CASE, "undefined")?.as_deref());
    assert_eq!(
        Some(&guess(integer_type::CLASS, PhpArray::new())?),
        guesser.guess_type(CHILD_CASE, "privateInt")?.as_deref()
    );
    assert_eq!(None, guesser.guess_type(MISSING, "property")?.as_deref());
    assert_eq!(0, fallback_pool.get_values(false).len());
    Ok(())
}

#[test]
fn testFieldsThatAreNotWarmedAreCachedInTheFallbackPool() -> Result<(), Error> {
    let dir = VarDir::new();
    let (warmer, file) = warmer(&dir, &[(CASE, &["nullableInt"])]);
    warmer.warm_up(&dir.path(), Some(&dir.path())).unwrap();

    let fallback_pool = ArrayAdapter::new();
    TypeInfoFormTypeGuesser::new(
        None,
        Some(Arc::new(PhpArrayAdapter::create(
            file.as_str(),
            fallback_pool.clone(),
        ))),
    )
    .guess_type(CASE, "float")?;

    assert_eq!(1, fallback_pool.get_values(false).len());

    assert_eq!(
        Some(&guess(number_type::CLASS, PhpArray::new())?),
        warmed_guesser(&file, &fallback_pool)
            .guess_type(CASE, "float")?
            .as_deref()
    );
    Ok(())
}

#[test]
fn testNothingIsWarmedWithoutBuildDir() {
    let dir = VarDir::new();
    let (warmer, file) = warmer(&dir, &[(CASE, &["nullableInt"])]);

    assert_eq!(0, warmer.warm_up(&dir.path(), None).unwrap().len());
    assert!(!std::path::Path::new(&file).exists());
}
