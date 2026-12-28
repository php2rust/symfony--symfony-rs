//! Port of the separate Catalogue/MessageCatalogueTest.php regression.
//! Symfony tests copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Tests/Catalogue/MessageCatalogueTest.php
use common::{catalogue, messages};
use php2rs_compatibility_tools::value::Value;

use crate::common;
#[test]
fn testIcuMetadataKept() {
    let mc = catalogue(&[("messages", messages(&[("a", "new_a")]))]);
    let metadata = Value::Array(messages(&[("metadata", "value")]));
    mc.set_metadata(b"a", metadata.clone(), b"messages+intl-icu");
    assert_eq!(metadata, mc.get_metadata(b"a", b"messages"));
    assert_eq!(metadata, mc.get_metadata(b"a", b"messages+intl-icu"));
}
