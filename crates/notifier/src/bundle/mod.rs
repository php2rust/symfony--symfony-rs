//! Port of `NotifierBundle.php`: the services that send
//! notifications.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier NotifierBundle.php

mod notifier_config;
mod notifier_debug_config;
mod notifier_transports_config;
mod notifier_webhook_config;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ExprType;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::{BundleFiles, Classes, config, import};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{
    ContainerBuilder, Definition, InvalidBehavior, Reference, Result,
};

use crate::dependency_injection::{
    CHATTER_INTERFACE, RemoveMissingDependenciesPass, TEXTER_INTERFACE, TRANSPORT_FACTORY_INTERFACE,
};
use crate::recipient::Recipient;

/// `NotifierBundle::class`.
pub const NOTIFIER_BUNDLE: &str = "Symfony\\Component\\Notifier\\NotifierBundle";

const MESSENGER_BUNDLE: &str = "Symfony\\Component\\Messenger\\MessengerBundle";
const MERCURE_BUNDLE: &str = "Symfony\\Bundle\\MercureBundle\\MercureBundle";
const HUB_REGISTRY: &str = "Symfony\\Component\\Mercure\\HubRegistry";
const WEBHOOK_CONTROLLER: &str = "Symfony\\Component\\Webhook\\Controller\\WebhookController";
const REQUEST_PARSER_INTERFACE: &str =
    "Symfony\\Component\\Webhook\\Client\\RequestParserInterface";
const BLUESKY_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Notifier\\Bridge\\Bluesky\\BlueskyTransportFactory";
const FAKE_CHAT_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Notifier\\Bridge\\FakeChat\\FakeChatTransportFactory";
const FAKE_SMS_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Notifier\\Bridge\\FakeSms\\FakeSmsTransportFactory";
const MERCURE_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Notifier\\Bridge\\Mercure\\MercureTransportFactory";

/// The services whose second argument is the message bus.
const BUS_SERVICES: [&str; 7] = [
    "texter",
    "chatter",
    "notifier.channel.chat",
    "notifier.channel.email",
    "notifier.channel.sms",
    "notifier.channel.push",
    "notifier.channel.desktop",
];

/// `$classToServices`: the transport factories by class, with their
/// package and service.
const CLASS_TO_SERVICES: [(&str, &str, &str); 85] = [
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
        "Symfony\\Component\\Notifier\\Bridge\\FacebookPage\\FacebookPageTransportFactory",
        "symfony/facebook-page-notifier",
        "notifier.transport_factory.facebook-page",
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
        "Symfony\\Component\\Notifier\\Bridge\\Instagram\\InstagramTransportFactory",
        "symfony/instagram-notifier",
        "notifier.transport_factory.instagram",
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
        "Symfony\\Component\\Notifier\\Bridge\\SmsProxima\\SmsProximaTransportFactory",
        "symfony/sms-proxima-notifier",
        "notifier.transport_factory.sms-proxima",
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
        "Symfony\\Component\\Notifier\\Bridge\\Threads\\ThreadsTransportFactory",
        "symfony/threads-notifier",
        "notifier.transport_factory.threads",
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
        "Symfony\\Component\\Notifier\\Bridge\\WhatsApp\\WhatsAppTransportFactory",
        "symfony/whats-app-notifier",
        "notifier.transport_factory.whats-app",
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

/// `$webhookRequestParsers`: the request parsers by class, with their
/// package and service.
const WEBHOOK_REQUEST_PARSERS: [(&str, &str, &str); 5] = [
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

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/notifier",
    class_file: "NotifierBundle.php",
    configs: &[
        ("Resources/config/notifier.php", notifier_config::configure),
        (
            "Resources/config/notifier_transports.php",
            notifier_transports_config::configure,
        ),
        (
            "Resources/config/notifier_debug.php",
            notifier_debug_config::configure,
        ),
        (
            "Resources/config/notifier_webhook.php",
            notifier_webhook_config::configure,
        ),
    ],
};

/// `class NotifierBundle extends AbstractBundle`: the subclass's methods;
/// [`NotifierBundle::bundle`] is `new NotifierBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NotifierBundle;

impl NotifierBundle {
    /// `new NotifierBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(NOTIFIER_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![
            RequiredBundle::new(SERVICES_BUNDLE, false),
            RequiredBundle::new(MESSENGER_BUNDLE, true),
        ]
    }
}

