//! Port of the Exception namespace of symfony/notifier: one error type
//! that carries the class PHP would throw.
//!
//! [`Error::is_a`] tests the class as `catch`/`instanceof` would. An error
//! of another library (what a transport or a listener threw) keeps its
//! class and ancestry ([`Class::Other`]). Messages are upstream's.
//!
//! `UnsupportedSchemeException` reads `class_exists()` of the bridge
//! factories: no bridge is ported, so none exists, unless a test says
//! otherwise on its thread ([`with_bridge_classes`], as upstream's tests
//! mock `class_exists()` with `ClassExistsMock`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Exception/ExceptionInterface.php Exception/FlashMessageImportanceMapperException.php Exception/IncompleteDsnException.php Exception/InvalidArgumentException.php Exception/LengthException.php Exception/LogicException.php Exception/MissingRequiredOptionException.php Exception/MultipleExclusiveOptionsUsedException.php Exception/RuntimeException.php Exception/TransportException.php Exception/TransportExceptionInterface.php Exception/TransportGroupException.php Exception/UnsupportedMessageTypeException.php Exception/UnsupportedOptionsException.php Exception/UnsupportedSchemeException.php

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::fmt::Write as _;
use std::sync::Arc;

use crate::transport::dsn::Dsn;

/// `ExceptionInterface::class`.
pub const EXCEPTION_INTERFACE: &str = "Symfony\\Component\\Notifier\\Exception\\ExceptionInterface";
/// `TransportExceptionInterface::class`.
pub const TRANSPORT_EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\Notifier\\Exception\\TransportExceptionInterface";

const NS: &str = "Symfony\\Component\\Notifier\\Exception\\";

/// The exception classes this crate throws, and a class of another
/// library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Class {
    /// `InvalidArgumentException`.
    InvalidArgument,
    /// `IncompleteDsnException`.
    IncompleteDsn,
    /// `MissingRequiredOptionException`.
    MissingRequiredOption,
    /// `MultipleExclusiveOptionsUsedException`.
    MultipleExclusiveOptionsUsed,
    /// `LogicException`.
    Logic,
    /// `LengthException`.
    Length,
    /// `FlashMessageImportanceMapperException`.
    FlashMessageImportanceMapper,
    /// `UnsupportedMessageTypeException`.
    UnsupportedMessageType,
    /// `UnsupportedOptionsException`.
    UnsupportedOptions,
    /// `UnsupportedSchemeException`.
    UnsupportedScheme,
    /// `RuntimeException`.
    Runtime,
    /// `TransportException`.
    Transport,
    /// `TransportGroupException`.
    TransportGroup,
    /// A class of another library, with its ancestry (itself first).
    Other(Vec<String>),
}

