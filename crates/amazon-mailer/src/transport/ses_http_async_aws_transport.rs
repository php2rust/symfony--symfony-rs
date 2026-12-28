//! Port of Symfony\Component\Mailer\Bridge\Amazon\Transport\SesHttpAsyncAwsTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amazon-mailer Transport/SesHttpAsyncAwsTransport.php

use std::fmt;
use std::sync::Arc;

use async_aws_core::exception::Error as AwsError;
use async_aws_ses::SesClient;
use async_aws_ses::input::SendEmailRequest;
use async_aws_ses::value_object::{
    Destination, EmailContent, ListManagementOptions, MessageTag, RawMessage,
};
use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Value, url};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mailer::exception::{Class, Error, Result};
use symfony_mailer::header::MetadataHeader;
use symfony_mailer::transport::{AbstractTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, SentMessage, SharedMessage};
use symfony_mime::Address;
use symfony_mime::header::{Header, Headers};

/// `class SesHttpAsyncAwsTransport extends AbstractTransport`.
pub struct SesHttpAsyncAwsTransport {
    base: AbstractTransport,
    ses_client: SesClient,
    tenant: Option<String>,
}

impl fmt::Debug for SesHttpAsyncAwsTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter]: the client's credentials stay out
        f.debug_struct("SesHttpAsyncAwsTransport")
            .field("host", &self.host())
            .finish_non_exhaustive()
    }
}

/// The options of async-aws's `Configuration` (`AVAILABLE_OPTIONS`), which
/// `assertEquals()` compares.
const CLIENT_OPTIONS: [&str; 18] = [
    "region",
    "debug",
    "profile",
    "accessKeyId",
    "accessKeySecret",
    "sessionToken",
    "sharedCredentialsFile",
    "sharedConfigFile",
    "endpoint",
    "roleArn",
    "webIdentityTokenFile",
    "roleSessionName",
    "containerCredentialsRelativeUri",
    "endpointDiscoveryEnabled",
    "pathStyleEndpoint",
    "sendChunkedBody",
    "podIdentityCredentialsFullUri",
    "podIdentityAuthorizationTokenFile",
];

/// The pattern of the `X-SES-LIST-MANAGEMENT-OPTIONS` header.
const LIST_MANAGEMENT_OPTIONS: &str =
    r"/^(contactListName=)*(?<ContactListName>[^;]+)(;\s?topicName=(?<TopicName>.+))?$/ix";

impl SesHttpAsyncAwsTransport {
    /// `SesHttpAsyncAwsTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Mailer\\Bridge\\Amazon\\Transport\\SesHttpAsyncAwsTransport";

