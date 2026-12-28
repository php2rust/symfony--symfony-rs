//! Upstream: symfony/notifier Tests/Channel/ChannelPolicyTest.php

use php2rs_rustfony_notifier::channel::{ChannelPolicy, ChannelPolicyInterface};
use rstest::rstest;

fn policy(importance: &str, channels: &[&str]) -> ChannelPolicy {
    ChannelPolicy::new(vec![(
        importance.to_owned(),
        channels.iter().map(|c| (*c).to_owned()).collect(),
    )])
}

#[test]
fn testCannotRetrieveChannelsUsingUnavailableImportance() {
    let error = policy("urgent", &["chat"])
        .get_channels("low")
        .expect_err("InvalidArgumentException");
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
}

#[rstest]
#[case::one(&["chat"], "urgent", &["chat"])]
#[case::two(&["chat", "sms"], "urgent", &["chat", "sms"])]
#[case::with_transport(&["chat", "chat/slack", "sms"], "urgent", &["chat", "chat/slack", "sms"])]
fn testCanRetrieveChannels(
    #[case] channels: &[&str],
    #[case] importance: &str,
    #[case] expected: &[&str],
) {
    assert_eq!(
        expected,
        policy("urgent", channels)
            .get_channels(importance)
            .expect("channels")
    );
}
