//! PartialDenormalizationExceptionTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Exception/PartialDenormalizationExceptionTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_serializer::Error;

/// The port keeps the errors as a list, which has no string keys.
#[test]
fn testExtraAttributesErrorsWithStringKeys() {
    let exception = Error::partial_denormalization(
        Value::Null,
        Vec::new(),
        &[
            Error::extra_attributes(vec!["foo".to_owned()]),
            Error::extra_attributes(vec!["bar".to_owned()]),
        ],
    );

    let error = exception.partial().unwrap().extra_attributes_error.as_ref();
    assert_eq!(
        Some(["foo".to_owned(), "bar".to_owned()].as_slice()),
        error.and_then(Error::get_extra_attributes)
    );
}