impl ConfigurableInterface for NotifierBundle {
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
        .root_node()
    .can_be_disabled(None)?
    .children()
    .scalar_node("message_bus")?
    .resolves_at_compile_time(true)
    .default_null()?
    .info("The message bus to use. Defaults to the default bus if the Messenger component is installed.")
    .end()
    .array_node("chatter_transports", Some("chatter_transport"))?
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .prototype("scalar")?
    .end()
    .end()
    .array_node("texter_transports", Some("texter_transport"))?
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .prototype("scalar")?
    .end()
    .end()
    .boolean_node("notification_on_failed_messages")?
    .resolves_at_compile_time(true)
    .default_false()?
    .end()
    .array_node("channel_policy", None)?
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .array_prototype()?
    .accept_and_wrap(&[ExprType::String], None)?
    .prototype("scalar")?
    .end()
    .end()
    .end()
    .array_node("admin_recipients", Some("admin_recipient"))?
    .array_prototype()?
    .children()
    .scalar_node("email")?
    .cannot_be_empty()?
    .end()
    .scalar_node("phone")?
    .default_value(Value::from(""))?
    .end()
    .end()
    .end()
    .end()
    .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for NotifierBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        if !config::truthy(config, "enabled") {
            return Ok(());
        }

        import(configurator, "Resources/config/notifier.php")?;
        import(configurator, "Resources/config/notifier_transports.php")?;
        import(configurator, "Resources/config/notifier_debug.php")?;

        let has_webhook = {
            let mut container = lock(container);
            let container = &mut *container;
            load_channels(container, config)?;
            load_transport_factories(container)?;
            load_admin_recipients(container, config)?;
            Classes(container.class_registry()).class_exists(WEBHOOK_CONTROLLER)
        };

        if has_webhook {
            import(configurator, "Resources/config/notifier_webhook.php")?;
            load_webhook(&mut lock(container))?;
        }
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for NotifierBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(RemoveMissingDependenciesPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
    }
}

/// `new Reference($id, ContainerInterface::NULL_ON_INVALID_REFERENCE)`.
fn nullable(id: &str) -> Value {
    Value::from(Reference::with_behavior(id, InvalidBehavior::Null))
}

/// `ContainerBuilder::willBeAvailable($package, $class,
/// ['symfony/notifier'])`.
fn will_be_available(container: &ContainerBuilder, package: &str, class: &str) -> bool {
    container.will_be_available(package, class, &["symfony/notifier"])
}

/// The transports, the message bus and the policy of the channels.
fn load_channels(container: &mut ContainerBuilder, config: &PhpArray) -> Result<()> {
    for (name, interface) in [("chatter", CHATTER_INTERFACE), ("texter", TEXTER_INTERFACE)] {
        let transports = config::get(config, &format!("{name}_transports"));
        if transports.is_truthy() {
            container
                .get_definition(&format!("{name}.transports"))?
                .set_argument(0, transports.clone());
        } else {
            container.remove_definition(name);
            container.remove_alias(interface);
        }
    }

    let message_bus = config::get(config, "message_bus");
    let bus = if matches!(message_bus, Value::Bool(false)) {
        Value::Null
    } else if message_bus.is_truthy() {
        Value::from(Reference::new(config::string(message_bus)))
    } else {
        nullable("messenger.default_bus")
    };
    for id in BUS_SERVICES {
        if container.has_definition(id) {
            container
                .get_definition(id)?
                .replace_argument(1, bus.clone())?;
        }
    }

    // read by DefaultMessageBusPass, which wires the channels when a default message bus is registered
    container.set_parameter(
        ".notifier.notification_on_failed_messages",
        config::get(config, "notification_on_failed_messages").clone(),
    )?;

    container
        .get_definition("notifier.channel_policy")?
        .set_argument(0, config::get(config, "channel_policy").clone());
    Ok(())
}

