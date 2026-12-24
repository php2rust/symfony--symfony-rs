//! `DescriptorHelperTest`.
//!
//! Upstream: symfony/console Tests/Helper/DescriptorHelperTest.php

use php2rs_rustfony_console::helper::descriptor_helper::DescriptorHelper;

#[test]
fn testGetFormats() {
    let helper = DescriptorHelper::new();
    let expected_formats = ["txt", "xml", "json", "md", "rst"];
    assert_eq!(expected_formats.as_slice(), helper.get_formats().as_slice());
}
