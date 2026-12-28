//! Upstream: symfony/notifier Tests/Exception/UnsupportedSchemeExceptionTest.php

use php2rs_rustfony_notifier::exception::with_bridge_classes;
use php2rs_rustfony_notifier::transport::Dsn;
use php2rs_rustfony_notifier::{Error, Transport};
use rstest::rstest;

/// `Bridge\X\XTransportFactory::class`.
fn bridge(name: &str) -> String {
    format!("Symfony\\Component\\Notifier\\Bridge\\{name}\\{name}TransportFactory")
}

fn dsn(dsn: &str) -> Dsn {
    Dsn::new(dsn).expect("a valid DSN")
}

// setUpBeforeClass(): every bridge factory is mocked as missing; no bridge
// is ported, so `class_exists()` answers false unless a test says otherwise.

#[rstest]
#[case::fakechat_email_from_dsn("fakechat+email", "FakeChat", false)]
#[case::fakechat_email_from_dsns("fakechat+email", "FakeChat", true)]
#[case::fakechat_logger_from_dsn("fakechat+logger", "FakeChat", false)]
#[case::fakechat_logger_from_dsns("fakechat+logger", "FakeChat", true)]
#[case::fakesms_email_from_dsn("fakesms+email", "FakeSms", false)]
#[case::fakesms_email_from_dsns("fakesms+email", "FakeSms", true)]
#[case::fakesms_logger_from_dsn("fakesms+logger", "FakeSms", false)]
#[case::fakesms_logger_from_dsns("fakesms+logger", "FakeSms", true)]
#[case::mercure_from_dsn("mercure", "Mercure", false)]
#[case::mercure_from_dsns("mercure", "Mercure", true)]
fn testSchemeRequiringDependencies(
    #[case] scheme: &str,
    #[case] bridge_name: &str,
    #[case] multiple: bool,
) {
    let factory_class = bridge(bridge_name);
    let message = with_bridge_classes(&[(&factory_class, false)], || {
        Error::unsupported_scheme(&dsn(&format!("{scheme}://default")), None, &[])
            .message()
            .to_owned()
    });
    assert!(message.contains("as the bridge is not installed."));
    assert!(message.contains("composer require"));

    let error = with_bridge_classes(&[(&factory_class, true)], || {
        if multiple {
            Transport::from_dsns(&[("0".to_owned(), format!("{scheme}://default"))], None).err()
        } else {
            Transport::from_dsn(&format!("{scheme}://default"), None).err()
        }
    })
    .expect("UnsupportedSchemeException");
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\UnsupportedSchemeException"));
    assert_eq!(
        format!(
            "The \"{scheme}\" scheme requires a configured \"{factory_class}\" factory. When using \"Transport::fromDsn()\" or \"Transport::fromDsns()\", pass it to \"new Transport([$factory])\" instead."
        ),
        error.message()
    );
}

#[test]
fn testUnsupportedSchemeForInstalledBridge() {
    with_bridge_classes(&[(&bridge("FakeChat"), true)], || {
        assert_eq!(
            "The \"fakechat+unknown\" scheme is not supported.",
            Error::unsupported_scheme(&dsn("fakechat+unknown://default"), None, &[]).message()
        );
        assert_eq!(
            "The \"fakechat+email\" scheme is not supported; supported schemes for notifier \"fakechat\" are: \"fakechat+logger\".",
            Error::unsupported_scheme(
                &dsn("fakechat+email://default"),
                Some("fakechat"),
                &["fakechat+logger"]
            )
            .message()
        );
    });
}

