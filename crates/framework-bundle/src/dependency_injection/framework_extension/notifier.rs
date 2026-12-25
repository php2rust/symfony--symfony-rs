//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php:
//! `registerNotifierConfiguration()`, `registerWebhookConfiguration()` and
//! `registerRemoteEventConfiguration()`.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::{Definition, Error, InvalidBehavior, Reference, Result};

use super::http::key_string;
use super::php::{array, get, isset, string, truthy};
use super::{Ctx, FrameworkExtension};

/// `$parentPackages` of the notifier bridges.
const PARENT_PACKAGES: &[&str] = &["symfony/framework-bundle", "symfony/notifier"];
const NOTIFIER: &str = "Symfony\\Component\\Notifier\\Notifier";
const CHATTER_INTERFACE: &str = "Symfony\\Component\\Notifier\\ChatterInterface";
const TEXTER_INTERFACE: &str = "Symfony\\Component\\Notifier\\TexterInterface";
const NOTIFIER_TRANSPORT_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\Notifier\\Transport\\TransportFactoryInterface";
const MERCURE_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Notifier\\Bridge\\Mercure\\MercureTransportFactory";
const MERCURE_BUNDLE: &str = "Symfony\\Bundle\\MercureBundle\\MercureBundle";
const HUB_REGISTRY: &str = "Symfony\\Component\\Mercure\\HubRegistry";
const FAKE_CHAT_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Notifier\\Bridge\\FakeChat\\FakeChatTransportFactory";
const FAKE_SMS_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Notifier\\Bridge\\FakeSms\\FakeSmsTransportFactory";
const BLUESKY_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Notifier\\Bridge\\Bluesky\\BlueskyTransportFactory";
const RECIPIENT: &str = "Symfony\\Component\\Notifier\\Recipient\\Recipient";
const WEBHOOK_CONTROLLER: &str = "Symfony\\Component\\Webhook\\Controller\\WebhookController";
const REMOTE_EVENT: &str = "Symfony\\Component\\RemoteEvent\\RemoteEvent";

