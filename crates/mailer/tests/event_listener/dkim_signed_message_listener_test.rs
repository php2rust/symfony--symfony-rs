//! Upstream: symfony/mailer Tests/EventListener/DkimSignedMessageListenerTest.php

use std::sync::Arc;

use php2rs_rustfony_mailer::event::MessageEvent;
use php2rs_rustfony_mailer::event_listener::DkimSignedMessageListener;
use symfony_mime::crypto::{DkimOptions, DkimSigner};

use crate::event_listener::signing_support::message;
use crate::support::envelope;

const KEY: &str = "-----BEGIN RSA PRIVATE KEY-----
MIICXAIBAAKBgQDbESTusnjpHAlqnU/zIcNcI1dskQBEG8N4mQo408n33M5FGLxo
WoCQyqnnyujc2gkpG8aiPJFFnToWkbE8H+ursRRLBgdrCQOJh+akPEt4aNqiD/JK
HxLr+1ar9zVUvvPuT4nbrJK44ixEyFbpV+xgiSWWIb8xtsRtoXEoH9yYrQIDAQAB
AoGAGHi00HldamT4ZFGIcdeOtEc6Z+VWy0TytBEchDacdDTVUgCuY1Xg0Mvi6QLQ
uoMczNvOd6ceb1FeANFrpBTIxaM68K/lIUn2fYrtcBpGtbXbSf5hTZhApFiEnQ1u
H2TV+ItW6OYFLtZNY+Vym5/7HrXx/ADHSlMqA3KS8UEN/v0CQQD5RGhrwy92M0wh
2UdSuL5IepjMvpeHcpbJlxtY8jhygnSDmvJtSdgFbP/VSzkYqnlFwXztRRt5F4XT
aUQepFk/AkEA4PvpowzEZk6YnYMQV7qFYARJIB5nLpwCxPbvIooi8adiCuUBwxxe
hRwRM9vHp641safMUaE/T/OovLVEezbHEwJBAOVn0t5SjWywO0HvsRdtlRopUlUk
l1p92E6Bdha/HbotW8P/J1vzmQ8tSKpph4uu4NuU/j9z2ZvxTSXLfHji8osCQCUD
jNaUXSNvvs/7Jg8o0pSPX/B20AbtB8+byI/oJgOXxBuCvZ1551sC2RmtCNXfZVoK
/yRW4PGoZpRVRiT3SB0CQCkSOXB6YoLDagS3X10RInlGkB5pfBd1cG1pQS7YEFjX
Y4x0EYVpNU9oHyeMlLgyevy07udFZXvHItT6WgbspQQ=
-----END RSA PRIVATE KEY-----";

#[test]
fn testDkimMessageSigningProcess() {
    let signer =
        DkimSigner::new(KEY, "symfony.com", "s1", &DkimOptions::default(), "").expect("signer");
    let listener = DkimSignedMessageListener::new(Arc::new(signer));
    let message = message(false);
    let mut event = MessageEvent::new(
        message.clone(),
        envelope("sender@example.com", "r1@example.com"),
        "default",
        false,
    );

    listener.on_message(&mut event).expect("signed");
    assert!(!message.same(event.get_message()));
    assert_eq!(
        Some(true),
        event
            .get_message()
            .with_headers(|h| h.has("DKIM-Signature"))
    );
    assert_eq!(
        Some(false),
        message.with_headers(|h| h.has("DKIM-Signature"))
    );
}