#[rstest]
#[case::allmysms("allmysms", "symfony/all-my-sms-notifier")]
#[case::sns("sns", "symfony/amazon-sns-notifier")]
#[case::bandwidth("bandwidth", "symfony/bandwidth-notifier")]
#[case::bluesky("bluesky", "symfony/bluesky-notifier")]
#[case::brevo("brevo", "symfony/brevo-notifier")]
#[case::chatwork("chatwork", "symfony/chatwork-notifier")]
#[case::clickatell("clickatell", "symfony/clickatell-notifier")]
#[case::clicksend("clicksend", "symfony/click-send-notifier")]
#[case::contact_everyone("contact-everyone", "symfony/contact-everyone-notifier")]
#[case::discord("discord", "symfony/discord-notifier")]
#[case::engagespot("engagespot", "symfony/engagespot-notifier")]
#[case::esendex("esendex", "symfony/esendex-notifier")]
#[case::expo("expo", "symfony/expo-notifier")]
#[case::facebook_page("facebook-page", "symfony/facebook-page-notifier")]
#[case::fakechat("fakechat", "symfony/fake-chat-notifier")]
#[case::fakesms("fakesms", "symfony/fake-sms-notifier")]
#[case::firebase("firebase", "symfony/firebase-notifier")]
#[case::forty_six_elks("forty-six-elks", "symfony/forty-six-elks-notifier")]
#[case::freemobile("freemobile", "symfony/free-mobile-notifier")]
#[case::gatewayapi("gatewayapi", "symfony/gateway-api-notifier")]
#[case::googlechat("googlechat", "symfony/google-chat-notifier")]
#[case::infobip("infobip", "symfony/infobip-notifier")]
#[case::instagram("instagram", "symfony/instagram-notifier")]
#[case::iqsms("iqsms", "symfony/iqsms-notifier")]
#[case::isendpro("isendpro", "symfony/isendpro-notifier")]
#[case::kaz_info_teh("kaz-info-teh", "symfony/kaz-info-teh-notifier")]
#[case::lightsms("lightsms", "symfony/light-sms-notifier")]
#[case::linebot("linebot", "symfony/line-bot-notifier")]
#[case::linenotify("linenotify", "symfony/line-notify-notifier")]
#[case::linkedin("linkedin", "symfony/linked-in-notifier")]
#[case::lox24("lox24", "symfony/lox24-notifier")]
#[case::mailjet("mailjet", "symfony/mailjet-notifier")]
#[case::mastodon("mastodon", "symfony/mastodon-notifier")]
#[case::matrix("matrix", "symfony/matrix-notifier")]
#[case::mattermost("mattermost", "symfony/mattermost-notifier")]
#[case::mercure("mercure", "symfony/mercure-notifier")]
#[case::messagebird("messagebird", "symfony/message-bird-notifier")]
#[case::messagemedia("messagemedia", "symfony/message-media-notifier")]
#[case::microsoftteams("microsoftteams", "symfony/microsoft-teams-notifier")]
#[case::mobyt("mobyt", "symfony/mobyt-notifier")]
#[case::novu("novu", "symfony/novu-notifier")]
#[case::ntfy("ntfy", "symfony/ntfy-notifier")]
#[case::octopush("octopush", "symfony/octopush-notifier")]
#[case::onesignal("onesignal", "symfony/one-signal-notifier")]
#[case::orange_sms("orange-sms", "symfony/orange-sms-notifier")]
#[case::ovhcloud("ovhcloud", "symfony/ovh-cloud-notifier")]
#[case::pagerduty("pagerduty", "symfony/pager-duty-notifier")]
#[case::plivo("plivo", "symfony/plivo-notifier")]
#[case::prelude("prelude", "symfony/prelude-notifier")]
#[case::primotexto("primotexto", "symfony/primotexto-notifier")]
#[case::pushover("pushover", "symfony/pushover-notifier")]
#[case::redlink("redlink", "symfony/redlink-notifier")]
#[case::ringcentral("ringcentral", "symfony/ring-central-notifier")]
#[case::rocketchat("rocketchat", "symfony/rocket-chat-notifier")]
#[case::sendberry("sendberry", "symfony/sendberry-notifier")]
#[case::sevenio("sevenio", "symfony/sevenio-notifier")]
#[case::sipgate("sipgate", "symfony/sipgate-notifier")]
#[case::simpletextin("simpletextin", "symfony/simple-textin-notifier")]
#[case::sinch("sinch", "symfony/sinch-notifier")]
#[case::slack("slack", "symfony/slack-notifier")]
#[case::smsapi("smsapi", "symfony/smsapi-notifier")]
#[case::smsbiuras("smsbiuras", "symfony/sms-biuras-notifier")]
#[case::smsc("smsc", "symfony/smsc-notifier")]
#[case::sms_factor("sms-factor", "symfony/sms-factor-notifier")]
#[case::sms_proxima("sms-proxima", "symfony/sms-proxima-notifier")]
#[case::smsmode("smsmode", "symfony/smsmode-notifier")]
#[case::spothit("spothit", "symfony/spot-hit-notifier")]
#[case::telegram("telegram", "symfony/telegram-notifier")]
#[case::telnyx("telnyx", "symfony/telnyx-notifier")]
#[case::termii("termii", "symfony/termii-notifier")]
#[case::threads("threads", "symfony/threads-notifier")]
#[case::turbosms("turbosms", "symfony/turbo-sms-notifier")]
#[case::twilio("twilio", "symfony/twilio-notifier")]
#[case::twitter("twitter", "symfony/twitter-notifier")]
#[case::unifonic("unifonic", "symfony/unifonic-notifier")]
#[case::vonage("vonage", "symfony/vonage-notifier")]
#[case::whatsapp("whatsapp", "symfony/whats-app-notifier")]
#[case::yunpian("yunpian", "symfony/yunpian-notifier")]
#[case::zendesk("zendesk", "symfony/zendesk-notifier")]
#[case::zulip("zulip", "symfony/zulip-notifier")]
#[case::goip("goip", "symfony/go-ip-notifier")]
fn testMessageWhereSchemeIsPartOfSchemeToPackageMap(#[case] scheme: &str, #[case] package: &str) {
    let dsn = dsn(&format!("{scheme}://localhost"));

    assert_eq!(
        format!(
            "Unable to send notification via \"{scheme}\" as the bridge is not installed. Try running \"composer require {package}\"."
        ),
        Error::unsupported_scheme(&dsn, None, &[]).message()
    );
}

#[rstest]
#[case::no_name("The \"somethingElse\" scheme is not supported.", None, &[])]
#[case::name_without_supported("The \"somethingElse\" scheme is not supported.", Some("foo"), &[])]
#[case::name_with_supported(
    "The \"somethingElse\" scheme is not supported; supported schemes for notifier \"one\" are: \"one\", \"two\".",
    Some("one"),
    &["one", "two"]
)]
fn testMessageWhereSchemeIsNotPartOfSchemeToPackageMap(
    #[case] expected: &str,
    #[case] name: Option<&str>,
    #[case] supported: &[&str],
) {
    assert_eq!(
        expected,
        Error::unsupported_scheme(&dsn("somethingElse://localhost"), name, supported).message()
    );
}
