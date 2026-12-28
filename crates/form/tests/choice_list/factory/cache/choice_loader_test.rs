//! Port of ChoiceList/Factory/Cache/ChoiceLoaderTest.php.
//!
//! Upstream: symfony/form Tests/ChoiceList/Factory/Cache/ChoiceLoaderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::Callable;
use php2rs_rustfony_form::choice_list::ArrayChoiceList;
use php2rs_rustfony_form::choice_list::factory::cache::choice_loader::ChoiceLoader;
use php2rs_rustfony_form::choice_list::loader::{CallbackChoiceLoader, ChoiceLoaderInterface};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::FormType;

use crate::choice_list::assertion::assert_equals_array_choice_list;
use crate::common::assert_same;
use crate::fixtures::array_choice_loader::array_choice_loader;

#[test]
fn testSameFormTypeUseCachedLoader() -> Result<(), Error> {
    let choices = arr!["f" => "foo", "b" => "bar", "z" => "baz"];
    let choice_list = ArrayChoiceList::new(&choices, None)?;

    let type_ = Arc::new(FormType::default());
    let returned = Value::from(choices.clone());
    let decorated = Arc::new(CallbackChoiceLoader::new(Callable::new(move |_| {
        Ok(returned.clone())
    })));
    let loader1 = ChoiceLoader::new(&*type_, decorated, &Value::Null);
    let loader2 = ChoiceLoader::new(
        &*type_,
        array_choice_loader(php2rs_compatibility_tools::value::PhpArray::new()),
        &Value::Null,
    );

    assert_equals_array_choice_list(&choice_list, loader1.load_choice_list(None)?.as_ref())?;
    assert_equals_array_choice_list(&choice_list, loader2.load_choice_list(None)?.as_ref())?;

    assert_same(&choices, &loader1.load_choices_for_values(&choices, None)?);
    assert_same(&choices, &loader2.load_choices_for_values(&choices, None)?);

    assert_same(&choices, &loader1.load_values_for_choices(&choices, None)?);
    assert_same(&choices, &loader2.load_values_for_choices(&choices, None)?);
    Ok(())
}
