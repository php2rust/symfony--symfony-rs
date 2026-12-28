//! ContextBuilderTraitTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/ContextBuilderTraitTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_serializer::context::{ContextBuilderInterface, ContextBuilderTrait};

/// The anonymous classes of the test: `ContextBuilderTrait` and nothing
/// else, or a `withFoo()` wither.
#[derive(Debug, Default)]
struct AnonymousContextBuilder {
    context: PhpArray,
}

impl ContextBuilderTrait for AnonymousContextBuilder {
    fn context(&self) -> &PhpArray {
        &self.context
    }

    fn from_context(context: PhpArray) -> Self {
        Self { context }
    }
}

impl AnonymousContextBuilder {
    /// `withFoo($value)`.
    fn with_foo(self, value: &str) -> Self {
        self.with("foo", value)
    }
}

#[test]
fn testWithContext() {
    let context = AnonymousContextBuilder::default()
        .with_context(&php_array!["foo" => "bar"])
        .to_array();
    assert_eq!(php_array!["foo" => "bar"], context);

    let other = AnonymousContextBuilder::default().with_context(&php_array!["foo" => "bar"]);
    let with_context_builder_object = AnonymousContextBuilder::default()
        .with_context(&other)
        .to_array();
    assert_eq!(php_array!["foo" => "bar"], with_context_builder_object);
}

#[test]
fn testWith() {
    let context = AnonymousContextBuilder::default()
        .with_foo("bar")
        .to_array();
    assert_eq!(php_array!["foo" => "bar"], context);
}