/// `$classToServices`: the notifier bridges' transport factories, their
/// packages and services.
const TRANSPORT_FACTORIES: &[(&str, &str, &str)] = &[
    (
        "Symfony\\Component\\Notifier\\Bridge\\AllMySms\\AllMySmsTransportFactory",
        "symfony/all-my-sms-notifier",
        "notifier.transport_factory.all-my-sms",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\AmazonSns\\AmazonSnsTransportFactory",
        "symfony/amazon-sns-notifier",
        "notifier.transport_factory.amazon-sns",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Bandwidth\\BandwidthTransportFactory",
        "symfony/bandwidth-notifier",
        "notifier.transport_factory.bandwidth",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Bluesky\\BlueskyTransportFactory",
        "symfony/bluesky-notifier",
        "notifier.transport_factory.bluesky",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Brevo\\BrevoTransportFactory",
        "symfony/brevo-notifier",
        "notifier.transport_factory.brevo",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Chatwork\\ChatworkTransportFactory",
        "symfony/chatwork-notifier",
        "notifier.transport_factory.chatwork",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Clickatell\\ClickatellTransportFactory",
        "symfony/clickatell-notifier",
        "notifier.transport_factory.clickatell",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\ClickSend\\ClickSendTransportFactory",
        "symfony/click-send-notifier",
        "notifier.transport_factory.click-send",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\ContactEveryone\\ContactEveryoneTransportFactory",
        "symfony/contact-everyone-notifier",
        "notifier.transport_factory.contact-everyone",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Discord\\DiscordTransportFactory",
        "symfony/discord-notifier",
        "notifier.transport_factory.discord",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Engagespot\\EngagespotTransportFactory",
        "symfony/engagespot-notifier",
        "notifier.transport_factory.engagespot",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Esendex\\EsendexTransportFactory",
        "symfony/esendex-notifier",
        "notifier.transport_factory.esendex",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Expo\\ExpoTransportFactory",
        "symfony/expo-notifier",
        "notifier.transport_factory.expo",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Firebase\\FirebaseTransportFactory",
        "symfony/firebase-notifier",
        "notifier.transport_factory.firebase",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\FortySixElks\\FortySixElksTransportFactory",
        "symfony/forty-six-elks-notifier",
        "notifier.transport_factory.forty-six-elks",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\FreeMobile\\FreeMobileTransportFactory",
        "symfony/free-mobile-notifier",
        "notifier.transport_factory.free-mobile",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\GatewayApi\\GatewayApiTransportFactory",
        "symfony/gateway-api-notifier",
        "notifier.transport_factory.gateway-api",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\GoIp\\GoIpTransportFactory",
        "symfony/go-ip-notifier",
        "notifier.transport_factory.go-ip",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\GoogleChat\\GoogleChatTransportFactory",
        "symfony/google-chat-notifier",
        "notifier.transport_factory.google-chat",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Infobip\\InfobipTransportFactory",
        "symfony/infobip-notifier",
        "notifier.transport_factory.infobip",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Iqsms\\IqsmsTransportFactory",
        "symfony/iqsms-notifier",
        "notifier.transport_factory.iqsms",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Isendpro\\IsendproTransportFactory",
        "symfony/isendpro-notifier",
        "notifier.transport_factory.isendpro",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\JoliNotif\\JoliNotifTransportFactory",
        "symfony/joli-notif-notifier",
        "notifier.transport_factory.joli-notif",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\KazInfoTeh\\KazInfoTehTransportFactory",
        "symfony/kaz-info-teh-notifier",
        "notifier.transport_factory.kaz-info-teh",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\LightSms\\LightSmsTransportFactory",
        "symfony/light-sms-notifier",
        "notifier.transport_factory.light-sms",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\LineBot\\LineBotTransportFactory",
        "symfony/line-bot-notifier",
        "notifier.transport_factory.line-bot",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\LineNotify\\LineNotifyTransportFactory",
        "symfony/line-notify-notifier",
        "notifier.transport_factory.line-notify",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\LinkedIn\\LinkedInTransportFactory",
        "symfony/linked-in-notifier",
        "notifier.transport_factory.linked-in",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Lox24\\Lox24TransportFactory",
        "symfony/lox24-notifier",
        "notifier.transport_factory.lox24",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Mailjet\\MailjetTransportFactory",
        "symfony/mailjet-notifier",
        "notifier.transport_factory.mailjet",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Mastodon\\MastodonTransportFactory",
        "symfony/mastodon-notifier",
        "notifier.transport_factory.mastodon",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Matrix\\MatrixTransportFactory",
        "symfony/matrix-notifier",
        "notifier.transport_factory.matrix",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Mattermost\\MattermostTransportFactory",
        "symfony/mattermost-notifier",
        "notifier.transport_factory.mattermost",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Mercure\\MercureTransportFactory",
        "symfony/mercure-notifier",
        "notifier.transport_factory.mercure",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\MessageBird\\MessageBirdTransportFactory",
        "symfony/message-bird-notifier",
        "notifier.transport_factory.message-bird",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\MessageMedia\\MessageMediaTransportFactory",
        "symfony/message-media-notifier",
        "notifier.transport_factory.message-media",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\MicrosoftTeams\\MicrosoftTeamsTransportFactory",
        "symfony/microsoft-teams-notifier",
        "notifier.transport_factory.microsoft-teams",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Mobyt\\MobytTransportFactory",
        "symfony/mobyt-notifier",
        "notifier.transport_factory.mobyt",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Novu\\NovuTransportFactory",
        "symfony/novu-notifier",
        "notifier.transport_factory.novu",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Ntfy\\NtfyTransportFactory",
        "symfony/ntfy-notifier",
        "notifier.transport_factory.ntfy",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Octopush\\OctopushTransportFactory",
        "symfony/octopush-notifier",
        "notifier.transport_factory.octopush",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\OneSignal\\OneSignalTransportFactory",
        "symfony/one-signal-notifier",
        "notifier.transport_factory.one-signal",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\OrangeSms\\OrangeSmsTransportFactory",
        "symfony/orange-sms-notifier",
        "notifier.transport_factory.orange-sms",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\OvhCloud\\OvhCloudTransportFactory",
        "symfony/ovh-cloud-notifier",
        "notifier.transport_factory.ovh-cloud",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\PagerDuty\\PagerDutyTransportFactory",
        "symfony/pager-duty-notifier",
        "notifier.transport_factory.pager-duty",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Plivo\\PlivoTransportFactory",
        "symfony/plivo-notifier",
        "notifier.transport_factory.plivo",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Prelude\\PreludeTransportFactory",
        "symfony/prelude-notifier",
        "notifier.transport_factory.prelude",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Primotexto\\PrimotextoTransportFactory",
        "symfony/primotexto-notifier",
        "notifier.transport_factory.primotexto",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Pushover\\PushoverTransportFactory",
        "symfony/pushover-notifier",
        "notifier.transport_factory.pushover",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Pushy\\PushyTransportFactory",
        "symfony/pushy-notifier",
        "notifier.transport_factory.pushy",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Redlink\\RedlinkTransportFactory",
        "symfony/redlink-notifier",
        "notifier.transport_factory.redlink",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\RingCentral\\RingCentralTransportFactory",
        "symfony/ring-central-notifier",
        "notifier.transport_factory.ring-central",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\RocketChat\\RocketChatTransportFactory",
        "symfony/rocket-chat-notifier",
        "notifier.transport_factory.rocket-chat",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Sendberry\\SendberryTransportFactory",
        "symfony/sendberry-notifier",
        "notifier.transport_factory.sendberry",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Sipgate\\SipgateTransportFactory",
        "symfony/sipgate-notifier",
        "notifier.transport_factory.sipgate",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\SimpleTextin\\SimpleTextinTransportFactory",
        "symfony/simple-textin-notifier",
        "notifier.transport_factory.simple-textin",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Sevenio\\SevenIoTransportFactory",
        "symfony/sevenio-notifier",
        "notifier.transport_factory.sevenio",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Sinch\\SinchTransportFactory",
        "symfony/sinch-notifier",
        "notifier.transport_factory.sinch",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Slack\\SlackTransportFactory",
        "symfony/slack-notifier",
        "notifier.transport_factory.slack",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Smsapi\\SmsapiTransportFactory",
        "symfony/smsapi-notifier",
        "notifier.transport_factory.smsapi",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\SmsBiuras\\SmsBiurasTransportFactory",
        "symfony/sms-biuras-notifier",
        "notifier.transport_factory.sms-biuras",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Smsbox\\SmsboxTransportFactory",
        "symfony/smsbox-notifier",
        "notifier.transport_factory.smsbox",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Smsc\\SmscTransportFactory",
        "symfony/smsc-notifier",
        "notifier.transport_factory.smsc",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\SmsFactor\\SmsFactorTransportFactory",
        "symfony/sms-factor-notifier",
        "notifier.transport_factory.sms-factor",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Smsmode\\SmsmodeTransportFactory",
        "symfony/smsmode-notifier",
        "notifier.transport_factory.smsmode",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\SmsSluzba\\SmsSluzbaTransportFactory",
        "symfony/sms-sluzba-notifier",
        "notifier.transport_factory.sms-sluzba",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Smsense\\SmsenseTransportFactory",
        "symfony/smsense-notifier",
        "notifier.transport_factory.smsense",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\SpotHit\\SpotHitTransportFactory",
        "symfony/spot-hit-notifier",
        "notifier.transport_factory.spot-hit",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Sweego\\SweegoTransportFactory",
        "symfony/sweego-notifier",
        "notifier.transport_factory.sweego",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Telegram\\TelegramTransportFactory",
        "symfony/telegram-notifier",
        "notifier.transport_factory.telegram",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Telnyx\\TelnyxTransportFactory",
        "symfony/telnyx-notifier",
        "notifier.transport_factory.telnyx",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Termii\\TermiiTransportFactory",
        "symfony/termii-notifier",
        "notifier.transport_factory.termii",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\TurboSms\\TurboSmsTransportFactory",
        "symfony/turbo-sms-notifier",
        "notifier.transport_factory.turbo-sms",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Twilio\\TwilioTransportFactory",
        "symfony/twilio-notifier",
        "notifier.transport_factory.twilio",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Twitter\\TwitterTransportFactory",
        "symfony/twitter-notifier",
        "notifier.transport_factory.twitter",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Unifonic\\UnifonicTransportFactory",
        "symfony/unifonic-notifier",
        "notifier.transport_factory.unifonic",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Vonage\\VonageTransportFactory",
        "symfony/vonage-notifier",
        "notifier.transport_factory.vonage",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Yunpian\\YunpianTransportFactory",
        "symfony/yunpian-notifier",
        "notifier.transport_factory.yunpian",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Zendesk\\ZendeskTransportFactory",
        "symfony/zendesk-notifier",
        "notifier.transport_factory.zendesk",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Zulip\\ZulipTransportFactory",
        "symfony/zulip-notifier",
        "notifier.transport_factory.zulip",
    ),
];

