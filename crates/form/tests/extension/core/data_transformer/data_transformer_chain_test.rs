//! Port of DataTransformerChainTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/DataTransformerChainTest.php

use std::sync::Arc;

use php_value::Value;
use symfony_form::DataTransformerInterface;
use symfony_form::exception::Error;
use symfony_form::extension::core::data_transformer::DataTransformerChain;

use crate::fixtures::fixed_data_transformer::FixedDataTransformer;

#[test]
fn testTransform() -> Result<(), Error> {
    let chain = DataTransformerChain::new(vec![
        Arc::new(FixedDataTransformer::new([("foo", "bar")])),
        Arc::new(FixedDataTransformer::new([("bar", "baz")])),
    ]);
    assert_eq!(Value::from("baz"), chain.transform(&Value::from("foo"))?);
    Ok(())
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    let chain = DataTransformerChain::new(vec![
        Arc::new(FixedDataTransformer::new([("baz", "bar")])),
        Arc::new(FixedDataTransformer::new([("bar", "foo")])),
    ]);
    assert_eq!(
        Value::from("baz"),
        chain.reverse_transform(&Value::from("foo"))?
    );
    Ok(())
}
