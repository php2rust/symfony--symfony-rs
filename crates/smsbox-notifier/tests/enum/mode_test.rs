//! Upstream: symfony/smsbox-notifier Tests/Enum/ModeTest.php

use php2rs_rustfony_smsbox_notifier::enums::Mode;
use rstest::rstest;

#[rstest]
#[case::d0(Mode::Standard, "Standard")]
#[case::d1(Mode::Expert, "Expert")]
// not a typo, see https://en.smsbox.net/docs/doc-API-SMSBOX-1.1-EN.pdf
#[case::d2(Mode::Response, "Reponse")]
fn testModeValues(#[case] mode: Mode, #[case] value: &str) {
    assert_eq!(value, mode.value());
}