    /// `new SesHttpAsyncAwsTransport($sesClient, $dispatcher, $logger)`.
    #[must_use]
    pub fn new(
        ses_client: SesClient,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            base: AbstractTransport::new(dispatcher, logger).with_class(Self::CLASS),
            ses_client,
            tenant: None,
        }
    }

    /// The `parent::__construct()` of a subclass that sends remote
    /// templates.
    pub(crate) fn with_remote_templates(mut self, class: &'static str) -> Self {
        self.base = self.base.with_class(class).with_remote_templates();
        self
    }

    /// `setTenant($tenant)`.
    #[must_use]
    pub fn set_tenant(mut self, tenant: Option<&str>) -> Self {
        self.tenant = tenant.map(str::to_owned);
        self
    }

    /// `getTenant($headers)`: the `X-SES-TENANT` header, else the
    /// configured tenant.
    pub(crate) fn get_tenant(&self, headers: &Headers) -> Result<Option<String>> {
        headers.get("X-SES-TENANT").map_or_else(
            || Ok(self.tenant.clone()),
            |header| Ok(Some(lossy(header.get_body_as_string()?))),
        )
    }

    /// The `$sesClient` property.
    #[must_use]
    pub const fn ses_client(&self) -> &SesClient {
        &self.ses_client
    }

    /// The `AbstractTransport` part.
    #[must_use]
    pub const fn base(&self) -> &AbstractTransport {
        &self.base
    }

    /// The host part of `__toString()`: the endpoint's host (and port)
    /// when the endpoint is set, else the region.
    pub(crate) fn host(&self) -> String {
        let configuration = self.ses_client.get_configuration();
        if configuration.default_option("endpoint") {
            return configuration.value("region").unwrap_or_default().to_owned();
        }
        let endpoint = configuration.value("endpoint").unwrap_or_default();
        let Some(endpoint) = url::parse_url(endpoint.as_bytes()) else {
            return String::new();
        };
        let host = String::from_utf8_lossy(endpoint.host.as_deref().unwrap_or_default());
        // $endpoint['port'] ?? null ? ':'.$endpoint['port'] : ''
        match endpoint.port.filter(|port| *port != 0) {
            Some(port) => format!("{host}:{port}"),
            None => host.into_owned(),
        }
    }

    /// The access key id of `__toString()`.
    pub(crate) fn access_key_id(&self) -> &str {
        self.ses_client
            .get_configuration()
            .value("accessKeyId")
            .unwrap_or_default()
    }

    /// `assertEquals()` of two clients: the same configuration and HTTP
    /// client.
    pub(crate) fn same_client(&self, other: &Self) -> bool {
        let (left, right) = (
            self.ses_client.get_configuration(),
            other.ses_client.get_configuration(),
        );
        CLIENT_OPTIONS.iter().all(|name| {
            left.value(name) == right.value(name)
                && left.default_option(name) == right.default_option(name)
        }) && Arc::ptr_eq(
            self.ses_client.api().http_client(),
            other.ses_client.api().http_client(),
        )
    }

    /// `send()` of `AbstractTransport` with this `doSend()`, whose request
    /// is `get_request`'s.
    pub(crate) fn send_with(
        &self,
        name: &str,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
        get_request: impl FnOnce(&SentMessage) -> Result<SendEmailRequest>,
    ) -> Result<Option<SentMessage>> {
        self.base.send(name, message, envelope, |sent_message| {
            let request = get_request(sent_message)?;
            self.do_send(sent_message, &request)
        })
    }

    /// `doSend($message)`.
    fn do_send(&self, message: &mut SentMessage, request: &SendEmailRequest) -> Result<()> {
        let result = self.ses_client.send_email(request).map_err(aws_exception)?;
        let response = result.base().info().map_err(aws_exception)?.response;

        match result.get_message_id() {
            Ok(message_id) => {
                message.set_message_id(message_id.unwrap_or_default());
                message.append_debug(&debug_info(&response));
                Ok(())
            }
            Err(AwsError::Http(e)) => {
                let aws_message = e
                    .get_aws_message()
                    .filter(|m| truthy(m))
                    .unwrap_or_else(|| e.get_message())
                    .to_owned();
                let code = e.get_code();
                let aws_code = e
                    .get_aws_code()
                    .filter(|c| truthy(c))
                    .map_or_else(|| code.to_string(), str::to_owned);
                let http_response = e.get_response().clone();
                let mut exception = Error::http_transport(
                    format!("Unable to send an email: {aws_message} (code {aws_code})."),
                    http_response.clone(),
                )
                .with_code(code)
                .with_previous(Arc::new(AwsError::Http(e)));
                exception.append_debug(&debug_info(&http_response));

                Err(exception)
            }
            Err(e @ AwsError::Network { .. }) => Err(Error::http_transport(
                "Could not reach the remote Amazon server.",
                response,
            )
            .with_previous(Arc::new(e))),
            Err(e) => Err(aws_exception(e)),
        }
    }

    /// `getRequest($message)`: the raw message, with the SES headers of a
    /// `Message` as request fields. `stringify_addresses` is the class's
    /// `stringifyAddresses()`.
    pub(crate) fn get_request(
        &self,
        message: &SentMessage,
        stringify_addresses: fn(&[Address]) -> Result<Vec<String>>,
    ) -> Result<SendEmailRequest> {
        let recipients = message.get_envelope().lock().get_recipients();
        let mut request = SendEmailRequest {
            destination: Some(Destination {
                to_addresses: Some(stringify_addresses(&recipients)?),
                ..Destination::default()
            }),
            content: Some(EmailContent {
                raw: Some(RawMessage {
                    data: Self::get_raw_data(message)?,
                }),
                ..EmailContent::default()
            }),
            ..SendEmailRequest::default()
        };

        let original_message = message.get_original_message();
        if let Some(fields) = original_message.with_headers(ses_fields) {
            let fields = fields?;
            request.configuration_set_name = fields.configuration_set_name;
            request.from_email_address_identity_arn = fields.source_arn;
            request.list_management_options = fields.list_management_options;
            request.email_tags = fields.email_tags;
        }
        request.tenant_name = original_message
            .with_headers(|headers| self.get_tenant(headers))
            .unwrap_or_else(|| Ok(self.tenant.clone()))?;

        Ok(request)
    }

    /// `getRawData($message)`: the message without its metadata headers,
    /// which are sent as email tags.
    fn get_raw_data(message: &SentMessage) -> Result<Vec<u8>> {
        let original_message = message.get_original_message();

        let metadata_names: Vec<String> = original_message
            .with_headers(|headers| {
                headers
                    .all()
                    .filter(|(_, header)| MetadataHeader::is(header))
                    .map(|(name, _)| name.to_owned())
                    .collect()
            })
            .unwrap_or_default();

        if metadata_names.is_empty() {
            return message.to_string();
        }

        // the metadata is sent as email tags, it must not leak into the delivered email
        let original_message = original_message.clone_message();
        let message_id = message.get_message_id().to_owned();
        original_message
            .with_headers_mut(|headers| -> Result<()> {
                for name in &metadata_names {
                    headers.remove(name);
                }
                if !headers.has("Message-ID") {
                    headers.add_id_header("Message-ID", [message_id])?;
                }
                Ok(())
            })
            .transpose()?;

        Ok(original_message.lock().to_string()?)
    }
}