/// `$webhookRequestParsers`: the notifier bridges' request parsers, their
/// packages and services.
const WEBHOOK_REQUEST_PARSERS: &[(&str, &str, &str)] = &[
    (
        "Symfony\\Component\\Notifier\\Bridge\\Lox24\\Webhook\\Lox24RequestParser",
        "symfony/lox24-notifier",
        "notifier.webhook.request_parser.lox24",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Smsbox\\Webhook\\SmsboxRequestParser",
        "symfony/smsbox-notifier",
        "notifier.webhook.request_parser.smsbox",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Sweego\\Webhook\\SweegoRequestParser",
        "symfony/sweego-notifier",
        "notifier.webhook.request_parser.sweego",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Twilio\\Webhook\\TwilioRequestParser",
        "symfony/twilio-notifier",
        "notifier.webhook.request_parser.twilio",
    ),
    (
        "Symfony\\Component\\Notifier\\Bridge\\Vonage\\Webhook\\VonageRequestParser",
        "symfony/vonage-notifier",
        "notifier.webhook.request_parser.vonage",
    ),
];

/// `new Reference($id, ContainerBuilder::NULL_ON_INVALID_REFERENCE)`.
fn optional(id: &str) -> Reference {
    Reference::with_behavior(id, InvalidBehavior::Null)
}

