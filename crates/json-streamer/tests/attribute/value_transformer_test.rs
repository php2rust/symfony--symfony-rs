//! Port of symfony/json-streamer Tests/Attribute/ValueTransformerTest.php.
//!
//! Upstream: symfony/json-streamer Tests/Attribute/ValueTransformerTest.php

use php2rs_rustfony_json_streamer::attribute::ValueTransformer;

#[test]
fn testCannotCreateWithoutAnything() {
    let error = ValueTransformer::new(None, None).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\JsonStreamer\\Exception\\LogicException"));
    assert_eq!(
        "#[ValueTransformer] attribute must declare either $streamToNative or $nativeToStream.",
        error.message()
    );
}
