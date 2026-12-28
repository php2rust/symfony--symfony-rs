//! Upstream: symfony/notifier Tests/Channel/AbstractChannelTest.php

use php2rs_rustfony_notifier::channel::AbstractChannel;

#[test]
fn testChannelCannotBeConstructedWithoutTransportAndBus() {
    let error = AbstractChannel::new(
        "Symfony\\Component\\Notifier\\Tests\\Channel\\DummyChannel",
        None,
        None,
    )
    .err()
    .expect("LogicException");
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\LogicException"));
}