impl FrameworkExtension {
    /// `registerNotifierConfiguration($config, $container, $loader, $webhookEnabled)`.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    pub(super) fn register_notifier_configuration(
        &self,
        config: &PhpArray,
        ctx: &Ctx,
        webhook_enabled: bool,
    ) -> Result<()> {
        let classes = &ctx.classes;
        if !classes.class_exists(NOTIFIER) {
            return Err(Error::logic(
                "Notifier support cannot be enabled as the component is not installed. Try running \"composer require symfony/notifier\".",
            ));
        }

        ctx.load("notifier.php")?;
        ctx.load("notifier_transports.php")?;

        let mailer = self.is_initialized_config_enabled("mailer")?;
        let messenger = self.is_initialized_config_enabled("messenger")?;

        let mut c = ctx.c();
        if truthy(config, "chatter_transports") {
            c.get_definition("chatter.transports")?
                .set_argument(0, get(config, "chatter_transports").clone());
        } else {
            c.remove_definition("chatter");
            c.remove_alias(CHATTER_INTERFACE);
        }
        if truthy(config, "texter_transports") {
            c.get_definition("texter.transports")?
                .set_argument(0, get(config, "texter_transports").clone());
        } else {
            c.remove_definition("texter");
            c.remove_alias(TEXTER_INTERFACE);
        }

        if mailer {
            let sender = c.get_definition("mailer.envelope_listener")?.argument(0)?;
            c.get_definition("notifier.channel.email")?
                .set_argument(2, sender);
        } else {
            c.remove_definition("notifier.channel.email");
        }

        let message_bus = get(config, "message_bus").clone();
        for service_id in [
            "texter",
            "chatter",
            "notifier.channel.chat",
            "notifier.channel.email",
            "notifier.channel.sms",
            "notifier.channel.push",
            "notifier.channel.desktop",
        ] {
            if !c.has_definition(service_id) {
                continue;
            }

            let argument = if matches!(message_bus, Value::Bool(false)) {
                Value::Null
            } else if message_bus.is_truthy() {
                Value::from(Reference::new(string(&message_bus)))
            } else {
                Value::from(optional("messenger.default_bus"))
            };
            c.get_definition(service_id)?
                .replace_argument(1, argument)?;
        }

        if messenger {
            if truthy(config, "notification_on_failed_messages") {
                c.get_definition("notifier.failed_message_listener")?
                    .add_tag("kernel.event_subscriber", PhpArray::new());
            }

            // as we have a bus, the channels don't need the transports
            if !matches!(message_bus, Value::Bool(false)) {
                c.get_definition("notifier.channel.chat")?
                    .set_argument(0, Value::Null);
                if c.has_definition("notifier.channel.email") {
                    c.get_definition("notifier.channel.email")?
                        .set_argument(0, Value::Null);
                }
                for id in [
                    "notifier.channel.sms",
                    "notifier.channel.push",
                    "notifier.channel.desktop",
                ] {
                    c.get_definition(id)?.set_argument(0, Value::Null);
                }
            }
        }

        c.get_definition("notifier.channel_policy")?
            .set_argument(0, get(config, "channel_policy").clone());

        c.register_for_autoconfiguration(NOTIFIER_TRANSPORT_FACTORY_INTERFACE)
            .add_tag("chatter.transport_factory", PhpArray::new());

        c.register_for_autoconfiguration(NOTIFIER_TRANSPORT_FACTORY_INTERFACE)
            .add_tag("texter.transport_factory", PhpArray::new());

        for (class, package, service) in TRANSPORT_FACTORIES {
            if !classes.will_be_available(package, class, PARENT_PACKAGES) {
                c.remove_definition(service);
            }
        }

        let mercure = classes.will_be_available(
            "symfony/mercure-notifier",
            MERCURE_TRANSPORT_FACTORY,
            PARENT_PACKAGES,
        );
        let bundles = c.get_parameter("kernel.bundles")?;
        let mercure_bundle = bundles.as_array().is_some_and(|b| {
            b.values()
                .any(|v| matches!(v, Value::String(s) if s.as_bytes() == MERCURE_BUNDLE.as_bytes()))
        });
        if mercure
            && classes.will_be_available("symfony/mercure-bundle", MERCURE_BUNDLE, PARENT_PACKAGES)
            && mercure_bundle
        {
            c.get_definition("notifier.transport_factory.mercure")?
                .replace_argument(0, Reference::new(HUB_REGISTRY))?
                .replace_argument(1, optional("event_dispatcher"))?
                .add_argument(optional("http_client"));
        } else if mercure {
            c.remove_definition("notifier.transport_factory.mercure");
        }

        // don't use ContainerBuilder::willBeAvailable() as these are not needed in production
        for (class, id) in [
            (
                FAKE_CHAT_TRANSPORT_FACTORY,
                "notifier.transport_factory.fake-chat",
            ),
            (
                FAKE_SMS_TRANSPORT_FACTORY,
                "notifier.transport_factory.fake-sms",
            ),
        ] {
            if classes.class_exists(class) {
                c.get_definition(id)?
                    .replace_argument(0, optional("mailer"))?
                    .replace_argument(1, optional("logger"))?
                    .add_argument(optional("event_dispatcher"))
                    .add_argument(optional("http_client"));
            } else {
                c.remove_definition(id);
            }
        }

        if classes.will_be_available(
            "symfony/bluesky-notifier",
            BLUESKY_TRANSPORT_FACTORY,
            PARENT_PACKAGES,
        ) {
            c.get_definition("notifier.transport_factory.bluesky")?
                .add_argument(Reference::new("logger"))
                .add_argument(optional("clock"));
        }

        if isset(config, "admin_recipients") {
            let notifier = c.get_definition("notifier")?;
            for (i, recipient) in array(config, "admin_recipients").iter() {
                let recipient = recipient.as_array().cloned().unwrap_or_default();
                let id = format!("notifier.admin_recipient.{}", key_string(i));
                c.set_definition(
                    &id,
                    Definition::new(
                        Some(RECIPIENT),
                        php_array![
                            get(&recipient, "email").clone(),
                            get(&recipient, "phone").clone()
                        ],
                    ),
                )?;
                notifier.add_method_call(
                    "addAdminRecipient",
                    php_array![Reference::new(id.as_str())],
                    false,
                )?;
            }
        }
        drop(c);

        if webhook_enabled {
            ctx.load("notifier_webhook.php")?;

            let mut c = ctx.c();
            for (class, package, service) in WEBHOOK_REQUEST_PARSERS {
                if !classes.will_be_available(package, class, PARENT_PACKAGES) {
                    c.remove_definition(service);
                }
            }
        }
        Ok(())
    }
}

