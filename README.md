<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-rs

## Purpose

The main purpose of php2rust is to support the migration of applications
built on PHP's Symfony framework to Rust. The long-term goal is to replace
all non-Rust code in those applications while preserving application behavior.

Dependencies are ported as separate projects to keep the code modular,
reduce complexity, and make each component easier to develop and maintain.

**These ports are migration components, not drop-in replacements for PHP
packages.** They provide building blocks for converting applications to Rust;
they are not intended to be installed in an existing PHP application as
package substitutes. Supported behavior is limited to each project's
documented scope.

Rust crates that behave like Symfony components, proven against Symfony
itself. They are the runtime that converted Symfony applications link
against (php2rust's planned `symfony2rust`), and they are grown component by
component from the [symfony--demo-rs](https://github.com/php2rust/symfony--demo-rs)
port, which stays their first consumer and acceptance test.

**Unofficial.** Not affiliated with or endorsed by Symfony SAS or the Symfony
project. "Symfony" is a trademark of Symfony SAS; the crate names are working
names for a private repository (see [PLAN.md](PLAN.md), decision 1).

## Status

Every crate is a documented, tested *subset*. Its README lists exactly which
contracts it supports, the PHP source each comes from, and the evidence.
Nothing outside those tables is claimed.

Tests: `cargo test --workspace --all-features` passes 5,484 tests, doctests
included, with 0 failed and 3 ignored (December 8, 2026, after
`FrameworkExtension`'s validation and form sections).

| Crate | Package | Contract |
|---|---|---|
| [`php2rs-rustfony-http-foundation`](crates/http-foundation/README.md) | `symfony/http-foundation` (+ PHP request parsing) | Query, cookie and multipart parsing; ParameterBag, InputBag, ServerBag, HeaderBag, HeaderUtils, Cookie, IpUtils, AcceptHeader; File, UploadedFile and FileBag; Request; Response, JsonResponse, RedirectResponse; PHP-FPM's superglobals, uploads and output (`sapi`) |
| [`php2rs-rustfony-routing`](crates/routing/README.md) | `symfony/routing` | Route, CompiledRoute, RouteCompiler, RouteCollection, UrlMatcher, CompiledUrlMatcher and its dumper, UrlGenerator, CompiledUrlGenerator, Router, the route loaders (PHP-file ports, YAML, glob, directory, object, container, closure, #[Route] attribute class, file, directory, PSR-4 and services loaders) and the routing configurators; typed registrations, URL escaping |
| [`php2rs-rustfony-http-kernel`](crates/http-kernel/README.md) | `symfony/http-kernel` | HttpKernel's lifecycle on Request and Response (events, exceptions, terminate), the HttpException family, RouterListener, the ArgumentResolver, the ControllerResolver, ErrorListener and ErrorController, SessionListener, the Profiler and FileProfilerStorage; the typed Axum hook subset; Logger, DebugHandlersListener |
| [`php2rs-rustfony-runtime`](crates/runtime/README.md) | `symfony/runtime` | GenericRuntime, SymfonyRuntime (options, `.env`, `--env`/`--no-debug`, argument resolvers), HttpKernelRunner, ResponseRunner, ClosureRunner, FrankenPhpWorkerRunner; the Axum adapter serving a ported kernel as nginx and PHP-FPM serve a front controller |
| [`php2rs-rustfony-ldap`](crates/ldap/README.md) | `symfony/ldap` | `Ldap`, `Entry`, the ext-ldap adapter (connection with StartTLS and SASL binds, paged queries, collections, the entry manager and its update operations), `ldap_escape()`, and with feature `security` `LdapUser`, `LdapUserProvider`, `LdapAuthenticator`, `LdapBadge`, `CheckLdapCredentialsListener` and the role fetchers; its own LDAPv3 client |
| [`php2rs-rustfony-mailer`](crates/mailer/README.md) | `symfony/mailer` | Envelopes, sent messages, the events and listeners, the null, round-robin, failover, routing, SMTP/ESMTP (TLS, STARTTLS, authenticators), sendmail and native transports, DSNs, `Transport::fromString()`, `Mailer` (message bus with feature `messenger`) |
| [`php2rs-rustfony-postal-mailer`](crates/postal-mailer/README.md) | `symfony/postal-mailer` | The Postal API transport of symfony/mailer (`PostalApiTransport`, `PostalTransportFactory`) |
| [`php2rs-rustfony-scaleway-mailer`](crates/scaleway-mailer/README.md) | `symfony/scaleway-mailer` | The Scaleway transports and webhook of symfony/mailer (`ScalewayApiTransport`, `ScalewaySmtpTransport`, `ScalewayTransportFactory`, `ScalewayRequestParser`, `ScalewayPayloadConverter`) |
| [`php2rs-rustfony-google-mailer`](crates/google-mailer/README.md) | `symfony/google-mailer` | the Gmail SMTP transport of symfony/mailer (`GmailSmtpTransport`, `GmailTransportFactory`) |
| [`php2rs-rustfony-azure-mailer`](crates/azure-mailer/README.md) | `symfony/azure-mailer` | the Azure Communication Services API transport and webhook of symfony/mailer (`AzureApiTransport`, `AzureTransportFactory`, `AzureRequestParser`, `AzurePayloadConverter`) |
| [`php2rs-rustfony-infobip-mailer`](crates/infobip-mailer/README.md) | `symfony/infobip-mailer` | the Infobip transports of symfony/mailer (`InfobipApiTransport`, `InfobipSmtpTransport`, `InfobipTransportFactory`) |
| [`php2rs-rustfony-mail-pace-mailer`](crates/mail-pace-mailer/README.md) | `symfony/mail-pace-mailer` | the MailPace transports of symfony/mailer (`MailPaceApiTransport`, `MailPaceSmtpTransport`, `MailPaceTransportFactory`) |
| [`php2rs-rustfony-sweego-mailer`](crates/sweego-mailer/README.md) | `symfony/sweego-mailer` | the Sweego transports and webhook of symfony/mailer (`SweegoApiTransport`, `SweegoSmtpTransport`, `SweegoTransportFactory`, `SweegoRequestParser`, `SweegoPayloadConverter`) |
| [`php2rs-rustfony-resend-mailer`](crates/resend-mailer/README.md) | `symfony/resend-mailer` | the Resend transports and webhook of symfony/mailer (`ResendApiTransport`, `ResendSmtpTransport`, `ResendTransportFactory`, `ResendRequestParser`, `ResendPayloadConverter`) |
| [`php2rs-rustfony-cloudflare-mailer`](crates/cloudflare-mailer/README.md) | `symfony/cloudflare-mailer` | the Cloudflare Email Sending transports of symfony/mailer (`CloudflareApiTransport`, `CloudflareSmtpTransport`, `CloudflareTransportFactory`) |
| [`php2rs-rustfony-mail-kite-mailer`](crates/mail-kite-mailer/README.md) | `symfony/mail-kite-mailer` | the MailKite transports of symfony/mailer (`MailKiteApiTransport`, `MailKiteSmtpTransport`, `MailKiteTransportFactory`) |
| [`php2rs-rustfony-puffer-post-mailer`](crates/puffer-post-mailer/README.md) | `symfony/puffer-post-mailer` | the PufferPost API transport of symfony/mailer (`PufferPostApiTransport`, `PufferPostTransportFactory`) |
| [`php2rs-rustfony-turbo-smtp-mailer`](crates/turbo-smtp-mailer/README.md) | `symfony/turbo-smtp-mailer` | the TurboSMTP transports and webhook of symfony/mailer (`TurboSmtpApiTransport`, `TurboSmtpSmtpTransport`, `TurboSmtpTransportFactory`, `TurboSmtpRequestParser`, `TurboSmtpPayloadConverter`) |
| [`php2rs-rustfony-zoho-cpaas-mailer`](crates/zoho-cpaas-mailer/README.md) | `symfony/zoho-cpaas-mailer` | the Zoho CPaaS (formerly ZeptoMail) transports of symfony/mailer (`ZohoCpaasApiTransport`, `ZohoCpaasSmtpTransport`, `ZohoCpaasTransportFactory`) |
| [`php2rs-rustfony-mailomat-mailer`](crates/mailomat-mailer/README.md) | `symfony/mailomat-mailer` | the Mailomat transports and webhook of symfony/mailer (`MailomatApiTransport`, `MailomatSmtpTransport`, `MailomatTransportFactory`, `MailomatRequestParser`, `MailomatPayloadConverter`) |
| [`php2rs-rustfony-brevo-mailer`](crates/brevo-mailer/README.md) | `symfony/brevo-mailer` | the Brevo transports and webhook of symfony/mailer (`BrevoApiTransport`, `BrevoSmtpTransport`, `BrevoTransportFactory`, `BrevoRequestParser`, `BrevoPayloadConverter`) |
| [`php2rs-rustfony-mailer-send-mailer`](crates/mailer-send-mailer/README.md) | `symfony/mailer-send-mailer` | the MailerSend transports and webhook |
| [`php2rs-rustfony-postmark-mailer`](crates/postmark-mailer/README.md) | `symfony/postmark-mailer` | the Postmark transports and webhook |
| [`php2rs-rustfony-mailgun-mailer`](crates/mailgun-mailer/README.md) | `symfony/mailgun-mailer` | the Mailgun transports and webhook |
| [`php2rs-rustfony-mailjet-mailer`](crates/mailjet-mailer/README.md) | `symfony/mailjet-mailer` | the Mailjet transports and webhook |
| [`php2rs-rustfony-mailtrap-mailer`](crates/mailtrap-mailer/README.md) | `symfony/mailtrap-mailer` | the Mailtrap transports and webhook |
| [`php2rs-rustfony-sendgrid-mailer`](crates/sendgrid-mailer/README.md) | `symfony/sendgrid-mailer` | the Sendgrid transports, suppression group header and webhook |
| [`php2rs-rustfony-aha-send-mailer`](crates/aha-send-mailer/README.md) | `symfony/aha-send-mailer` | the `AhaSend` transports and webhook |
| [`php2rs-rustfony-amazon-mailer`](crates/amazon-mailer/README.md) | `symfony/amazon-mailer` | the Amazon SES transports (API, HTTP and SMTP) on the Rust port of async-aws/ses |
| [`php2rs-rustfony-mailchimp-mailer`](crates/mailchimp-mailer/README.md) | `symfony/mailchimp-mailer` | the Mandrill transports and the Mailchimp webhook |
| [`php2rs-rustfony-microsoft-graph-mailer`](crates/microsoft-graph-mailer/README.md) | `symfony/microsoft-graph-mailer` | the Microsoft Graph transport |
| [`php2rs-rustfony-facebook-page-notifier`](crates/facebook-page-notifier/README.md) | `symfony/facebook-page-notifier` | the Facebook Page chat transport |
| [`php2rs-rustfony-instagram-notifier`](crates/instagram-notifier/README.md) | `symfony/instagram-notifier` | the Instagram chat transport (image feed posts and Reels) |
| [`php2rs-rustfony-microsoft-teams-notifier`](crates/microsoft-teams-notifier/README.md) | `symfony/microsoft-teams-notifier` | the `MicrosoftTeams` chat transport |
| [`php2rs-rustfony-mime`](crates/mime/README.md) | `symfony/mime` | MimeTypes and its guessers (the `file` command, and finfo on a pure-Rust libmagic); encoders, headers, parts, `Message` and `Email` |
| [`php2rs-rustfony-object-mapper`](crates/object-mapper/README.md) | `symfony/object-mapper` | Object to object mapping with `#[Map]` (targets, sources, conditions, transforms, class maps, lazy nested objects), the conditions, `MapCollection`, `ReverseMappingPass` (feature `dependency-injection`), and the small PHP class runtime the mapped objects live in |
| [`php2rs-rustfony-process`](crates/process/README.md) | `symfony/process` | Child processes: `Process` (array and shell command lines, run/start/wait, callbacks, incremental output and iterators, inputs and `InputStream`, timeouts, signals, TTY/PTY, environment), `ExecutableFinder`, `PhpExecutableFinder`, the Messenger `RunProcessMessage` handler and the exceptions |
| [`php2rs-rustfony-scheduler`](crates/scheduler/README.md) | `symfony/scheduler` | Recurring messages and their triggers (periodical, cron with hashed expressions, callback, jitter, excluded times), `Schedule`, the `Checkpoint` shared by workers through a lock and a cache, `MessageGenerator`, `Scheduler` with its events, the Messenger transport and event listener, the trigger normalizer, `AddScheduleMessengerPass` and `debug:scheduler` |
| [`php2rs-rustfony-json-path`](crates/json-path/README.md) | `symfony/json-path` | `JsonCrawler` (RFC 9535 queries over a JSON string or a stream, the stream reduced to the part a query needs with json-streamer's splitter, node and regex budgets), `JsonPath` (the query builder), the tokenizer, custom functions (`FunctionsProvider`, `FunctionReturnType`), `JsonPathCrawler`, and the PHPUnit assertions (`test` module) |
| [`php2rs-rustfony-json-schema`](crates/json-schema/README.md) | `symfony/json-schema` | The JSON Schema of the types of an application (JSON Schema 2020-12, OpenAPI 3.0 and 3.1): `SchemaGenerator` with generic classes and shared definitions, the parameters of a function, `#[JsonSchemaConstraint]`, and the keywords from the serializer's mapping and the validator's constraints as build features |
| [`php2rs-rustfony-key-management`](crates/key-management/README.md) | `symfony/key-management` | Encryption with the keys of a KMS or of the application (AES-256-GCM, XChaCha20-Poly1305, sealed boxes), envelope encryption, data keys and their stores, blind indexes, DSN factories, the console commands and the profiler data as build features |
| [`php2rs-rustfony-aws-key-management`](crates/aws-key-management/README.md) | `symfony/aws-key-management` | the AWS KMS client |
| [`php2rs-rustfony-azure-keyvault-key-management`](crates/azure-keyvault-key-management/README.md) | `symfony/azure-keyvault-key-management` | the Azure Key Vault and Managed HSM client |
| [`php2rs-rustfony-google-cloud-key-management`](crates/google-cloud-key-management/README.md) | `symfony/google-cloud-key-management` | the Google Cloud KMS client |
| [`php2rs-rustfony-hashicorp-vault-key-management`](crates/hashicorp-vault-key-management/README.md) | `symfony/hashicorp-vault-key-management` | the client of HashiCorp Vault's Transit engine |
| [`php2rs-rustfony-kmip-key-management`](crates/kmip-key-management/README.md) | `symfony/kmip-key-management` | the client of KMIP servers |
| [`php2rs-rustfony-scaleway-key-management`](crates/scaleway-key-management/README.md) | `symfony/scaleway-key-management` | the Scaleway Key Manager client |
| [`php2rs-rustfony-doctrine-dbal-key-management`](crates/doctrine-dbal-key-management/README.md) | `symfony/doctrine-dbal-key-management` | the data key store in a table and the encrypted column types of doctrine/dbal |
| [`php2rs-rustfony-doctrine-orm-key-management`](crates/doctrine-orm-key-management/README.md) | `symfony/doctrine-orm-key-management` | encrypted columns and blind indexes of doctrine/orm entities |
| [`php2rs-rustfony-flysystem-key-management`](crates/flysystem-key-management/README.md) | `symfony/flysystem-key-management` | the local KMS backends with keys in a Flysystem storage (a trait that the application implements) |
| [`php2rs-rustfony-json-streamer`](crates/json-streamer/README.md) | `symfony/json-streamer` | JSON streams: JsonStreamWriter and JsonStreamReader (they run the data model; dates, numbers and uids as value objects), the generated PHP files, the cache warmer and the compiler passes |
| [`php2rs-rustfony-notifier`](crates/notifier/README.md) | `symfony/notifier` | Notifications, the chat, SMS, push, desktop, e-mail (feature `mailer`) and browser (feature `http-foundation`) channels, the channel policy, `Notifier`, `Chatter` and `Texter`, the messages, DSNs, the null, failover and round-robin transports, `Transports`, the events, the listeners, the test constraints, and the bridges' shared transport and factory test cases (feature `http-client`: the transports' HTTP client) |
| [`php2rs-rustfony-all-my-sms-notifier`](crates/all-my-sms-notifier/README.md) | `symfony/all-my-sms-notifier` | the AllMySms SMS transport |
| [`php2rs-rustfony-amazon-sns-notifier`](crates/amazon-sns-notifier/README.md) | `symfony/amazon-sns-notifier` | the Amazon SNS transport, on the Rust port of async-aws/sns |
| [`php2rs-rustfony-bandwidth-notifier`](crates/bandwidth-notifier/README.md) | `symfony/bandwidth-notifier` | the Bandwidth SMS transport |
| [`php2rs-rustfony-bluesky-notifier`](crates/bluesky-notifier/README.md) | `symfony/bluesky-notifier` | the `Bluesky` chat transport |
| [`php2rs-rustfony-brevo-notifier`](crates/brevo-notifier/README.md) | `symfony/brevo-notifier` | the Brevo SMS transport |
| [`php2rs-rustfony-chatwork-notifier`](crates/chatwork-notifier/README.md) | `symfony/chatwork-notifier` | the Chatwork chat transport |
| [`php2rs-rustfony-click-send-notifier`](crates/click-send-notifier/README.md) | `symfony/click-send-notifier` | the ClickSend SMS transport |
| [`php2rs-rustfony-clickatell-notifier`](crates/clickatell-notifier/README.md) | `symfony/clickatell-notifier` | the Clickatell SMS transport |
| [`php2rs-rustfony-contact-everyone-notifier`](crates/contact-everyone-notifier/README.md) | `symfony/contact-everyone-notifier` | the Contact Everyone SMS transport |
| [`php2rs-rustfony-discord-notifier`](crates/discord-notifier/README.md) | `symfony/discord-notifier` | the Discord webhook and bot chat transports |
| [`php2rs-rustfony-engagespot-notifier`](crates/engagespot-notifier/README.md) | `symfony/engagespot-notifier` | the Engagespot push transport |
| [`php2rs-rustfony-esendex-notifier`](crates/esendex-notifier/README.md) | `symfony/esendex-notifier` | the Esendex SMS transport |
| [`php2rs-rustfony-expo-notifier`](crates/expo-notifier/README.md) | `symfony/expo-notifier` | the Expo push transport |
| [`php2rs-rustfony-fake-chat-notifier`](crates/fake-chat-notifier/README.md) | `symfony/fake-chat-notifier` | the `FakeChat` e-mail and logger transports |
| [`php2rs-rustfony-fake-sms-notifier`](crates/fake-sms-notifier/README.md) | `symfony/fake-sms-notifier` | the `FakeSms` e-mail and logger transports |
| [`php2rs-rustfony-firebase-notifier`](crates/firebase-notifier/README.md) | `symfony/firebase-notifier` | the Firebase push transport |
| [`php2rs-rustfony-forty-six-elks-notifier`](crates/forty-six-elks-notifier/README.md) | `symfony/forty-six-elks-notifier` | the 46elks SMS transport |
| [`php2rs-rustfony-free-mobile-notifier`](crates/free-mobile-notifier/README.md) | `symfony/free-mobile-notifier` | the Free Mobile SMS transport |
| [`php2rs-rustfony-gateway-api-notifier`](crates/gateway-api-notifier/README.md) | `symfony/gateway-api-notifier` | the `GatewayAPI` SMS transport |
| [`php2rs-rustfony-go-ip-notifier`](crates/go-ip-notifier/README.md) | `symfony/go-ip-notifier` | the `GoIP` SMS gateway transport |
| [`php2rs-rustfony-google-chat-notifier`](crates/google-chat-notifier/README.md) | `symfony/google-chat-notifier` | the Google Chat transport |
| [`php2rs-rustfony-infobip-notifier`](crates/infobip-notifier/README.md) | `symfony/infobip-notifier` | the Infobip SMS transport |
| [`php2rs-rustfony-iqsms-notifier`](crates/iqsms-notifier/README.md) | `symfony/iqsms-notifier` | the Iqsms SMS transport |
| [`php2rs-rustfony-isendpro-notifier`](crates/isendpro-notifier/README.md) | `symfony/isendpro-notifier` | the `iSendPro` SMS transport |
| [`php2rs-rustfony-joli-notif-notifier`](crates/joli-notif-notifier/README.md) | `symfony/joli-notif-notifier` | the `JoliNotif` desktop transport |
| [`php2rs-rustfony-kaz-info-teh-notifier`](crates/kaz-info-teh-notifier/README.md) | `symfony/kaz-info-teh-notifier` | the `KazInfoTeh` SMS transport |
| [`php2rs-rustfony-light-sms-notifier`](crates/light-sms-notifier/README.md) | `symfony/light-sms-notifier` | the `LightSms` SMS transport |
| [`php2rs-rustfony-line-bot-notifier`](crates/line-bot-notifier/README.md) | `symfony/line-bot-notifier` | the LINE bot chat transport |
| [`php2rs-rustfony-line-notify-notifier`](crates/line-notify-notifier/README.md) | `symfony/line-notify-notifier` | the LINE Notify chat transport |
| [`php2rs-rustfony-linked-in-notifier`](crates/linked-in-notifier/README.md) | `symfony/linked-in-notifier` | the `LinkedIn` chat transport |
| [`php2rs-rustfony-lox24-notifier`](crates/lox24-notifier/README.md) | `symfony/lox24-notifier` | the `LOX24` SMS transport and webhook |
| [`php2rs-rustfony-mailjet-notifier`](crates/mailjet-notifier/README.md) | `symfony/mailjet-notifier` | the `Mailjet` SMS transport |
| [`php2rs-rustfony-mastodon-notifier`](crates/mastodon-notifier/README.md) | `symfony/mastodon-notifier` | the `Mastodon` chat transport |
| [`php2rs-rustfony-matrix-notifier`](crates/matrix-notifier/README.md) | `symfony/matrix-notifier` | the `Matrix` chat transport |
| [`php2rs-rustfony-mattermost-notifier`](crates/mattermost-notifier/README.md) | `symfony/mattermost-notifier` | the `Mattermost` chat transport |
| [`php2rs-rustfony-message-bird-notifier`](crates/message-bird-notifier/README.md) | `symfony/message-bird-notifier` | the `MessageBird` SMS transport |
| [`php2rs-rustfony-message-media-notifier`](crates/message-media-notifier/README.md) | `symfony/message-media-notifier` | the `MessageMedia` SMS transport |
| [`php2rs-rustfony-mobyt-notifier`](crates/mobyt-notifier/README.md) | `symfony/mobyt-notifier` | the `Mobyt` SMS transport |
| [`php2rs-rustfony-novu-notifier`](crates/novu-notifier/README.md) | `symfony/novu-notifier` | the `Novu` push transport |
| [`php2rs-rustfony-ntfy-notifier`](crates/ntfy-notifier/README.md) | `symfony/ntfy-notifier` | the `Ntfy` push transport |
| [`php2rs-rustfony-octopush-notifier`](crates/octopush-notifier/README.md) | `symfony/octopush-notifier` | the `Octopush` SMS transport |
| [`php2rs-rustfony-one-signal-notifier`](crates/one-signal-notifier/README.md) | `symfony/one-signal-notifier` | the `OneSignal` push transport |
| [`php2rs-rustfony-orange-sms-notifier`](crates/orange-sms-notifier/README.md) | `symfony/orange-sms-notifier` | the `OrangeSms` SMS transport |
| [`php2rs-rustfony-ovh-cloud-notifier`](crates/ovh-cloud-notifier/README.md) | `symfony/ovh-cloud-notifier` | the `OvhCloud` SMS transport |
| [`php2rs-rustfony-pager-duty-notifier`](crates/pager-duty-notifier/README.md) | `symfony/pager-duty-notifier` | the `PagerDuty` push transport |
| [`php2rs-rustfony-plivo-notifier`](crates/plivo-notifier/README.md) | `symfony/plivo-notifier` | the `Plivo` SMS transport |
| [`php2rs-rustfony-prelude-notifier`](crates/prelude-notifier/README.md) | `symfony/prelude-notifier` | the `Prelude` SMS transport |
| [`php2rs-rustfony-primotexto-notifier`](crates/primotexto-notifier/README.md) | `symfony/primotexto-notifier` | the `Primotexto` SMS transport |
| [`php2rs-rustfony-pushover-notifier`](crates/pushover-notifier/README.md) | `symfony/pushover-notifier` | the `Pushover` push transport |
| [`php2rs-rustfony-pushy-notifier`](crates/pushy-notifier/README.md) | `symfony/pushy-notifier` | the `Pushy` push transport |
| [`php2rs-rustfony-redlink-notifier`](crates/redlink-notifier/README.md) | `symfony/redlink-notifier` | the `Redlink` SMS transport |
| [`php2rs-rustfony-ring-central-notifier`](crates/ring-central-notifier/README.md) | `symfony/ring-central-notifier` | the `RingCentral` SMS transport |
| [`php2rs-rustfony-rocket-chat-notifier`](crates/rocket-chat-notifier/README.md) | `symfony/rocket-chat-notifier` | the `RocketChat` chat transport |
| [`php2rs-rustfony-sendberry-notifier`](crates/sendberry-notifier/README.md) | `symfony/sendberry-notifier` | the `Sendberry` SMS transport |
| [`php2rs-rustfony-sevenio-notifier`](crates/sevenio-notifier/README.md) | `symfony/sevenio-notifier` | the `seven.io` SMS transport |
| [`php2rs-rustfony-simple-textin-notifier`](crates/simple-textin-notifier/README.md) | `symfony/simple-textin-notifier` | the `SimpleTexting` SMS transport |
| [`php2rs-rustfony-sinch-notifier`](crates/sinch-notifier/README.md) | `symfony/sinch-notifier` | the `Sinch` SMS transport |
| [`php2rs-rustfony-sipgate-notifier`](crates/sipgate-notifier/README.md) | `symfony/sipgate-notifier` | the `Sipgate` SMS transport |
| [`php2rs-rustfony-slack-notifier`](crates/slack-notifier/README.md) | `symfony/slack-notifier` | the `Slack` chat transport |
| [`php2rs-rustfony-sms-biuras-notifier`](crates/sms-biuras-notifier/README.md) | `symfony/sms-biuras-notifier` | the `SmsBiuras` SMS transport |
| [`php2rs-rustfony-sms-factor-notifier`](crates/sms-factor-notifier/README.md) | `symfony/sms-factor-notifier` | the `SMSFactor` SMS transport |
| [`php2rs-rustfony-sms-proxima-notifier`](crates/sms-proxima-notifier/README.md) | `symfony/sms-proxima-notifier` | the SMS Proxima texter transport |
| [`php2rs-rustfony-sms-sluzba-notifier`](crates/sms-sluzba-notifier/README.md) | `symfony/sms-sluzba-notifier` | the `sms-sluzba.cz` SMS transport |
| [`php2rs-rustfony-smsapi-notifier`](crates/smsapi-notifier/README.md) | `symfony/smsapi-notifier` | the `Smsapi` SMS transport |
| [`php2rs-rustfony-smsbox-notifier`](crates/smsbox-notifier/README.md) | `symfony/smsbox-notifier` | the `Smsbox` SMS transport |
| [`php2rs-rustfony-smsc-notifier`](crates/smsc-notifier/README.md) | `symfony/smsc-notifier` | the `SMSC` SMS transport |
| [`php2rs-rustfony-smsense-notifier`](crates/smsense-notifier/README.md) | `symfony/smsense-notifier` | the `SMSense` SMS transport |
| [`php2rs-rustfony-smsmode-notifier`](crates/smsmode-notifier/README.md) | `symfony/smsmode-notifier` | the `Smsmode` SMS transport |
| [`php2rs-rustfony-spot-hit-notifier`](crates/spot-hit-notifier/README.md) | `symfony/spot-hit-notifier` | the `SpotHit` SMS transport |
| [`php2rs-rustfony-sweego-notifier`](crates/sweego-notifier/README.md) | `symfony/sweego-notifier` | the `Sweego` SMS transport and webhook |
| [`php2rs-rustfony-telegram-notifier`](crates/telegram-notifier/README.md) | `symfony/telegram-notifier` | the `Telegram` chat transport |
| [`php2rs-rustfony-telnyx-notifier`](crates/telnyx-notifier/README.md) | `symfony/telnyx-notifier` | the `Telnyx` SMS transport |
| [`php2rs-rustfony-termii-notifier`](crates/termii-notifier/README.md) | `symfony/termii-notifier` | the `Termii` SMS transport |
| [`php2rs-rustfony-threads-notifier`](crates/threads-notifier/README.md) | `symfony/threads-notifier` | the Threads chat transport |
| [`php2rs-rustfony-turbo-sms-notifier`](crates/turbo-sms-notifier/README.md) | `symfony/turbo-sms-notifier` | the `TurboSMS` SMS transport |
| [`php2rs-rustfony-twitter-notifier`](crates/twitter-notifier/README.md) | `symfony/twitter-notifier` | the `Twitter` chat transport |
| [`php2rs-rustfony-twilio-notifier`](crates/twilio-notifier/README.md) | `symfony/twilio-notifier` | the `Twilio` SMS transport and webhook |
| [`php2rs-rustfony-unifonic-notifier`](crates/unifonic-notifier/README.md) | `symfony/unifonic-notifier` | the `Unifonic` SMS transport |
| [`php2rs-rustfony-vonage-notifier`](crates/vonage-notifier/README.md) | `symfony/vonage-notifier` | the `Vonage` SMS transport and webhook |
| [`php2rs-rustfony-whats-app-notifier`](crates/whats-app-notifier/README.md) | `symfony/whats-app-notifier` | the `WhatsApp` Cloud API chat transport |
| [`php2rs-rustfony-yunpian-notifier`](crates/yunpian-notifier/README.md) | `symfony/yunpian-notifier` | the `Yunpian` SMS transport |
| [`php2rs-rustfony-zendesk-notifier`](crates/zendesk-notifier/README.md) | `symfony/zendesk-notifier` | the `Zendesk` chat transport |
| [`php2rs-rustfony-zulip-notifier`](crates/zulip-notifier/README.md) | `symfony/zulip-notifier` | the `Zulip` chat transport |
| [`php2rs-rustfony-workflow`](crates/workflow/README.md) | `symfony/workflow` | Workflows and state machines: `Definition`, `Marking`, arcs with weights, the guard and transition events, transition blockers, `MethodMarkingStore`, `Registry`, the validators, `AuditTrailListener`, the listener attributes, the Graphviz, Mermaid and PlantUML dumpers, `GuardListener` (feature `security`), `TraceableWorkflow`, `ListenerExtractor`, the compiler passes and run-time constructors (feature `dependency-injection`), `WorkflowDataCollector` (feature `data-collector`), `workflow:dump` (feature `console`) |
| [`php2rs-rustfony-semaphore`](crates/semaphore/README.md) | `symfony/semaphore` | `Key` (limit and weight), `Semaphore` and `SemaphoreFactory`, the Redis store (upstream's Lua scripts over symfony/cache's Redis clients and Predis), `LockStore` (a semaphore made of symfony/lock locks, feature `lock`), `StoreFactory`, `SemaphoreKeyNormalizer` (feature `serializer`) |
| [`php2rs-rustfony-amazon-dynamo-db-lock`](crates/amazon-dynamo-db-lock/README.md) | `symfony/amazon-dynamo-db-lock` | The Amazon DynamoDB lock store (`DynamoDbStore`) of symfony/lock, on the Rust port of async-aws/dynamo-db |
| [`php2rs-rustfony-remote-event`](crates/remote-event/README.md) | `symfony/remote-event` | `RemoteEvent` and its mailer and SMS events, `ConsumerInterface`, `PayloadConverterInterface`, `ConsumeRemoteEventMessage` and `ConsumeRemoteEventHandler` (a bus handler that finds the consumer of the event type in a container) |
| [`php2rs-rustfony-webhook`](crates/webhook/README.md) | `symfony/webhook` | Receiving webhooks (`RequestParser` with HMAC signatures, `AbstractRequestParser`, `WebhookController`, which dispatches `ConsumeRemoteEventMessage`s) and sending them (`Transport`, the header, signature and JSON body configurators, `SendWebhookHandler`); the request parser test case helper |
| [`php2rs-rustfony-redis-messenger`](crates/redis-messenger/README.md) | `symfony/redis-messenger` | The Redis Streams transport of symfony/messenger (`Connection` with delayed messages, claims of abandoned messages, batches in pipelines, Sentinel and cluster DSNs; `RedisTransport`, its receiver, sender and factory) on symfony-cache's Redis client |
| [`php2rs-rustfony-doctrine-messenger`](crates/doctrine-messenger/README.md) | `symfony/doctrine-messenger` | The Doctrine DBAL transport of symfony/messenger (`Connection` with delayed messages, batches, redelivery and keepalive; `PostgreSqlConnection` with LISTEN/NOTIFY; `DoctrineInbox`; the receiver, sender, transport, factory and `PostgreSqlNotifyOnIdleListener`) on the doctrine/dbal port |
| [`php2rs-rustfony-amazon-sqs-messenger`](crates/amazon-sqs-messenger/README.md) | `symfony/amazon-sqs-messenger` | The Amazon SQS transport of symfony/messenger (`Connection`, `AmazonSqsTransport`, its receiver, sender, stamps (also of fair queues), factory and `AddFifoStampMiddleware`) on the Rust port of async-aws/sqs |
| [`php2rs-rustfony-amqp-messenger`](crates/amqp-messenger/README.md) | `symfony/amqp-messenger` | The AMQP (RabbitMQ) transport of symfony/messenger (`Connection` with delay and retry queues, publisher confirms, long-lived consumers and heartbeats; `AmqpTransport`, its receiver, sender, stamps and factory) on a small ext-amqp layer over the lapin client |
| [`php2rs-rustfony-beanstalkd-messenger`](crates/beanstalkd-messenger/README.md) | `symfony/beanstalkd-messenger` | The Beanstalkd transport of symfony/messenger (`Connection` with reconnect and keepalive; `BeanstalkdTransport`, its receiver, sender, stamps and factory) on the Rust port of pda/pheanstalk |
| [`php2rs-rustfony-amp-sql-messenger`](crates/amp-sql-messenger/README.md) | `symfony/amp-sql-messenger` | The SQL transport of symfony/messenger without the Doctrine configuration (`Connection` over SQLite, MySQL and PostgreSQL backends with a connection pool; `AmpSqlTransport`, its receiver, sender, stamp and factory) on the drivers of the doctrine/dbal port |
| [`php2rs-rustfony-mongodb-messenger`](crates/mongodb-messenger/README.md) | `symfony/mongodb-messenger` | The MongoDB transport of symfony/messenger (`Connection` with delayed messages, batches, redelivery, keepalive and sessions; `MongoDbTransport`, its receiver, sender, stamps and factory) on the workspace's MongoDB client |
| [`php2rs-rustfony-psr-http-message-bridge`](crates/psr-http-message-bridge/README.md) | `symfony/psr-http-message-bridge` | `PsrHttpFactory` (HttpFoundation requests and responses to PSR-7 ones, over nyholm/psr7 or other PSR-17 factories), `HttpFoundationFactory` (PSR-7 to HttpFoundation, with the bridge's `UploadedFile`), `PsrServerRequestResolver` and `PsrResponseListener` (feature `http-kernel`) |
| [`php2rs-rustfony-config`](crates/config/README.md) | `symfony/config` | Definition, Builder, dumpers, XmlUtils, loaders, resources, ConfigCache |
| `symfony-console` | `symfony/console` | The Yaml and Dotenv commands use the [workspace Console crate](crates/console) |
| [`php2rs-rustfony-process-dependency-injection`](crates/process-dependency-injection/README.md) | `symfony/process` (`ProcessBundle`) | ProcessBundle with its configuration, and the container constructor of RunProcessMessageHandler |
| [`php2rs-rustfony-rate-limiter-dependency-injection`](crates/rate-limiter-dependency-injection/README.md) | `symfony/rate-limiter` (`RateLimiterBundle`) | RateLimiterBundle with its configuration, `DefaultLockFactoryPass`, and the container constructors of the limiter factories and storages |
| [`php2rs-rustfony-console-dependency-injection`](crates/console-dependency-injection/README.md) | `symfony/console` (`DependencyInjection/`) | AddConsoleCommandPass, ConsoleArgumentValueResolverPass, RegisterCommandArgumentLocatorsPass, RemoveEmptyCommandArgumentLocatorsPass, ConsoleBundle |
| [`php2rs-rustfony-framework-bundle`](crates/framework-bundle/README.md) | `symfony/framework-bundle` | The bundle's own compiler passes (`DependencyInjection\Compiler\*` but JsonPathPass, PhpConfigReferenceDumpPass and ContainerBuilderDebugDumpPass; VirtualRequestStackPass), `Console\Application`, SuggestMissingPackageSubscriber, the `cache:pool:*` commands, `debug:router`, `debug:container`, `debug:autowiring`, `lint:container`, `debug:config`, `config:dump-reference`, the route and container descriptors |
| [`php2rs-rustfony-twig-bundle`](crates/twig-bundle/README.md) | `symfony/twig-bundle` | TwigBundle, its service files (`Resources/config/*.php`), the `twig` configuration tree, TwigExtension and the compiler passes |
| [`php2rs-rustfony-twig-bridge`](crates/twig-bridge/README.md) | `symfony/twig-bridge` | `AppVariable`, `UndefinedCallableHandler`, the Form (with `TwigRendererEngine` and all the compiled form themes), HttpFoundation, ImportMap, Profiler, Dump, Expression, HtmlSanitizer, Routing, Security, LogoutUrl, Stopwatch, WebLink and Workflow extensions, `TwigErrorRenderer`, the `#[Template]` attribute and its listener, the `debug:twig` and `lint:twig` commands, the `Twig` constraint, the `TwigExtractor`, `TemplatedEmail`, `NotificationEmail` and `BodyRenderer`, on php2rust's Twig port |
| [`php2rs-rustfony-translation`](crates/translation/README.md) | `symfony/translation` | MessageCatalogue, XLIFF and Qt loaders |
| [`php2rs-rustfony-loco-translation-provider`](crates/loco-translation-provider/README.md) | `symfony/loco-translation-provider` | the `Loco` translation provider |
| [`php2rs-rustfony-crowdin-translation-provider`](crates/crowdin-translation-provider/README.md) | `symfony/crowdin-translation-provider` | the `Crowdin` translation provider |
| [`php2rs-rustfony-lokalise-translation-provider`](crates/lokalise-translation-provider/README.md) | `symfony/lokalise-translation-provider` | the `Lokalise` translation provider |
| [`php2rs-rustfony-phrase-translation-provider`](crates/phrase-translation-provider/README.md) | `symfony/phrase-translation-provider` | the `Phrase` translation provider |
| [`php2rs-rustfony-po-editor-translation-provider`](crates/po-editor-translation-provider/README.md) | `symfony/po-editor-translation-provider` | the `POEditor` translation provider |
| [`php2rs-rustfony-validator`](crates/validator/README.md), [`php2rs-rustfony-translation-contracts`](crates/translation-contracts/README.md), [`php2rs-call-stack`](crates/php-call-stack/README.md), [`php2rs-xml-document-type`](crates/php-xml-document-type/README.md) | `symfony/validator`, `symfony/translation-contracts` | Constraint, violations and their list, the violation builder, the execution context, the constraint validator test case; NotNull, IsNull, Blank, NotBlank, IsTrue, IsFalse, Valid, Callback, Length, All, Collection, Required, Optional, Range, the comparison constraints (LessThan, GreaterThan, EqualTo, IdenticalTo, Positive, Negative, DivisibleBy and the others), Type, Count, Choice, Regex, Email (HTML5 modes; strict mode with feature `email-strict`), Luhn, CardScheme, Iban, Isbn, Issn, Isin, Uuid, Ulid, Hostname, Url, Ip, Cidr, MacAddress, CssColor, Date, Time, Week, Json, Unique, Sequentially, AtLeastOneOf, Country, Language, Currency, Bic, Timezone, Locale, Expression, ExpressionSyntax, When, File, Image, Video, NotCompromisedPassword, PasswordStrength, Xml, Yaml, WordCount, Charset, DateTime, NoSuspiciousCharacters, Compound (and `CompoundConstraintTestCase`); class metadata, the lazy-loading metadata factory, `LoaderChain`, `StaticMethodLoader`, `AttributeLoader` (attributes declared as data), the YAML and XML file loaders; `ValidatorBuilder` and `Validation`; the recursive validator; the compiler passes and `ContainerConstraintValidatorFactory` (feature `dependency-injection`); `PropertyInfoLoader` (feature `property-info`). `TranslatorTrait` (parameters and plural forms). Recursion as deep as the data, on stack from the heap (`with_room()`, also used by symfony-serializer) |
| [`php2rs-rustfony-string`](crates/string/README.md) | `symfony/string` | Byte, code point and Unicode strings, LazyString, inflectors, AsciiSlugger |
| [`php2rs-icu-transliterator`](crates/icu-transliterator/README.md) | none (ext-intl) | `Transliterator::create()` and `transliterate()` on ICU4X with CLDR's transform rules |
| [`php2rs-rustfony-password-hasher`](crates/password-hasher/README.md) | `symfony/password-hasher` | Native (bcrypt, Argon2), sodium, PBKDF2, message digest, plaintext and migrating hashers, PasswordHasherFactory, UserPasswordHasher, the `security:hash-password` command (feature `console`) |
| [`php2rs-rustfony-filesystem`](crates/filesystem/README.md) | `symfony/filesystem` | Filesystem and Path (local paths and `file://`) |
| [`php2rs-rustfony-html-sanitizer`](crates/html-sanitizer/README.md), [`php2rs-dom-html5`](crates/php-html5/README.md) | `symfony/html-sanitizer` | HtmlSanitizer, HtmlSanitizerConfig, NativeParser (the HTML5 tree of PHP 8.4's `Dom\HTMLDocument`, on html5ever), DomVisitor, the URL, meta refresh and link target attribute sanitizers, UrlSanitizer with the part of league/uri it calls |
| [`php2rs-rustfony-event-dispatcher`](crates/event-dispatcher/README.md), [contracts](crates/event-dispatcher-contracts/README.md) | `symfony/event-dispatcher` | Dispatcher, listeners, subscribers |
| [`php2rs-rustfony-cache`](crates/cache/README.md) | `symfony/cache` | CacheItem, ArrayAdapter (deep copies, max lifetime, max items, sub-namespaces), NullAdapter, PhpArrayAdapter, AbstractAdapter, PhpFilesAdapter (the system cache), FilesystemAdapter, DefaultMarshaller and TagAwareAdapter |
| [`php2rs-rustfony-service-contracts`](crates/service-contracts/README.md) | `symfony/service-contracts` | ResetInterface, ServiceSubscriberInterface, ServiceProviderInterface, ServiceCollectionInterface, ContainerProviderInterface, the Required and SubscribedService attributes (the traits are in `php2rs-rustfony-dependency-injection`) |
| [`php2rs-rustfony-cache-contracts`](crates/cache-contracts/README.md) | `symfony/cache-contracts` | ItemInterface, CacheInterface, TagAwareCacheInterface, NamespacedPoolInterface, CacheTrait's `get()` with early expiration |
| `twig`, `twig-integration` | `twig/twig` | Moved on November 27 to [php2rust/twigphp--Twig-rs](https://github.com/php2rust/twigphp--Twig-rs) (packages `php2rust-twig`, library name `twig`, and `php2rust-twig-integration`), with their history, recorders and parity manifests |
| `doctrine-dbal` | `doctrine/dbal` | Moved on November 26 to [php2rust/doctrine--dbal-rs](https://github.com/php2rust/doctrine--dbal-rs) (package `php2rust-doctrine-dbal`), with its history, recorders and parity manifest |
| — | `doctrine/orm` | Ported in [php2rust/doctrine--orm-rs](https://github.com/php2rust/doctrine--orm-rs), which holds its parity manifests; the all-pending ORM manifest kept here until that port started was removed on December 3 |
| [`php2rs-rustfony-error-handler`](crates/error-handler/README.md) | `symfony/error-handler` | ErrorHandler (on a per-thread model of PHP's error functions), BufferingLogger, the error enhancers, FlattenException, FileLinkFormatter, HtmlErrorRenderer and CliErrorRenderer (no PHP stack traces), `error:dump`; not yet DebugClassLoader |
| [`php2rs-rustfony-browser-kit`](crates/browser-kit/README.md) | `symfony/browser-kit` | AbstractBrowser over a client (URIs, server parameters, cookies, history, redirects, meta refresh, links and forms), Cookie, CookieJar, History, Request, Response, the test constraints |
| [`php2rs-rustfony-browser-kit-http-browser`](crates/browser-kit-http-browser/README.md) | `symfony/browser-kit` | HttpBrowser over an HttpClient (headers, cookies, form, raw and multipart bodies) |
| [`php2rs-rustfony-monolog-bridge`](crates/monolog-bridge/README.md) | `symfony/monolog-bridge` | ConsoleFormatter, VarDumperFormatter, HttpCodeActivationStrategy, the processors (Debug, ConsoleCommand, Route, Token, SwitchUserToken, Web) and the handlers (Console, ChromePhp, FirePHP, ElasticsearchLogstash, Mailer, Notifier, ServerLog), the `server:log` command (ServerLogCommand) |
| [`php2rs-rustfony-http-client`](crates/http-client/README.md), [contracts](crates/http-client-contracts/README.md) | `symfony/http-client` | `HttpClientTrait` (option checks, URL parsing and resolution, bodies), HttpOptions, Dechunker, `MockHttpClient` with `MockResponse` and `JsonMockResponse`, the response event loop, chunks and exceptions; `OPTIONS_DEFAULTS` and the contract interfaces; `NativeHttpClient` (own port of PHP's `http://` wrapper, rustls), `CurlHttpClient` (libcurl through the `curl` crate), `ScopingHttpClient`, `HttpClient::create()`, `toStream()` and `StreamWrapper`, `AsyncResponse` and `AsyncDecoratorTrait`, `NoPrivateNetworkHttpClient`, `DnsResolvingHttpClient`, `RetryableHttpClient`, `TraceableHttpClient`, `EventSourceHttpClient`, `UriTemplateHttpClient`, `HarFileResponseFactory`, `HttpClientDataCollector`, `CachingHttpClient`, `GuzzleHttpHandler`, `Psr18Client`, `HttplugClient` |
| [`php2rs-rustfony-yaml`](crates/yaml/README.md), [`php2rs-rustfony-dotenv`](crates/dotenv/README.md), [`php2rs-rustfony-finder`](crates/finder/README.md), [`php2rs-rustfony-css-selector`](crates/css-selector/README.md), [`php2rs-rustfony-dom-crawler`](crates/dom-crawler/README.md), [`php2rs-rustfony-options-resolver`](crates/options-resolver/README.md), [`php2rs-rustfony-stopwatch`](crates/stopwatch/README.md), [`php2rs-rustfony-clock`](crates/clock/README.md), [`php2rs-rustfony-expression-language`](crates/expression-language/README.md), [`php2rs-rustfony-intl`](crates/intl/README.md), [`php2rs-rustfony-web-link`](crates/web-link/README.md), [`php2rs-rustfony-uid`](crates/uid/README.md), [`php2rs-rustfony-emoji`](crates/emoji/README.md) | the same names | Complete: no pending upstream test (`parity/done.txt`) |
| [`psr-log`](https://github.com/php2rust/php-fig--log-rs) | `psr/log` | The contracts |
| [`psr-cache`](https://github.com/php2rust/php-fig--cache-rs) | `psr/cache` | The PSR-6 interfaces |
| `symfony-deprecation-contracts` | `symfony/deprecation-contracts` | The [workspace deprecation-contracts crate](crates/deprecation-contracts) provides the shared handler |
| `php-value`, `php-dom`, `php-pcre` | — (PHP itself) | PHP values and engine rules, the DOM extension subset, `preg_*` patterns; written from PHP's recorded behaviour, no PHP source. Moved on November 26 to [php2rust/compatibility-tools](https://github.com/php2rust/compatibility-tools) (packages `php2rust-value`, `php2rust-dom`, `php2rust-regex`), used here by a git dependency in the root `Cargo.toml` |
| [`request-lab`](examples/request-lab/README.md) | — | Independent example application on the ported kernel (RouterListener, ControllerResolver, ArgumentResolver, HttpKernel) through the HTTP adapter |

To change a php2rust/compatibility-tools crate and see the result here
at once, add a `.cargo/config.toml` in the folder that holds this checkout
and that repository side by side. Cargo reads it too and merges it with
this repository's committed `.cargo/config.toml` (which sets the C flags
for libcurl). A relative path there starts at that folder:

```toml
[patch."https://github.com/php2rust/compatibility-tools"]
php2rust-value = { path = "compatibility-tools/crates/php2rust-value" }
php2rust-regex = { path = "compatibility-tools/crates/php2rust-regex" }
php2rust-dom = { path = "compatibility-tools/crates/php2rust-dom" }
```

When the change is merged there, run `cargo update` for that crate here.

Upstream pins are each package's exact version and reference from the demo's
`composer.lock`, recorded in `parity/packages.tsv`; split Symfony packages
can have different versions. The M0 findings in [PLAN.md](PLAN.md#m0-progress)
explain why a single monorepo tag is insufficient.

## Using the crates in an application

The crates are not on crates.io. Take them by git, from the `main` branch:

```toml
[dependencies]
symfony-string = { git = "https://github.com/php2rust/symfony--symfony-rs", branch = "main" }
```

All php2rust repositories name each other by the same URL and
`branch = "main"`, so an application needs no `[patch]` table and gets one
copy of each crate. Use `branch = "main"` for every php2rust crate too: Cargo
treats a `rev`, or an old repository name, as a different crate, also when it
is the same commit. The application's `Cargo.lock` records the commits, so its
builds do not change until you run `cargo update`. Update all php2rust crates
together; `cargo tree --duplicates` shows a crate that is there twice.

`icu_experimental` keeps the crates on ICU4X 2.3, so the application's own
`icu_*` crates must accept 2.3 too.

The messages of the form, validator and security-core crates are in English.
Their translations are in `symfony_form::translations::CATALOGUES`,
`symfony_validator::translations::CATALOGUES` and
`symfony_security_core::translations::CATALOGUES`: give each one to the
translator with `add_resource()`, as `vendor/` gives them to a PHP application.

## Working on it

Each crate's README states its own contract and remaining work.

Read [AGENTS.md](AGENTS.md) and [PLAN.md](PLAN.md). Checks:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
scripts/sources.sh --check
scripts/parity-check.sh   # manifest claims and completion status
```

## Port check (one command)

`python scripts/port_check.py` (from any directory, Windows or Linux) is
the full pre-merge gate. It runs, without stopping at the first failure:
the script unit tests, `cargo +nightly fmt --check` in package batches,
`cargo clippy --workspace --all-targets -- -D warnings` with and without
`--all-features`, `scripts/fetch-upstream.sh` (the tests read `upstream/`),
`cargo test --workspace --all-features`, then
`scripts/sources.sh --check`, `scripts/parity-check.sh` and
`scripts/classes.py check`. It reuses `scripts/dev_check.py` and exits
non-zero if any check failed.

## Faster local checks (Windows and Linux)

Use Python 3.10+ (standard library only), Git, and Cargo. On Windows,
the full check finds Bash beside Git automatically. Use --bash PATH to
select another executable; the Windows WSL launcher is avoided.
Run these from PowerShell or a Unix shell:

```text
python scripts/dev_check.py list
python scripts/dev_check.py check
python scripts/dev_check.py test
python scripts/dev_check.py test --nextest
python scripts/dev_check.py check -p php2rs-rustfony-yaml
python scripts/dev_check.py full
python scripts/dev_check.py parity
python -m unittest discover -s scripts -p "test_*.py"
```

The default base is origin/main; use --base to select another ref. Refresh
the base with git fetch when appropriate. Affected mode includes changes
in commits, the index, the working tree, and untracked files. It includes
transitive workspace consumers of each changed crate using Cargo metadata,
including optional, dev, build and target-specific path dependencies.
Unknown paths, root/configuration or manifest changes, data changes, an
empty change set, and metadata failures select the full workspace.
Explicit -p selects only the named packages, not reverse dependents.
This is a development convenience, not a proof of impact: external inputs,
cross-package include paths and runtime integrations can require full checks.

Optional nextest: install cargo-nextest using your preferred installation
method (e.g. cargo install cargo-nextest --locked). The development runner
also runs Cargo doctests, even if nextest fails; nextest does not run them. If nextest is not
installed, use ordinary test mode. The full gate always uses Cargo test
and includes the existing source/parity scripts. No tests are suppressed.
Windows-specific failures must still be verified with the existing
scripts/linux-test.sh; it checks committed HEAD in a fresh Linux container.
Oracle recordings, upstream source retrieval, generated-table checks and
converter/second-app acceptance remain separate and unchanged. Do not run
the paused symfony-demo-rs comparison until the owner resumes it.

Each command reports elapsed time. The full gate also tests the tooling.
The source/parity scripts use a standard-library Python batch backend when
the runner supplies SYMFONY_RS_PYTHON. This checks the same manifests,
source mappings and test names without launching grep/awk/sed per row.
Run python scripts/parity_check.py sources --check and python
scripts/parity_check.py parity directly to avoid Bash entirely. The original
Bash implementations remain available when SYMFONY_RS_PYTHON is unset;
the tool tests compare both on valid and deliberately broken fixtures.

For repeated Linux parity replays:

```sh
bash scripts/linux-test.sh --cached -p php2rs-rustfony-filesystem
bash scripts/linux-test.sh --cached -p php2rs-rustfony-filesystem -p php2rs-rustfony-yaml
bash scripts/linux-test.sh                 # fresh pre-merge acceptance
```

All modes check committed HEAD, as before; commit edits before testing.
The small scripts/linux-check build context caches the pinned Rust image
and rustfmt/clippy installation. Default runs still start with empty Cargo
downloads and build directories. --cached is for development: Docker volumes
reuse downloads and build artifacts inside the Linux VM, avoiding a Windows
target bind mount. Names include the image recipe and worktree path, so
concurrent worktrees have independent caches. Tests still run in a removed,
unprivileged container with upstream mounted read-only. The script prints
the two volume names; use docker volume rm NAME... when they are no longer
needed. Do not remove another session's volumes.

Full demo comparisons remain paused. Existing recorded-vector Rust tests
benefit from the same Cargo caches; oracle recordings still use the pinned
PHP image and are never replaced with cached answers.

Normal dev/test profiles now emit line tables instead of full debug info.
For full debugger symbols use cargo test --profile dev-full or cargo build
--profile dev-full. Profile changes cause an initial rebuild; later builds
reuse compatible artifacts. Keep target directories separate per concurrent
worktree; sccache can share compatible compiler results without target locks.
Set RUSTC_WRAPPER=sccache in your environment if installed. Incremental Rust
compilation is not cacheable by sccache; compare warm incremental builds
with CARGO_INCREMENTAL=0 plus sccache before choosing a local setting.
Do not change global environment settings from project scripts.

To inspect the cost rather than guess:

```text
python scripts/dev_check.py audit
python scripts/dev_check.py audit --timings
python scripts/dev_check.py test --timings
sccache --show-stats
```

The audit prints duplicate dependency versions and feature activation;
timings are Cargo HTML reports under the configured target directory.
A lockfile entry is not a compilation unit: test targets, build scripts,
proc macros and feature combinations can compile the same package more
than once. Review unused features and duplicate versions only after
measuring and verifying parity. No runtime dependency change is needed
for these tools. Profile and cache guidance follows the
[Cargo profiles reference](https://doc.rust-lang.org/cargo/reference/profiles.html)
and [Docker cache guidance](https://docs.docker.com/build/cache/optimize/).

Pinned upstream sources (with their tests), for porting and for parity
manifests: `scripts/fetch-upstream.sh` clones them into the ignored
`upstream/` directory. `scripts/manifest.sh <package>` (re)generates
`parity/<package>.tsv`, the list of every upstream test with its status,
using the PHP oracle in `oracle/` (Docker).

Class manifests: `parity/classes/<package>.tsv` lists every PHP source file
of the package's dist archive (no tests), the classes it declares, its
code lines and its status: `ported` when `parity/sources.tsv` maps it,
`pending`, or `n/a: <reason>`. `python scripts/classes.py generate
<package>` (re)writes one from `upstream/` with the oracle (or a local
`php` in `SYMFONY_RS_PHP`); `python scripts/classes.py sync` updates the
status columns after `scripts/sources.sh`, without PHP; `check` (in
`scripts/dev_check.py parity`) fails when they disagree; `report` prints
the size-weighted share. A file is `ported` as soon as one Rust module
names it, so the share is an upper bound; the test manifests show what is
still open.

Class snapshot, December 3, 2026 (code lines of mapped files; later
changes are authoritative in `parity/classes/`): 50,626 of 210,385 code
lines (24.1%) outside `Resources/data/`, which holds generated tables
(mostly symfony/intl's ICU data); 53,314 of 605,116 (8.8%) with them.
Every package with a class manifest here is now a Symfony package: the
Doctrine, Twig, PSR, MonologBundle and Symfony UX packages are tracked in
their own repositories.

Manifest snapshot, January 2, 2027 (test methods, not a compatibility
percentage; later changes are authoritative in `parity/`):

| Package | Upstream tests | Ported | N/A | Pending |
|---|---:|---:|---:|---:|
| symfony/aha-send-mailer | 52 | 52 | 0 | 0 |
| symfony/all-my-sms-notifier | 14 | 14 | 0 | 0 |
| symfony/amazon-dynamo-db-lock | 33 | 32 | 1 | 0 |
| symfony/amazon-mailer | 36 | 35 | 1 | 0 |
| symfony/amazon-sns-notifier | 16 | 16 | 0 | 0 |
| symfony/amazon-sqs-messenger | 132 | 128 | 4 | 0 |
| symfony/amqp-messenger | 184 | 182 | 2 | 0 |
| symfony/asset-mapper | 270 | 268 | 2 | 0 |
| symfony/asset | 52 | 52 | 0 | 0 |
| symfony/aws-key-management | 42 | 42 | 0 | 0 |
| symfony/azure-keyvault-key-management | 94 | 94 | 0 | 0 |
| symfony/azure-mailer | 22 | 22 | 0 | 0 |
| symfony/bandwidth-notifier | 18 | 18 | 0 | 0 |
| symfony/beanstalkd-messenger | 68 | 65 | 3 | 0 |
| symfony/bluesky-notifier | 41 | 41 | 0 | 0 |
| symfony/brevo-mailer | 26 | 26 | 0 | 0 |
| symfony/brevo-notifier | 15 | 15 | 0 | 0 |
| symfony/browser-kit | 268 | 266 | 2 | 0 |
| symfony/cache-contracts | 0 | 0 | 0 | 0 |
| symfony/cache | 1,651 | 1,288 | 363 | 0 |
| symfony/chatwork-notifier | 19 | 19 | 0 | 0 |
| symfony/click-send-notifier | 18 | 18 | 0 | 0 |
| symfony/clickatell-notifier | 14 | 14 | 0 | 0 |
| symfony/clock | 44 | 43 | 1 | 0 |
| symfony/cloudflare-mailer | 16 | 16 | 0 | 0 |
| symfony/config | 469 | 459 | 10 | 0 |
| symfony/console | 1,628 | 1,587 | 37 | 4 |
| symfony/contact-everyone-notifier | 16 | 16 | 0 | 0 |
| symfony/crowdin-translation-provider | 39 | 39 | 0 | 0 |
| symfony/css-selector | 98 | 88 | 10 | 0 |
| symfony/debug-bundle | 13 | 13 | 0 | 0 |
| symfony/dependency-injection | 1,823 | 1,741 | 82 | 0 |
| symfony/deprecation-contracts | 0 | 0 | 0 | 0 |
| symfony/discord-notifier | 40 | 40 | 0 | 0 |
| symfony/doctrine-bridge | 537 | 529 | 0 | 8 |
| symfony/doctrine-dbal-key-management | 97 | 96 | 1 | 0 |
| symfony/doctrine-messenger | 187 | 182 | 5 | 0 |
| symfony/doctrine-orm-key-management | 77 | 76 | 0 | 1 |
| symfony/dom-crawler | 318 | 314 | 4 | 0 |
| symfony/dotenv | 71 | 69 | 2 | 0 |
| symfony/emoji | 17 | 15 | 2 | 0 |
| symfony/engagespot-notifier | 13 | 13 | 0 | 0 |
| symfony/error-handler | 143 | 130 | 13 | 0 |
| symfony/esendex-notifier | 17 | 17 | 0 | 0 |
| symfony/event-dispatcher-contracts | 0 | 0 | 0 | 0 |
| symfony/event-dispatcher | 273 | 273 | 0 | 0 |
| symfony/expo-notifier | 13 | 13 | 0 | 0 |
| symfony/expression-language | 157 | 136 | 5 | 16 |
| symfony/facebook-page-notifier | 20 | 20 | 0 | 0 |
| symfony/fake-chat-notifier | 29 | 29 | 0 | 0 |
| symfony/fake-sms-notifier | 27 | 27 | 0 | 0 |
| symfony/filesystem | 199 | 192 | 7 | 0 |
| symfony/finder | 161 | 155 | 6 | 0 |
| symfony/firebase-notifier | 29 | 29 | 0 | 0 |
| symfony/flysystem-key-management | 29 | 29 | 0 | 0 |
| symfony/form | 3,271 | 3,253 | 18 | 0 |
| symfony/forty-six-elks-notifier | 14 | 14 | 0 | 0 |
| symfony/framework-bundle | 1,108 | 1,091 | 16 | 1 |
| symfony/free-mobile-notifier | 14 | 14 | 0 | 0 |
| symfony/gateway-api-notifier | 15 | 15 | 0 | 0 |
| symfony/go-ip-notifier | 16 | 16 | 0 | 0 |
| symfony/google-chat-notifier | 21 | 21 | 0 | 0 |
| symfony/google-cloud-key-management | 81 | 81 | 0 | 0 |
| symfony/google-mailer | 22 | 22 | 0 | 0 |
| symfony/hashicorp-vault-key-management | 81 | 81 | 0 | 0 |
| symfony/html-sanitizer | 133 | 133 | 0 | 0 |
| symfony/http-client-contracts | 0 | 0 | 0 | 0 |
| symfony/http-client | 1,632 | 1,361 | 271 | 0 |
| symfony/http-foundation | 1,186 | 1,142 | 44 | 0 |
| symfony/http-kernel | 1,562 | 1,519 | 43 | 0 |
| symfony/infobip-mailer | 30 | 30 | 0 | 0 |
| symfony/infobip-notifier | 13 | 13 | 0 | 0 |
| symfony/instagram-notifier | 28 | 28 | 0 | 0 |
| symfony/intl | 232 | 197 | 35 | 0 |
| symfony/iqsms-notifier | 14 | 14 | 0 | 0 |
| symfony/isendpro-notifier | 14 | 14 | 0 | 0 |
| symfony/json-path | 267 | 264 | 3 | 0 |
| symfony/json-schema | 225 | 223 | 2 | 0 |
| symfony/json-streamer | 336 | 331 | 5 | 0 |
| symfony/kaz-info-teh-notifier | 15 | 15 | 0 | 0 |
| symfony/key-management | 561 | 552 | 8 | 1 |
| symfony/kmip-key-management | 155 | 151 | 4 | 0 |
| symfony/ldap | 85 | 84 | 1 | 0 |
| symfony/light-sms-notifier | 13 | 13 | 0 | 0 |
| symfony/line-bot-notifier | 20 | 20 | 0 | 0 |
| symfony/line-notify-notifier | 14 | 14 | 0 | 0 |
| symfony/linked-in-notifier | 23 | 23 | 0 | 0 |
| symfony/lock | 603 | 540 | 63 | 0 |
| symfony/loco-translation-provider | 65 | 65 | 0 | 0 |
| symfony/lokalise-translation-provider | 30 | 30 | 0 | 0 |
| symfony/lox24-notifier | 58 | 58 | 0 | 0 |
| symfony/mail-kite-mailer | 15 | 15 | 0 | 0 |
| symfony/mail-pace-mailer | 15 | 15 | 0 | 0 |
| symfony/mailchimp-mailer | 49 | 49 | 0 | 0 |
| symfony/mailer-send-mailer | 41 | 41 | 0 | 0 |
| symfony/mailer | 296 | 291 | 5 | 0 |
| symfony/mailgun-mailer | 44 | 44 | 0 | 0 |
| symfony/mailjet-mailer | 39 | 39 | 0 | 0 |
| symfony/mailjet-notifier | 11 | 11 | 0 | 0 |
| symfony/mailomat-mailer | 20 | 20 | 0 | 0 |
| symfony/mailtrap-mailer | 28 | 28 | 0 | 0 |
| symfony/mastodon-notifier | 20 | 20 | 0 | 0 |
| symfony/matrix-notifier | 22 | 22 | 0 | 0 |
| symfony/mattermost-notifier | 13 | 13 | 0 | 0 |
| symfony/message-bird-notifier | 17 | 17 | 0 | 0 |
| symfony/message-media-notifier | 14 | 14 | 0 | 0 |
| symfony/messenger | 1,609 | 1,532 | 77 | 0 |
| symfony/microsoft-graph-mailer | 26 | 26 | 0 | 0 |
| symfony/microsoft-teams-notifier | 112 | 112 | 0 | 0 |
| symfony/mime | 548 | 528 | 20 | 0 |
| symfony/mobyt-notifier | 17 | 17 | 0 | 0 |
| symfony/monolog-bridge | 88 | 86 | 2 | 0 |
| symfony/notifier | 117 | 115 | 2 | 0 |
| symfony/novu-notifier | 17 | 17 | 0 | 0 |
| symfony/ntfy-notifier | 17 | 17 | 0 | 0 |
| symfony/object-mapper | 343 | 343 | 0 | 0 |
| symfony/octopush-notifier | 14 | 14 | 0 | 0 |
| symfony/one-signal-notifier | 17 | 17 | 0 | 0 |
| symfony/options-resolver | 236 | 235 | 1 | 0 |
| symfony/orange-sms-notifier | 12 | 12 | 0 | 0 |
| symfony/ovh-cloud-notifier | 15 | 15 | 0 | 0 |
| symfony/pager-duty-notifier | 18 | 17 | 1 | 0 |
| symfony/password-hasher | 91 | 91 | 0 | 0 |
| symfony/phrase-translation-provider | 32 | 32 | 0 | 0 |
| symfony/plivo-notifier | 16 | 16 | 0 | 0 |
| symfony/po-editor-translation-provider | 20 | 20 | 0 | 0 |
| symfony/postal-mailer | 10 | 10 | 0 | 0 |
| symfony/postmark-mailer | 35 | 35 | 0 | 0 |
| symfony/prelude-notifier | 14 | 14 | 0 | 0 |
| symfony/primotexto-notifier | 13 | 13 | 0 | 0 |
| symfony/process | 207 | 191 | 16 | 0 |
| symfony/property-access | 300 | 290 | 10 | 0 |
| symfony/property-info | 224 | 221 | 3 | 0 |
| symfony/psr-http-message-bridge | 41 | 40 | 1 | 0 |
| symfony/puffer-post-mailer | 25 | 25 | 0 | 0 |
| symfony/pushover-notifier | 15 | 15 | 0 | 0 |
| symfony/pushy-notifier | 22 | 21 | 1 | 0 |
| symfony/rate-limiter | 186 | 186 | 0 | 0 |
| symfony/redis-messenger | 221 | 185 | 36 | 0 |
| symfony/redlink-notifier | 14 | 14 | 0 | 0 |
| symfony/remote-event | 5 | 3 | 2 | 0 |
| symfony/resend-mailer | 32 | 32 | 0 | 0 |
| symfony/ring-central-notifier | 16 | 16 | 0 | 0 |
| symfony/rocket-chat-notifier | 20 | 20 | 0 | 0 |
| symfony/routing | 1,163 | 1,159 | 4 | 0 |
| symfony/runtime | 32 | 29 | 3 | 0 |
| symfony/scaleway-key-management | 42 | 42 | 0 | 0 |
| symfony/scaleway-mailer | 29 | 29 | 0 | 0 |
| symfony/scheduler | 220 | 220 | 0 | 0 |
| symfony/security-bundle | 784 | 784 | 0 | 0 |
| symfony/security-core | 271 | 268 | 1 | 2 |
| symfony/security-csrf | 111 | 111 | 0 | 0 |
| symfony/security-http | 1,343 | 1,323 | 20 | 0 |
| symfony/semaphore | 159 | 131 | 28 | 0 |
| symfony/sendberry-notifier | 12 | 12 | 0 | 0 |
| symfony/sendgrid-mailer | 48 | 48 | 0 | 0 |
| symfony/serializer | 1,480 | 1,467 | 13 | 0 |
| symfony/service-contracts | 0 | 0 | 0 | 0 |
| symfony/sevenio-notifier | 15 | 15 | 0 | 0 |
| symfony/simple-textin-notifier | 14 | 14 | 0 | 0 |
| symfony/sinch-notifier | 12 | 12 | 0 | 0 |
| symfony/sipgate-notifier | 13 | 13 | 0 | 0 |
| symfony/slack-notifier | 50 | 50 | 0 | 0 |
| symfony/sms-biuras-notifier | 14 | 14 | 0 | 0 |
| symfony/sms-factor-notifier | 15 | 15 | 0 | 0 |
| symfony/sms-proxima-notifier | 8 | 8 | 0 | 0 |
| symfony/sms-sluzba-notifier | 12 | 12 | 0 | 0 |
| symfony/smsapi-notifier | 13 | 13 | 0 | 0 |
| symfony/smsbox-notifier | 48 | 48 | 0 | 0 |
| symfony/smsc-notifier | 11 | 11 | 0 | 0 |
| symfony/smsense-notifier | 14 | 14 | 0 | 0 |
| symfony/smsmode-notifier | 16 | 16 | 0 | 0 |
| symfony/spot-hit-notifier | 13 | 13 | 0 | 0 |
| symfony/stopwatch | 37 | 37 | 0 | 0 |
| symfony/string | 319 | 315 | 4 | 0 |
| symfony/sweego-mailer | 23 | 23 | 0 | 0 |
| symfony/sweego-notifier | 25 | 25 | 0 | 0 |
| symfony/telegram-notifier | 50 | 50 | 0 | 0 |
| symfony/telnyx-notifier | 13 | 13 | 0 | 0 |
| symfony/termii-notifier | 16 | 16 | 0 | 0 |
| symfony/threads-notifier | 24 | 24 | 0 | 0 |
| symfony/translation-contracts | 0 | 0 | 0 | 0 |
| symfony/translation | 527 | 522 | 5 | 0 |
| symfony/turbo-sms-notifier | 19 | 19 | 0 | 0 |
| symfony/twig-bridge | 2,295 | 2,280 | 15 | 0 |
| symfony/turbo-smtp-mailer | 21 | 21 | 0 | 0 |
| symfony/twig-bundle | 81 | 78 | 3 | 0 |
| symfony/twilio-notifier | 22 | 22 | 0 | 0 |
| symfony/twitter-notifier | 14 | 14 | 0 | 0 |
| symfony/type-info | 227 | 224 | 3 | 0 |
| symfony/uid | 179 | 176 | 3 | 0 |
| symfony/unifonic-notifier | 14 | 14 | 0 | 0 |
| symfony/validator | 1,696 | 1,661 | 35 | 0 |
| symfony/var-dumper | 263 | 200 | 63 | 0 |
| symfony/var-exporter | 119 | 69 | 50 | 0 |
| symfony/vonage-notifier | 22 | 22 | 0 | 0 |
| symfony/web-link | 94 | 93 | 1 | 0 |
| symfony/web-profiler-bundle | 133 | 131 | 2 | 0 |
| symfony/webhook | 80 | 80 | 0 | 0 |
| symfony/whats-app-notifier | 25 | 25 | 0 | 0 |
| symfony/workflow | 260 | 260 | 0 | 0 |
| symfony/yaml | 524 | 523 | 1 | 0 |
| symfony/yunpian-notifier | 15 | 15 | 0 | 0 |
| symfony/zendesk-notifier | 11 | 11 | 0 | 0 |
| symfony/zoho-cpaas-mailer | 29 | 29 | 0 | 0 |
| symfony/zulip-notifier | 18 | 18 | 0 | 0 |
| **Total** | **40,208** | **38,668** | **1,507** | **33** |

The packages that moved to their own php2rust repositories, and the
dependencies ported in their own php2rust repositories, keep their test
manifests there. Some of those dependency ports (Guzzle, guzzlehttp/psr7,
DoctrineBundle, Foundry, phpdoc-parser) port only
the parts that the Symfony ports call, so their other tests stay pending.
Snapshot of those manifests on each repository's default branch, December
18, 2026, with predis, commonmark, html-to-markdown, email-validator and
type-resolver of January 2, 2027 (each repository's `parity/` is authoritative; async-aws--aws-rs
has no manifest on its default branch yet):

| Repository | Package | Upstream tests | Ported | N/A | Pending |
|---|---|---:|---:|---:|---:|
| [composer--semver-rs](https://github.com/php2rust/composer--semver-rs) | composer/semver | 80 | 80 | 0 | 0 |
| [doctrine--collections-rs](https://github.com/php2rust/doctrine--collections-rs) | doctrine/collections | 194 | 193 | 1 | 0 |
| [doctrine--dbal-rs](https://github.com/php2rust/doctrine--dbal-rs) | doctrine/dbal | 2,878 | 2,733 | 145 | 0 |
| [doctrine--DoctrineBundle-rs](https://github.com/php2rust/doctrine--DoctrineBundle-rs) | doctrine/doctrine-bundle | 311 | 1 | 2 | 308 |
| [doctrine--event-manager-rs](https://github.com/php2rust/doctrine--event-manager-rs) | doctrine/event-manager | 8 | 8 | 0 | 0 |
| [doctrine--inflector-rs](https://github.com/php2rust/doctrine--inflector-rs) | doctrine/inflector | 61 | 61 | 0 | 0 |
| [doctrine--instantiator-rs](https://github.com/php2rust/doctrine--instantiator-rs) | doctrine/instantiator | 11 | 11 | 0 | 0 |
| [doctrine--lexer-rs](https://github.com/php2rust/doctrine--lexer-rs) | doctrine/lexer | 19 | 19 | 0 | 0 |
| [doctrine--orm-rs](https://github.com/php2rust/doctrine--orm-rs) | doctrine/orm | 3,208 | 3,148 | 60 | 0 |
| [doctrine--persistence-rs](https://github.com/php2rust/doctrine--persistence-rs) | doctrine/persistence | 139 | 139 | 0 | 0 |
| [egulias--email-validator-rs](https://github.com/php2rust/egulias--email-validator-rs) | egulias/email-validator | 59 | 54 | 5 | 0 |
| [guzzle--guzzle-rs](https://github.com/php2rust/guzzle--guzzle-rs) | guzzlehttp/guzzle | 2,017 | 19 | 0 | 1,998 |
| [guzzle--promises-rs](https://github.com/php2rust/guzzle--promises-rs) | guzzlehttp/promises | 228 | 225 | 3 | 0 |
| [guzzle--psr7-rs](https://github.com/php2rust/guzzle--psr7-rs) | guzzlehttp/psr7 | 973 | 313 | 21 | 639 |
| [league--commonmark-rs](https://github.com/php2rust/league--commonmark-rs) | dflydev/dot-access-data | 18 | 18 | 0 | 0 |
| [league--commonmark-rs](https://github.com/php2rust/league--commonmark-rs) | league/commonmark | 806 | 800 | 6 | 0 |
| [league--commonmark-rs](https://github.com/php2rust/league--commonmark-rs) | league/config | 13 | 13 | 0 | 0 |
| [lorenzo--pinky-rs](https://github.com/php2rust/lorenzo--pinky-rs) | lorenzo/pinky | 38 | 38 | 0 | 0 |
| [nyholm--psr7-rs](https://github.com/php2rust/nyholm--psr7-rs) | nyholm/psr7 | 157 | 146 | 7 | 4 |
| [opis--json-schema-rs](https://github.com/php2rust/opis--json-schema-rs) | opis/json-schema | 40 | 40 | 0 | 0 |
| [opis--json-schema-rs](https://github.com/php2rust/opis--json-schema-rs) | opis/string | 38 | 38 | 0 | 0 |
| [opis--json-schema-rs](https://github.com/php2rust/opis--json-schema-rs) | opis/uri | 5 | 5 | 0 | 0 |
| [pheanstalk--pheanstalk-rs](https://github.com/php2rust/pheanstalk--pheanstalk-rs) | pda/pheanstalk | 387 | 363 | 24 | 0 |
| [php-fig--cache-rs](https://github.com/php2rust/php-fig--cache-rs) | psr/cache | 0 | 0 | 0 | 0 |
| [php-fig--container-rs](https://github.com/php2rust/php-fig--container-rs) | psr/container | 0 | 0 | 0 | 0 |
| [php-fig--http-client-rs](https://github.com/php2rust/php-fig--http-client-rs) | psr/http-client | 0 | 0 | 0 | 0 |
| [php-fig--http-factory-rs](https://github.com/php2rust/php-fig--http-factory-rs) | psr/http-factory | 0 | 0 | 0 | 0 |
| [php-fig--http-message-rs](https://github.com/php2rust/php-fig--http-message-rs) | psr/http-message | 0 | 0 | 0 | 0 |
| [php-fig--log-rs](https://github.com/php2rust/php-fig--log-rs) | psr/log | 0 | 0 | 0 | 0 |
| [php-fig--simple-cache-rs](https://github.com/php2rust/php-fig--simple-cache-rs) | psr/simple-cache | 0 | 0 | 0 | 0 |
| [php-http--httplug-rs](https://github.com/php2rust/php-http--httplug-rs) | php-http/httplug | 37 | 14 | 0 | 23 |
| [php-http--promise-rs](https://github.com/php2rust/php-http--promise-rs) | php-http/promise | 16 | 16 | 0 | 0 |
| [phpdocumentor--reflection-docblock-rs](https://github.com/php2rust/phpdocumentor--reflection-docblock-rs) | phpdocumentor/reflection-common | 3 | 3 | 0 | 0 |
| [phpdocumentor--reflection-docblock-rs](https://github.com/php2rust/phpdocumentor--reflection-docblock-rs) | phpdocumentor/reflection-docblock | 315 | 306 | 9 | 0 |
| [phpdocumentor--reflection-docblock-rs](https://github.com/php2rust/phpdocumentor--reflection-docblock-rs) | phpdocumentor/type-resolver | 206 | 203 | 3 | 0 |
| [phpstan--phpdoc-parser-rs](https://github.com/php2rust/phpstan--phpdoc-parser-rs) | phpstan/phpdoc-parser | 60 | 27 | 2 | 31 |
| [predis--predis-rs](https://github.com/php2rust/predis--predis-rs) | predis/predis | 5,467 | 5,374 | 93 | 0 |
| [seld--jsonlint-rs](https://github.com/php2rust/seld--jsonlint-rs) | seld/jsonlint | 34 | 32 | 2 | 0 |
| [Seldaek--monolog-rs](https://github.com/php2rust/Seldaek--monolog-rs) | graylog2/gelf-php | 89 | 82 | 0 | 7 |
| [Seldaek--monolog-rs](https://github.com/php2rust/Seldaek--monolog-rs) | monolog/monolog | 627 | 596 | 31 | 0 |
| [Seldaek--monolog-rs](https://github.com/php2rust/Seldaek--monolog-rs) | php-console/php-console | 140 | 54 | 86 | 0 |
| [symfony--mercure-bundle-rs](https://github.com/php2rust/symfony--mercure-bundle-rs) | symfony/mercure-bundle | 55 | 55 | 0 | 0 |
| [symfony--mercure-rs](https://github.com/php2rust/symfony--mercure-rs) | symfony/mercure | 106 | 105 | 1 | 0 |
| [symfony--monolog-bundle-rs](https://github.com/php2rust/symfony--monolog-bundle-rs) | symfony/monolog-bundle | 108 | 92 | 16 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/stimulus-bundle | 36 | 34 | 0 | 2 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-autocomplete | 60 | 58 | 2 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-calendar-link | 36 | 36 | 0 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-chartjs | 5 | 5 | 0 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-cloudflare-image | 15 | 15 | 0 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-cloudinary-image | 25 | 25 | 0 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-cropperjs | 26 | 23 | 3 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-dropzone | 7 | 6 | 1 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-google-map | 13 | 13 | 0 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-icons | 109 | 95 | 1 | 13 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-image | 200 | 200 | 0 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-imgix-image | 16 | 16 | 0 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-inspector | 65 | 64 | 0 | 1 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-keycdn-image | 23 | 23 | 0 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-leaflet-map | 12 | 12 | 0 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-live-component | 258 | 256 | 2 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-map | 96 | 96 | 0 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-native | 39 | 39 | 0 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-notify | 6 | 6 | 0 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-pagination | 628 | 628 | 0 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-react | 8 | 8 | 0 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-router | 45 | 45 | 0 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-toolkit | 281 | 281 | 0 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-translator | 27 | 27 | 0 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-turbo | 42 | 42 | 0 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-twig-component | 212 | 207 | 5 | 0 |
| [symfony--ux-rs](https://github.com/php2rust/symfony--ux-rs) | symfony/ux-vue | 7 | 7 | 0 | 0 |
| [symfonycasts--tailwind-bundle-rs](https://github.com/php2rust/symfonycasts--tailwind-bundle-rs) | symfonycasts/tailwind-bundle | 12 | 9 | 0 | 3 |
| [tales-from-a-dev--tailwind-merge-php-rs](https://github.com/php2rust/tales-from-a-dev--tailwind-merge-php-rs) | tales-from-a-dev/tailwind-merge-php | 118 | 117 | 1 | 0 |
| [tales-from-a-dev--twig-tailwind-extra-rs](https://github.com/php2rust/tales-from-a-dev--twig-tailwind-extra-rs) | tales-from-a-dev/twig-tailwind-extra | 15 | 14 | 1 | 0 |
| [thephpleague--html-to-markdown-rs](https://github.com/php2rust/thephpleague--html-to-markdown-rs) | league/html-to-markdown | 301 | 286 | 15 | 0 |
| [tijsverkoyen--CssToInlineStyles-rs](https://github.com/php2rust/tijsverkoyen--CssToInlineStyles-rs) | tijsverkoyen/css-to-inline-styles | 46 | 46 | 0 | 0 |
| [twigphp--Twig-rs](https://github.com/php2rust/twigphp--Twig-rs) | twig/cache-extra | 7 | 6 | 1 | 0 |
| [twigphp--Twig-rs](https://github.com/php2rust/twigphp--Twig-rs) | twig/cssinliner-extra | 5 | 4 | 1 | 0 |
| [twigphp--Twig-rs](https://github.com/php2rust/twigphp--Twig-rs) | twig/extra-bundle | 7 | 5 | 1 | 1 |
| [twigphp--Twig-rs](https://github.com/php2rust/twigphp--Twig-rs) | twig/html-extra | 14 | 13 | 1 | 0 |
| [twigphp--Twig-rs](https://github.com/php2rust/twigphp--Twig-rs) | twig/inky-extra | 4 | 3 | 1 | 0 |
| [twigphp--Twig-rs](https://github.com/php2rust/twigphp--Twig-rs) | twig/intl-extra | 17 | 15 | 2 | 0 |
| [twigphp--Twig-rs](https://github.com/php2rust/twigphp--Twig-rs) | twig/markdown-extra | 6 | 5 | 1 | 0 |
| [twigphp--Twig-rs](https://github.com/php2rust/twigphp--Twig-rs) | twig/string-extra | 2 | 1 | 1 | 0 |
| [twigphp--Twig-rs](https://github.com/php2rust/twigphp--Twig-rs) | twig/twig | 778 | 663 | 115 | 0 |
| [zenstruck--foundry-rs](https://github.com/php2rust/zenstruck--foundry-rs) | zenstruck/foundry | 918 | 0 | 0 | 918 |
| **Total** | | **21,096** | **13,004** | **570** | **7,522** |

Every package pinned in `parity/packages.tsv` has a manifest; those
without a Rust port yet are all `pending`, and the contracts packages
that ship no PHPUnit tests have the header line alone. On December 18, 2026, 174 of the
179 manifests have no pending rows (27 of them are listed in
`parity/done.txt`). The 5 packages with pending rows are Cache (120, the
Relay tests), Lock (38), RedisMessenger (29), Semaphore (22) and
HttpFoundation (11, the Relay tests). M1 is underway: Config has its Definition, Builder, dumpers, XmlUtils, loaders,
filesystem resources and ConfigCache ported (the reflection-based
resources, decision 17, are a later stage); String, Console (the subset the Yaml and
Dotenv commands use), Translation's XLIFF and Qt loaders and the XML
gates are partial. M2 has started: HttpFoundation's bags, headers,
cookies, IpUtils, AcceptHeader, the File classes, Request, Response,
JsonResponse, RedirectResponse and
RequestStack, HttpKernel's lifecycle with its events and HTTP exceptions,
RouterListener, the ArgumentResolver with its value resolvers and the
ControllerResolver,
the HTTP adapter (symfony/runtime's HttpKernelRunner, nginx's FastCGI
parameters, PHP-FPM's superglobals, uploads and output recorded from
PHP-FPM) with request-lab running on the ported kernel,
symfony/mime's MIME types and guessers, and Routing's Route,
RouteCompiler, RouteCollection, RequestContext, both URL generators and
both matchers (route conditions wait for ExpressionLanguage).
Deferred DI and
Console integrations keep their tests pending. Per-stage detail is in
[PLAN.md](PLAN.md#m1-progress) and `docs/milestones/`.

The maintained [PLAN.md](PLAN.md#delivery-order-and-deferred-integrations)
sets dependency stages: an early converter fixture and second-app inventory,
request-parser provenance gate, and separate XML, Twig and Doctrine
acceptance stages. These additions are planned work, not completed results.

Test vectors from real PHP: `scripts/record.sh <recorder>|all`
(recorders in `oracle/recorders/`). Upstream security: `python
scripts/upstream_watch.py` (a weekly scheduled workflow; the other checks
run locally, there is no hosted CI) lists advisories and newer patch
releases for the pinned packages; `parity/advisories.tsv` holds the triage.
`parity/changelog-8.1.tsv` and `parity/changelog-8.2.tsv` name, for each fix
and feature of Symfony's 8.1 and 8.2 changelogs, the test that keeps it.

## Differences from PHP

[docs/differences.md](docs/differences.md) lists each difference from PHP
that you can see, with its issue.

[docs/typed-pages.md](docs/typed-pages.md) tells how an application can write its
busy pages in typed Rust, beside the pages that work as in PHP.

## Licence

MIT, see [LICENSE](LICENSE). Code derived from Symfony keeps Fabien
Potencier's copyright. Code derived from Twig (BSD-3-Clause) will carry
Twig's notice in its own crate.