impl Class {
    /// The class's ancestry: the class, its parents and interfaces.
    pub fn ancestry(&self) -> Vec<String> {
        let n = |name: &str| format!("{NS}{name}");
        let chain = |own: &[&str], base: &[&str]| -> Vec<String> {
            own.iter()
                .map(|c| n(c))
                .chain(base.iter().map(|b| (*b).to_owned()))
                .collect()
        };
        let logic = [
            EXCEPTION_INTERFACE,
            "LogicException",
            "Exception",
            "Throwable",
        ];
        let invalid = [
            EXCEPTION_INTERFACE,
            "InvalidArgumentException",
            "LogicException",
            "Exception",
            "Throwable",
        ];
        match self {
            Self::Other(ancestry) => ancestry.clone(),
            Self::InvalidArgument => chain(&["InvalidArgumentException"], &invalid),
            Self::IncompleteDsn => chain(
                &["IncompleteDsnException", "InvalidArgumentException"],
                &invalid,
            ),
            Self::MissingRequiredOption => chain(
                &[
                    "MissingRequiredOptionException",
                    "IncompleteDsnException",
                    "InvalidArgumentException",
                ],
                &invalid,
            ),
            Self::MultipleExclusiveOptionsUsed => chain(
                &[
                    "MultipleExclusiveOptionsUsedException",
                    "InvalidArgumentException",
                ],
                &invalid,
            ),
            Self::Logic => chain(&["LogicException"], &logic),
            Self::Length => chain(&["LengthException", "LogicException"], &logic),
            Self::FlashMessageImportanceMapper => chain(
                &["FlashMessageImportanceMapperException", "LogicException"],
                &logic,
            ),
            Self::UnsupportedMessageType => chain(
                &["UnsupportedMessageTypeException", "LogicException"],
                &logic,
            ),
            Self::UnsupportedOptions => {
                chain(&["UnsupportedOptionsException", "LogicException"], &logic)
            }
            Self::UnsupportedScheme => {
                chain(&["UnsupportedSchemeException", "LogicException"], &logic)
            }
            Self::Runtime => chain(
                &["RuntimeException"],
                &[
                    EXCEPTION_INTERFACE,
                    "RuntimeException",
                    "Exception",
                    "Throwable",
                ],
            ),
            Self::Transport | Self::TransportGroup => chain(
                &[
                    if matches!(self, Self::Transport) {
                        "TransportException"
                    } else {
                        "TransportGroupException"
                    },
                    "RuntimeException",
                ],
                &[
                    TRANSPORT_EXCEPTION_INTERFACE,
                    EXCEPTION_INTERFACE,
                    "RuntimeException",
                    "Exception",
                    "Throwable",
                ],
            ),
        }
    }

    /// The class name.
    pub fn name(&self) -> String {
        self.ancestry()
            .into_iter()
            .next()
            .unwrap_or_else(|| "Throwable".to_owned())
    }
}

/// An exception of the notifier.
#[derive(Debug, Clone)]
pub struct Error {
    class: Class,
    message: String,
    debug: String,
    original_dsn: Option<Box<str>>,
    previous: Option<Arc<dyn std::error::Error + Send + Sync>>,
    code: i64,
    #[cfg(feature = "http-client")]
    response: Option<Box<symfony_http_client::Response>>,
}

/// The notifier's result.
pub type Result<T> = std::result::Result<T, Error>;

