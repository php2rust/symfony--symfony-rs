//! MaxDepthTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Attribute/MaxDepthTest.php

use php2rs_rustfony_serializer::attribute::MaxDepth;
use php2rs_rustfony_serializer::exception::Class;

#[test]
fn testNotAnIntMaxDepthParameter() {
    for value in [-4, 0] {
        let error = MaxDepth::new(value).unwrap_err();
        assert_eq!(error.class, Class::InvalidArgument);
        assert_eq!(
            error.message,
            "Parameter given to \"Symfony\\Component\\Serializer\\Attribute\\MaxDepth\" must be a positive integer."
        );
    }
}

#[test]
fn testMaxDepthParameters() {
    let max_depth = MaxDepth::new(3).unwrap();
    assert_eq!(max_depth.max_depth, 3);
}