/// The factories of the installed bridges.
fn load_transport_factories(container: &mut ContainerBuilder) -> Result<()> {
    for tag in ["chatter.transport_factory", "texter.transport_factory"] {
        container
            .register_for_autoconfiguration(TRANSPORT_FACTORY_INTERFACE)
            .add_tag(tag, PhpArray::new());
    }

    for (class, package, service) in CLASS_TO_SERVICES {
        if !will_be_available(container, package, class) {
            container.remove_definition(service);
        }
    }

    if will_be_available(
        container,
        "symfony/mercure-notifier",
        MERCURE_TRANSPORT_FACTORY,
    ) {
        let service = "notifier.transport_factory.mercure";
        let has_bundle = will_be_available(container, "symfony/mercure-bundle", MERCURE_BUNDLE)
            && container
                .get_parameter("kernel.bundles")?
                .as_array()
                .is_some_and(|bundles| bundles.values().any(|b| *b == Value::from(MERCURE_BUNDLE)));
        if has_bundle {
            container
                .get_definition(service)?
                .replace_argument(0, Reference::new(HUB_REGISTRY))?
                .replace_argument(1, nullable("event_dispatcher"))?
                .add_argument(nullable("http_client"));
        } else {
            container.remove_definition(service);
        }
    }

    // don't use ContainerBuilder::willBeAvailable() as these are not needed in production
    for (class, service) in [
        (
            FAKE_CHAT_TRANSPORT_FACTORY,
            "notifier.transport_factory.fake-chat",
        ),
        (
            FAKE_SMS_TRANSPORT_FACTORY,
            "notifier.transport_factory.fake-sms",
        ),
    ] {
        if Classes(container.class_registry()).class_exists(class) {
            container
                .get_definition(service)?
                .replace_argument(0, nullable("mailer"))?
                .replace_argument(1, nullable("logger"))?
                .add_argument(nullable("event_dispatcher"))
                .add_argument(nullable("http_client"));
        } else {
            container.remove_definition(service);
        }
    }

    if will_be_available(
        container,
        "symfony/bluesky-notifier",
        BLUESKY_TRANSPORT_FACTORY,
    ) {
        container
            .get_definition("notifier.transport_factory.bluesky")?
            .add_argument(Reference::new("logger"))
            .add_argument(nullable("clock"));
    }
    Ok(())
}

/// The `notifier.admin_recipient.*` services.
fn load_admin_recipients(container: &mut ContainerBuilder, config: &PhpArray) -> Result<()> {
    let recipients = config::array(config, "admin_recipients");
    let notifier = container.get_definition("notifier")?;
    for (i, recipient) in recipients.iter() {
        let id = format!(
            "notifier.admin_recipient.{}",
            String::from_utf8_lossy(&i.bytes())
        );
        container.set_definition(
            &id,
            Definition::new(
                Some(Recipient::CLASS),
                php_array![
                    config::at(recipient, "email").clone(),
                    config::at(recipient, "phone").clone(),
                ],
            ),
        )?;
        notifier.add_method_call("addAdminRecipient", php_array![Reference::new(id)], false)?;
    }
    Ok(())
}

/// The webhook request parsers of the installed bridges.
fn load_webhook(container: &mut ContainerBuilder) -> Result<()> {
    for (class, package, service) in WEBHOOK_REQUEST_PARSERS {
        let name = service.rsplit('.').next().unwrap_or_default();
        let target = format!("notifier.{name}");
        container.get_alias(class)?.set_deprecated(
            "symfony/notifier",
            "8.2",
            &format!("The \"%alias_id%\" alias is deprecated, use #[Target('{target}')] with \"{REQUEST_PARSER_INTERFACE}\" instead."),
        )?;

        if will_be_available(container, package, class) {
            container.register_alias_for_argument(
                service,
                REQUEST_PARSER_INTERFACE,
                Some(&format!("{target}.request_parser")),
                Some(&target),
            )?;
        } else {
            container.remove_definition(service);
        }
    }
    Ok(())
}