/// The classes of an error that is not this crate's: the ones of an HTTP
/// client exception, or only `Throwable`.
fn ancestry_of(error: &(dyn std::error::Error + Send + Sync + 'static)) -> Vec<String> {
    #[cfg(feature = "http-client")]
    if let Some(error) = error.downcast_ref::<symfony_http_client::Exception>() {
        return error.ancestry();
    }
    let _ = error;
    vec!["Throwable".to_owned()]
}

impl Error {
    /// `new $class($message)`.
    pub fn new(class: Class, message: impl Into<String>) -> Self {
        Self {
            class,
            message: message.into(),
            debug: String::new(),
            original_dsn: None,
            previous: None,
            code: 0,
            #[cfg(feature = "http-client")]
            response: None,
        }
    }

    /// The same exception with `$code`.
    #[must_use]
    pub fn with_code(mut self, code: i64) -> Self {
        self.code = code;
        self
    }

    /// `getCode()`.
    pub fn get_code(&self) -> i64 {
        self.code
    }

    /// `new InvalidArgumentException($message)`.
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(Class::InvalidArgument, message)
    }

    /// `new LogicException($message)`.
    pub fn logic(message: impl Into<String>) -> Self {
        Self::new(Class::Logic, message)
    }

    /// `new RuntimeException($message)`.
    pub fn runtime(message: impl Into<String>) -> Self {
        Self::new(Class::Runtime, message)
    }

    /// `new TransportException($message, $response)`: the response's
    /// `debug` info is `debug`.
    pub fn transport(message: impl Into<String>, debug: impl Into<String>) -> Self {
        Self {
            debug: debug.into(),
            ..Self::new(Class::Transport, message)
        }
    }

    /// `new TransportException($message, $response)`: the response's
    /// `debug` info is `debug`, and `getResponse()` gives the response.
    #[cfg(feature = "http-client")]
    pub fn http_transport(
        message: impl Into<String>,
        response: &symfony_http_client::Response,
    ) -> Self {
        let debug = match response.get_info(Some("debug")) {
            php2rs_compatibility_tools::value::Value::String(debug) => {
                debug.to_string_lossy().into_owned()
            }
            _ => String::new(),
        };
        Self {
            response: Some(Box::new(response.clone())),
            ..Self::transport(message, debug)
        }
    }

    /// `getResponse()` of a `TransportException` made from a response.
    #[cfg(feature = "http-client")]
    pub fn get_response(&self) -> Option<&symfony_http_client::Response> {
        self.response.as_deref()
    }

    /// `new IncompleteDsnException($message, $dsn)`.
    pub fn incomplete_dsn(message: &str, dsn: Option<&str>) -> Self {
        Self::incomplete(Class::IncompleteDsn, message, dsn)
    }

    fn incomplete(class: Class, message: &str, dsn: Option<&str>) -> Self {
        let dsn = dsn.filter(|d| !d.is_empty());
        let message = match dsn {
            Some(dsn) => format!("Invalid \"{dsn}\" notifier DSN: {message}"),
            None => message.to_owned(),
        };
        Self {
            original_dsn: dsn.map(Box::from),
            ..Self::new(class, message)
        }
    }

    /// `new MissingRequiredOptionException($option, $dsn)`.
    pub fn missing_required_option(option: &str, dsn: Option<&str>) -> Self {
        Self::incomplete(
            Class::MissingRequiredOption,
            &format!("The option \"{option}\" is required but missing."),
            dsn,
        )
    }

    /// `new MultipleExclusiveOptionsUsedException($used, $exclusive)`.
    pub fn multiple_exclusive_options_used(used: &[&str], exclusive: &[&str]) -> Self {
        Self::new(
            Class::MultipleExclusiveOptionsUsed,
            format!(
                "Multiple exclusive options have been used \"{}\". Only one of \"{}\" can be used.",
                used.join("\", \""),
                exclusive.join("\", \"")
            ),
        )
    }

    /// `new FlashMessageImportanceMapperException($importance, $mappingClass)`.
    pub fn flash_message_importance_mapper(importance: &str, mapping_class: &str) -> Self {
        Self::new(
            Class::FlashMessageImportanceMapper,
            format!(
                "The \"{mapping_class}\" Notifier flash message mapper does not support an importance value of \"{importance}\"."
            ),
        )
    }

    /// `new UnsupportedMessageTypeException($transport, $supported,
    /// $given)`: `given` is `get_debug_type($given)`.
    pub fn unsupported_message_type(transport: &str, supported: &str, given: &str) -> Self {
        Self::new(
            Class::UnsupportedMessageType,
            format!(
                "The \"{transport}\" transport only supports instances of \"{supported}\" (instance of \"{given}\" given)."
            ),
        )
    }

    /// `new UnsupportedOptionsException($transport, $supported, $given)`.
    pub fn unsupported_options(transport: &str, supported: &str, given: &str) -> Self {
        Self::new(
            Class::UnsupportedOptions,
            format!(
                "The \"{transport}\" transport only supports instances of \"{supported}\" for options (instance of \"{given}\" given)."
            ),
        )
    }

    /// `new UnsupportedSchemeException($dsn, $name, $supported)`.
    pub fn unsupported_scheme(dsn: &Dsn, name: Option<&str>, supported: &[&str]) -> Self {
        let scheme = dsn.get_scheme();
        let provider = scheme.split_once('+').map_or(scheme, |(p, _)| p);
        let package = bridge(provider);
        // A bridge's own factory throws with its name: that bridge is
        // installed (`class_exists()` is true for it).
        if let Some((class, package)) = &package
            && name.is_none_or(|name| !name.eq_ignore_ascii_case(provider))
            && !bridge_class_exists(class)
        {
            return Self::new(
                Class::UnsupportedScheme,
                format!(
                    "Unable to send notification via \"{provider}\" as the bridge is not installed. Try running \"composer require {package}\"."
                ),
            );
        }
        if name.is_none_or(str::is_empty)
            && let Some((class, _)) = &package
            && matches!(
                scheme,
                "fakechat+email"
                    | "fakechat+logger"
                    | "fakesms+email"
                    | "fakesms+logger"
                    | "mercure"
            )
        {
            return Self::new(
                Class::UnsupportedScheme,
                format!(
                    "The \"{scheme}\" scheme requires a configured \"{class}\" factory. When using \"Transport::fromDsn()\" or \"Transport::fromDsns()\", pass it to \"new Transport([$factory])\" instead."
                ),
            );
        }
        let mut message = format!("The \"{scheme}\" scheme is not supported");
        if let Some(name) = name.filter(|n| !n.is_empty())
            && !supported.is_empty()
        {
            let _ = write!(
                message,
                "; supported schemes for notifier \"{name}\" are: \"{}\"",
                supported.join("\", \"")
            );
        }
        message.push('.');
        Self::new(Class::UnsupportedScheme, message)
    }

    /// An error another library threw, with its class ancestry.
    pub fn other(ancestry: Vec<String>, message: impl Into<String>) -> Self {
        Self::new(Class::Other(ancestry), message)
    }

    /// The same error with `$previous`.
    #[must_use]
    pub fn with_previous(mut self, previous: Arc<dyn std::error::Error + Send + Sync>) -> Self {
        self.previous = Some(previous);
        self
    }

    /// An error a listener threw: this crate's error, or another one.
    pub fn from_throwable(error: Box<dyn std::error::Error + Send + Sync>) -> Self {
        match error.downcast::<Self>() {
            Ok(error) => *error,
            Err(error) => {
                let message = error.to_string();
                Self::other(ancestry_of(error.as_ref()), message).with_previous(Arc::from(error))
            }
        }
    }

    /// The class.
    pub fn class(&self) -> &Class {
        &self.class
    }

    /// `$error::class`.
    pub fn class_name(&self) -> String {
        self.class.name()
    }

    /// `$error instanceof $class`.
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.class
            .ancestry()
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// `getDebug()` of a transport exception.
    pub fn debug(&self) -> &str {
        &self.debug
    }

    /// `getOriginalDsn()` of an incomplete DSN exception.
    pub fn original_dsn(&self) -> Option<&str> {
        self.original_dsn.as_deref()
    }

    /// `getPrevious()`.
    pub fn previous(&self) -> Option<&Arc<dyn std::error::Error + Send + Sync>> {
        self.previous.as_ref()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.previous
            .as_deref()
            .map(|p| p as &(dyn std::error::Error + 'static))
    }
}

thread_local! {
    static BRIDGE_CLASSES: RefCell<HashMap<String, bool>> = RefCell::new(HashMap::new());
}

/// Runs `f` with `class_exists()` of the bridge factories `classes`
/// answering as given, on this thread (upstream's tests mock
/// `class_exists()` with `ClassExistsMock::withMockedClasses()`).
pub fn with_bridge_classes<R>(classes: &[(&str, bool)], f: impl FnOnce() -> R) -> R {
    let saved = BRIDGE_CLASSES.with(|map| {
        let saved = map.borrow().clone();
        let mut map = map.borrow_mut();
        for (class, exists) in classes {
            map.insert(class.trim_start_matches('\\').to_ascii_lowercase(), *exists);
        }
        saved
    });
    let result = f();
    BRIDGE_CLASSES.with(|map| *map.borrow_mut() = saved);
    result
}

/// `class_exists($class)` of a bridge factory: no bridge is ported.
pub fn bridge_class_exists(class: &str) -> bool {
    BRIDGE_CLASSES.with(|map| {
        map.borrow()
            .get(&class.trim_start_matches('\\').to_ascii_lowercase())
            .copied()
            .unwrap_or(false)
    })
}

/// `UnsupportedSchemeException::SCHEME_TO_PACKAGE_MAP`: the provider, the
/// bridge factory's class (in `Symfony\Component\Notifier\Bridge`) and
/// its package.
const SCHEME_TO_PACKAGE_MAP: &[(&str, &str, &str)] = &[
    (
        "allmysms",
        "AllMySms\\AllMySmsTransportFactory",
        "symfony/all-my-sms-notifier",
    ),
    (
        "bandwidth",
        "Bandwidth\\BandwidthTransportFactory",
        "symfony/bandwidth-notifier",
    ),
    (
        "bluesky",
        "Bluesky\\BlueskyTransportFactory",
        "symfony/bluesky-notifier",
    ),
    (
        "brevo",
        "Brevo\\BrevoTransportFactory",
        "symfony/brevo-notifier",
    ),
    (
        "chatwork",
        "Chatwork\\ChatworkTransportFactory",
        "symfony/chatwork-notifier",
    ),
    (
        "clickatell",
        "Clickatell\\ClickatellTransportFactory",
        "symfony/clickatell-notifier",
    ),
    (
        "clicksend",
        "ClickSend\\ClickSendTransportFactory",
        "symfony/click-send-notifier",
    ),
    (
        "contact-everyone",
        "ContactEveryone\\ContactEveryoneTransportFactory",
        "symfony/contact-everyone-notifier",
    ),
    (
        "discord",
        "Discord\\DiscordTransportFactory",
        "symfony/discord-notifier",
    ),
    (
        "engagespot",
        "Engagespot\\EngagespotTransportFactory",
        "symfony/engagespot-notifier",
    ),
    (
        "esendex",
        "Esendex\\EsendexTransportFactory",
        "symfony/esendex-notifier",
    ),
    (
        "expo",
        "Expo\\ExpoTransportFactory",
        "symfony/expo-notifier",
    ),
    (
        "facebook-page",
        "FacebookPage\\FacebookPageTransportFactory",
        "symfony/facebook-page-notifier",
    ),
    (
        "fakechat",
        "FakeChat\\FakeChatTransportFactory",
        "symfony/fake-chat-notifier",
    ),
    (
        "fakesms",
        "FakeSms\\FakeSmsTransportFactory",
        "symfony/fake-sms-notifier",
    ),
    (
        "firebase",
        "Firebase\\FirebaseTransportFactory",
        "symfony/firebase-notifier",
    ),
    (
        "forty-six-elks",
        "FortySixElks\\FortySixElksTransportFactory",
        "symfony/forty-six-elks-notifier",
    ),
    (
        "freemobile",
        "FreeMobile\\FreeMobileTransportFactory",
        "symfony/free-mobile-notifier",
    ),
    (
        "gatewayapi",
        "GatewayApi\\GatewayApiTransportFactory",
        "symfony/gateway-api-notifier",
    ),
    (
        "goip",
        "GoIp\\GoIpTransportFactory",
        "symfony/go-ip-notifier",
    ),
    (
        "googlechat",
        "GoogleChat\\GoogleChatTransportFactory",
        "symfony/google-chat-notifier",
    ),
    (
        "infobip",
        "Infobip\\InfobipTransportFactory",
        "symfony/infobip-notifier",
    ),
    (
        "instagram",
        "Instagram\\InstagramTransportFactory",
        "symfony/instagram-notifier",
    ),
    (
        "iqsms",
        "Iqsms\\IqsmsTransportFactory",
        "symfony/iqsms-notifier",
    ),
    (
        "isendpro",
        "Isendpro\\IsendproTransportFactory",
        "symfony/isendpro-notifier",
    ),
    (
        "jolinotif",
        "JoliNotif\\JoliNotifTransportFactory",
        "symfony/joli-notif-notifier",
    ),
    (
        "kaz-info-teh",
        "KazInfoTeh\\KazInfoTehTransportFactory",
        "symfony/kaz-info-teh-notifier",
    ),
    (
        "lightsms",
        "LightSms\\LightSmsTransportFactory",
        "symfony/light-sms-notifier",
    ),
    (
        "linebot",
        "LineBot\\LineBotTransportFactory",
        "symfony/line-bot-notifier",
    ),
    (
        "linenotify",
        "LineNotify\\LineNotifyTransportFactory",
        "symfony/line-notify-notifier",
    ),
    (
        "linkedin",
        "LinkedIn\\LinkedInTransportFactory",
        "symfony/linked-in-notifier",
    ),
    (
        "lox24",
        "Lox24\\Lox24TransportFactory",
        "symfony/lox24-notifier",
    ),
    (
        "mailjet",
        "Mailjet\\MailjetTransportFactory",
        "symfony/mailjet-notifier",
    ),
    (
        "mastodon",
        "Mastodon\\MastodonTransportFactory",
        "symfony/mastodon-notifier",
    ),
    (
        "matrix",
        "Matrix\\MatrixTransportFactory",
        "symfony/matrix-notifier",
    ),
    (
        "mattermost",
        "Mattermost\\MattermostTransportFactory",
        "symfony/mattermost-notifier",
    ),
    (
        "mercure",
        "Mercure\\MercureTransportFactory",
        "symfony/mercure-notifier",
    ),
    (
        "messagebird",
        "MessageBird\\MessageBirdTransportFactory",
        "symfony/message-bird-notifier",
    ),
    (
        "messagemedia",
        "MessageMedia\\MessageMediaTransportFactory",
        "symfony/message-media-notifier",
    ),
    (
        "microsoftteams",
        "MicrosoftTeams\\MicrosoftTeamsTransportFactory",
        "symfony/microsoft-teams-notifier",
    ),
    (
        "mobyt",
        "Mobyt\\MobytTransportFactory",
        "symfony/mobyt-notifier",
    ),
    (
        "novu",
        "Novu\\NovuTransportFactory",
        "symfony/novu-notifier",
    ),
    (
        "ntfy",
        "Ntfy\\NtfyTransportFactory",
        "symfony/ntfy-notifier",
    ),
    (
        "octopush",
        "Octopush\\OctopushTransportFactory",
        "symfony/octopush-notifier",
    ),
    (
        "onesignal",
        "OneSignal\\OneSignalTransportFactory",
        "symfony/one-signal-notifier",
    ),
    (
        "orange-sms",
        "OrangeSms\\OrangeSmsTransportFactory",
        "symfony/orange-sms-notifier",
    ),
    (
        "ovhcloud",
        "OvhCloud\\OvhCloudTransportFactory",
        "symfony/ovh-cloud-notifier",
    ),
    (
        "pagerduty",
        "PagerDuty\\PagerDutyTransportFactory",
        "symfony/pager-duty-notifier",
    ),
    (
        "plivo",
        "Plivo\\PlivoTransportFactory",
        "symfony/plivo-notifier",
    ),
    (
        "prelude",
        "Prelude\\PreludeTransportFactory",
        "symfony/prelude-notifier",
    ),
    (
        "primotexto",
        "Primotexto\\PrimotextoTransportFactory",
        "symfony/primotexto-notifier",
    ),
    (
        "pushover",
        "Pushover\\PushoverTransportFactory",
        "symfony/pushover-notifier",
    ),
    (
        "pushy",
        "Pushy\\PushyTransportFactory",
        "symfony/pushy-notifier",
    ),
    (
        "redlink",
        "Redlink\\RedlinkTransportFactory",
        "symfony/redlink-notifier",
    ),
    (
        "ringcentral",
        "RingCentral\\RingCentralTransportFactory",
        "symfony/ring-central-notifier",
    ),
    (
        "rocketchat",
        "RocketChat\\RocketChatTransportFactory",
        "symfony/rocket-chat-notifier",
    ),
    (
        "sendberry",
        "Sendberry\\SendberryTransportFactory",
        "symfony/sendberry-notifier",
    ),
    (
        "sevenio",
        "Sevenio\\SevenIoTransportFactory",
        "symfony/sevenio-notifier",
    ),
    (
        "sipgate",
        "Sipgate\\SipgateTransportFactory",
        "symfony/sipgate-notifier",
    ),
    (
        "simpletextin",
        "SimpleTextin\\SimpleTextinTransportFactory",
        "symfony/simple-textin-notifier",
    ),
    (
        "sinch",
        "Sinch\\SinchTransportFactory",
        "symfony/sinch-notifier",
    ),
    (
        "slack",
        "Slack\\SlackTransportFactory",
        "symfony/slack-notifier",
    ),
    (
        "smsapi",
        "Smsapi\\SmsapiTransportFactory",
        "symfony/smsapi-notifier",
    ),
    (
        "smsbiuras",
        "SmsBiuras\\SmsBiurasTransportFactory",
        "symfony/sms-biuras-notifier",
    ),
    (
        "smsbox",
        "Smsbox\\SmsboxTransportFactory",
        "symfony/smsbox-notifier",
    ),
    (
        "smsc",
        "Smsc\\SmscTransportFactory",
        "symfony/smsc-notifier",
    ),
    (
        "smsense",
        "Smsense\\SmsenseTransportFactory",
        "symfony/smsense-notifier",
    ),
    (
        "sms-factor",
        "SmsFactor\\SmsFactorTransportFactory",
        "symfony/sms-factor-notifier",
    ),
    (
        "sms-proxima",
        "SmsProxima\\SmsProximaTransportFactory",
        "symfony/sms-proxima-notifier",
    ),
    (
        "smsmode",
        "Smsmode\\SmsmodeTransportFactory",
        "symfony/smsmode-notifier",
    ),
    (
        "sms-sluzba",
        "SmsSluzba\\SmsSluzbaTransportFactory",
        "symfony/sms-sluzba-notifier",
    ),
    (
        "sns",
        "AmazonSns\\AmazonSnsTransportFactory",
        "symfony/amazon-sns-notifier",
    ),
    (
        "spothit",
        "SpotHit\\SpotHitTransportFactory",
        "symfony/spot-hit-notifier",
    ),
    (
        "sweego",
        "Sweego\\SweegoTransportFactory",
        "symfony/sweego-notifier",
    ),
    (
        "telegram",
        "Telegram\\TelegramTransportFactory",
        "symfony/telegram-notifier",
    ),
    (
        "telnyx",
        "Telnyx\\TelnyxTransportFactory",
        "symfony/telnyx-notifier",
    ),
    (
        "termii",
        "Termii\\TermiiTransportFactory",
        "symfony/termii-notifier",
    ),
    (
        "threads",
        "Threads\\ThreadsTransportFactory",
        "symfony/threads-notifier",
    ),
    (
        "turbosms",
        "TurboSms\\TurboSmsTransportFactory",
        "symfony/turbo-sms-notifier",
    ),
    (
        "twilio",
        "Twilio\\TwilioTransportFactory",
        "symfony/twilio-notifier",
    ),
    (
        "twitter",
        "Twitter\\TwitterTransportFactory",
        "symfony/twitter-notifier",
    ),
    (
        "unifonic",
        "Unifonic\\UnifonicTransportFactory",
        "symfony/unifonic-notifier",
    ),
    (
        "vonage",
        "Vonage\\VonageTransportFactory",
        "symfony/vonage-notifier",
    ),
    (
        "whatsapp",
        "WhatsApp\\WhatsAppTransportFactory",
        "symfony/whats-app-notifier",
    ),
    (
        "yunpian",
        "Yunpian\\YunpianTransportFactory",
        "symfony/yunpian-notifier",
    ),
    (
        "zendesk",
        "Zendesk\\ZendeskTransportFactory",
        "symfony/zendesk-notifier",
    ),
    (
        "zulip",
        "Zulip\\ZulipTransportFactory",
        "symfony/zulip-notifier",
    ),
];

/// `UnsupportedSchemeException::SCHEME_TO_PACKAGE_MAP[$provider]`: the
/// bridge factory's class and its package.
pub fn bridge(provider: &str) -> Option<(String, &'static str)> {
    SCHEME_TO_PACKAGE_MAP
        .iter()
        .find(|(p, _, _)| *p == provider)
        .map(|(_, class, package)| {
            (
                format!("Symfony\\Component\\Notifier\\Bridge\\{class}"),
                *package,
            )
        })
}