/// The SES request fields that headers of a `Message` give.
#[derive(Debug, Default)]
pub(crate) struct SesFields {
    pub(crate) configuration_set_name: Option<String>,
    pub(crate) source_arn: Option<String>,
    pub(crate) list_management_options: Option<ListManagementOptions>,
    pub(crate) email_tags: Option<Vec<MessageTag>>,
}

/// The `X-SES-*` headers and the metadata headers as request fields.
pub(crate) fn ses_fields(headers: &Headers) -> Result<SesFields> {
    let mut fields = SesFields::default();
    if let Some(header) = headers.get("X-SES-CONFIGURATION-SET") {
        fields.configuration_set_name = Some(lossy(header.get_body_as_string()?));
    }
    if let Some(header) = headers.get("X-SES-SOURCE-ARN") {
        fields.source_arn = Some(lossy(header.get_body_as_string()?));
    }
    if let Some(header) = headers.get("X-SES-LIST-MANAGEMENT-OPTIONS") {
        fields.list_management_options = list_management_options(&header.get_body_as_string()?)?;
    }
    for (_, header) in headers.all() {
        if let Some(key) = MetadataHeader::get_key(header) {
            fields
                .email_tags
                .get_or_insert_with(Vec::new)
                .push(MessageTag {
                    name: key.to_owned(),
                    value: lossy(header_value(header)),
                });
        }
    }
    Ok(fields)
}

/// `preg_match()` of the `X-SES-LIST-MANAGEMENT-OPTIONS` header, filtered
/// to its `ContactListName` and `TopicName` groups.
fn list_management_options(value: &[u8]) -> Result<Option<ListManagementOptions>> {
    let regex =
        Pcre::new(LIST_MANAGEMENT_OPTIONS.as_bytes()).map_err(|e| Error::logic(e.to_string()))?;
    let Some(groups) = regex.captures_from(value, 0).unwrap_or(None) else {
        return Ok(None);
    };
    let group = |index: usize| {
        groups
            .get(index)
            .copied()
            .flatten()
            .and_then(|(start, end)| value.get(start..end))
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
    };
    Ok(Some(ListManagementOptions {
        contact_list_name: group(2).unwrap_or_default(),
        topic_name: group(4),
    }))
}

/// `$header->getValue()` of an unstructured header.
pub(crate) fn header_value(header: &Header) -> Vec<u8> {
    match header {
        Header::Unstructured(h) => h.get_value().to_vec(),
        Header::Parameterized(h) => h.get_value().to_vec(),
        _ => Vec::new(),
    }
}

/// Bytes as a string of the SES client.
pub(crate) fn lossy(bytes: impl AsRef<[u8]>) -> String {
    String::from_utf8_lossy(bytes.as_ref()).into_owned()
}

/// PHP's truthiness of a string.
fn truthy(s: &str) -> bool {
    !s.is_empty() && s != "0"
}

/// An async-aws exception that the transport does not catch.
pub(crate) fn aws_exception(e: AwsError) -> Error {
    let class = e.class().to_owned();
    let message = e.get_message().to_owned();
    let code = e.get_code();
    Error::new(
        Class::Other(vec![
            class,
            "AsyncAws\\Core\\Exception\\Exception".to_owned(),
            "Throwable".to_owned(),
        ]),
        message,
    )
    .with_code(code)
    .with_previous(Arc::new(e))
}

/// `$response->getInfo('debug') ?? ''`.
fn debug_info(response: &Response) -> String {
    match response.get_info(Some("debug")) {
        Value::Null => String::new(),
        value => value
            .to_php_string()
            .map_or_default(|text| text.to_string_lossy().into_owned()),
    }
}

/// `AbstractTransport::stringifyAddresses()`: `$address->toString()` of
/// each address.
fn stringify_addresses(addresses: &[Address]) -> Result<Vec<String>> {
    addresses
        .iter()
        .map(|address| Ok(lossy(address.to_string()?)))
        .collect()
}

/// `assertEquals()` of two transports: the same client and tenant.
impl PartialEq for SesHttpAsyncAwsTransport {
    fn eq(&self, other: &Self) -> bool {
        self.same_client(other) && self.tenant == other.tenant
    }
}

impl fmt::Display for SesHttpAsyncAwsTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ses+https://{}@{}", self.access_key_id(), self.host())
    }
}

impl TransportInterface for SesHttpAsyncAwsTransport {
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        self.send_with(&self.to_string(), message, envelope, |sent_message| {
            self.get_request(sent_message, stringify_addresses)
        })
    }

    fn abstract_transport(&self) -> Option<&symfony_mailer::transport::AbstractTransport> {
        Some(&self.base)
    }
}
