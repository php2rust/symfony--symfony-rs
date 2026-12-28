//! Port of Util/OptionsResolverWrapperTest.php.
//!
//! Upstream: symfony/form Tests/Util/OptionsResolverWrapperTest.php

use php2rs_compatibility_tools::value::{Key, Value};
use php2rs_rustfony_form::util::options_resolver_wrapper::OptionsResolverWrapper;
use symfony_options_resolver::exception::Error;
use symfony_options_resolver::{DEFAULT_DEPRECATION_MESSAGE, OptionClosure};

#[test]
fn testUndefinedOptionsAreRecorded() -> Result<(), Error> {
    let wrapper = OptionsResolverWrapper::new();
    let null = || OptionClosure::new(|_options, _value| Ok(Value::Null));
    wrapper
        .resolver()
        .set_normalizer("set_normalizer", null())?
        .add_normalizer("add_normalizer", null(), false)?
        .set_allowed_values("set_allowed_values", "bar")?
        .add_allowed_values("add_allowed_values", "bar")?
        .set_allowed_types("set_allowed_types", "string")?
        .add_allowed_types("add_allowed_types", "string")?
        .set_deprecated(
            "set_deprecated",
            "symfony/form",
            "6.4",
            DEFAULT_DEPRECATION_MESSAGE,
        )?
        .set_info("set_info", "bar")?;

    assert_eq!(
        [
            "set_normalizer",
            "add_normalizer",
            "set_allowed_values",
            "add_allowed_values",
            "set_allowed_types",
            "add_allowed_types",
            "set_deprecated",
            "set_info",
        ]
        .map(Key::from)
        .to_vec(),
        wrapper.get_undefined_options()
    );
    assert_eq!(Vec::<Key>::new(), wrapper.resolver().get_defined_options());
    Ok(())
}

#[test]
fn testGetInfoOfUndefinedOption() -> Result<(), Error> {
    let wrapper = OptionsResolverWrapper::new();

    assert_eq!(None, wrapper.resolver().get_info("foo")?);
    assert_eq!(Vec::<Key>::new(), wrapper.get_undefined_options());
    Ok(())
}
