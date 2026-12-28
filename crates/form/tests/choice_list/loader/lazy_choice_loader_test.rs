//! Port of LazyChoiceLoaderTest.php.
//!
//! Upstream: symfony/form Tests/ChoiceList/Loader/LazyChoiceLoaderTest.php

use php2rs_rustfony_form::choice_list::loader::{ChoiceLoaderInterface, LazyChoiceLoader};
use php2rs_rustfony_form::exception::Error;

use crate::common::assert_same;
use crate::fixtures::array_choice_loader::array_choice_loader;

/// `setUp()`.
fn loader() -> LazyChoiceLoader {
    LazyChoiceLoader::new(array_choice_loader(list!["A", "B", "C"]))
}

#[test]
fn testInitialEmptyChoiceListLoading() -> Result<(), Error> {
    assert_same(&arr![], &loader().load_choice_list(None)?.get_choices()?);
    Ok(())
}

#[test]
fn testOnDemandChoiceListAfterLoadingValuesForChoices() -> Result<(), Error> {
    let loader = loader();
    loader.load_values_for_choices(&list!["A"], None)?;
    assert_same(
        &arr!["A" => "A"],
        &loader.load_choice_list(None)?.get_choices()?,
    );
    Ok(())
}

#[test]
fn testOnDemandChoiceListAfterLoadingChoicesForValues() -> Result<(), Error> {
    let loader = loader();
    loader.load_choices_for_values(&list!["B"], None)?;
    assert_same(
        &arr!["B" => "B"],
        &loader.load_choice_list(None)?.get_choices()?,
    );
    Ok(())
}

#[test]
fn testOnDemandChoiceList() -> Result<(), Error> {
    let loader = loader();
    loader.load_values_for_choices(&list!["A"], None)?;
    loader.load_choices_for_values(&list!["B"], None)?;
    assert_same(
        &arr!["B" => "B"],
        &loader.load_choice_list(None)?.get_choices()?,
    );
    Ok(())
}
