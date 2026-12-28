//! Port of Symfony\Component\DependencyInjection\Attribute\AutoconfigureResourceTag.php:
//! an `#[Autoconfigure]` that only adds one resource tag.
//!
//! Upstream: symfony/dependency-injection Attribute/AutoconfigureResourceTag.php

use php2rs_compatibility_tools::value::Value;

use super::autoconfigure::{self, single_tag};
/// The parameters of `AutoconfigureResourceTag::__construct()`: the same
/// as `AutoconfigureTag`'s.
pub use super::autoconfigure_tag::Arguments;
use super::{AUTOCONFIGURE_RESOURCE_TAG, object};

/// `new AutoconfigureResourceTag(...)`: `parent::__construct(resourceTags:
/// [[$name ?? 0 => $attributes]])`.
pub fn new(arguments: &Arguments) -> Value {
    let parent = autoconfigure::Arguments {
        resource_tags: Some(single_tag(
            arguments.name.as_ref(),
            arguments.attributes.clone(),
        )),
        ..autoconfigure::Arguments::default()
    };
    object(
        AUTOCONFIGURE_RESOURCE_TAG,
        autoconfigure::properties(&parent),
    )
}