/// `registerWebhookConfiguration($config, $container, $loader, $serializerEnabled)`.
pub(super) fn register_webhook_configuration(
    config: &PhpArray,
    ctx: &Ctx,
    serializer_enabled: bool,
) -> Result<()> {
    if !ctx.classes.class_exists(WEBHOOK_CONTROLLER) {
        return Err(Error::logic(
            "Webhook support cannot be enabled as the component is not installed. Try running \"composer require symfony/webhook\".",
        ));
    }

    ctx.load("webhook.php")?;

    let mut parsers = PhpArray::new();
    for (type_, cfg) in array(config, "routing").iter() {
        let cfg = cfg.as_array().cloned().unwrap_or_default();
        parsers.insert(
            type_.clone(),
            Value::Array(php_array![
                "parser" => Reference::new(string(get(&cfg, "service"))),
                "secret" => get(&cfg, "secret").clone(),
            ]),
        );
    }

    let c = ctx.c();
    let controller = c.get_definition("webhook.controller")?;
    controller.replace_argument(0, Value::Array(parsers))?;
    controller.replace_argument(1, Reference::new(string(get(config, "message_bus"))))?;

    let json_body_configurator = c.get_definition("webhook.body_configurator.json")?;
    json_body_configurator.replace_argument(
        0,
        Reference::new(if serializer_enabled {
            "webhook.payload_serializer.serializer"
        } else {
            "webhook.payload_serializer.json"
        }),
    )?;

    c.get_definition("webhook.headers_configurator")?
        .replace_argument(0, get(config, "event_header_name").clone())?
        .replace_argument(1, get(config, "id_header_name").clone())?;

    c.get_definition("webhook.signer")?
        .replace_argument(0, get(config, "signing_algorithm").clone())?
        .replace_argument(1, get(config, "signature_header_name").clone())?;

    c.get_definition("webhook.request_parser")?
        .replace_argument(0, get(config, "signing_algorithm").clone())?
        .replace_argument(1, get(config, "signature_header_name").clone())?
        .replace_argument(2, get(config, "event_header_name").clone())?
        .replace_argument(3, get(config, "id_header_name").clone())?;
    Ok(())
}

/// `registerRemoteEventConfiguration($loader)`.
pub(super) fn register_remote_event_configuration(ctx: &Ctx) -> Result<()> {
    if !ctx.classes.class_exists(REMOTE_EVENT) {
        return Err(Error::logic(
            "RemoteEvent support cannot be enabled as the component is not installed. Try running \"composer require symfony/remote-event\".",
        ));
    }

    ctx.load("remote_event.php")
}
