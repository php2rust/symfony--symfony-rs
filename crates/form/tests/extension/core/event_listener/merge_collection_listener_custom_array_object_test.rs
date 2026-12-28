//! Port of Extension/Core/EventListener/MergeCollectionListenerCustomArrayObjectTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/EventListener/MergeCollectionListenerCustomArrayObjectTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;

use super::merge_collection_listener_test_case as base;
use crate::fixtures::custom_array_object::CustomArrayObject;

/// The data of this test class.
struct Subject;

impl base::Subject for Subject {
    fn get_data(data: PhpArray) -> Value {
        CustomArrayObject::object(data)
    }

    fn data_class() -> Option<&'static str> {
        CustomArrayObject::register();
        Some(CustomArrayObject::CLASS)
    }
}

#[test]
fn testAddExtraEntriesIfAllowAdd() -> Result<(), Error> {
    base::test_add_extra_entries_if_allow_add::<Subject>()
}

#[test]
fn testAddExtraEntriesIfAllowAddDontOverwriteExistingIndices() -> Result<(), Error> {
    base::test_add_extra_entries_if_allow_add_dont_overwrite_existing_indices::<Subject>()
}

#[test]
fn testDoNothingIfNotAllowAdd() -> Result<(), Error> {
    base::test_do_nothing_if_not_allow_add::<Subject>()
}

#[test]
fn testRemoveMissingEntriesIfAllowDelete() -> Result<(), Error> {
    base::test_remove_missing_entries_if_allow_delete::<Subject>()
}

#[test]
fn testDoNothingIfNotAllowDelete() -> Result<(), Error> {
    base::test_do_nothing_if_not_allow_delete::<Subject>()
}

#[test]
fn testRequireArrayOrTraversable() -> Result<(), Error> {
    base::test_require_array_or_traversable::<Subject>()
}

#[test]
fn testDealWithNullData() -> Result<(), Error> {
    base::test_deal_with_null_data::<Subject>()
}

#[test]
fn testDealWithNullOriginalDataIfAllowAdd() -> Result<(), Error> {
    base::test_deal_with_null_original_data_if_allow_add::<Subject>()
}

#[test]
fn testDontDealWithNullOriginalDataIfNotAllowAdd() -> Result<(), Error> {
    base::test_dont_deal_with_null_original_data_if_not_allow_add::<Subject>()
}
