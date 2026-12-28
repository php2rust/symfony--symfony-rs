//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\Transport\AmazonSqsTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amazon-sqs-messenger Transport/AmazonSqsTransportFactory.php

use std::sync::Arc;

use async_aws_core::{SharedHttpClient, SharedLogger};
use php2rs_compatibility_tools::value::{Key, PhpArray};
use symfony_messenger::exception::Result;
use symfony_messenger::transport::serialization::SerializerInterface;
use symfony_messenger::transport::{Transport, TransportFactoryInterface};

use super::amazon_sqs_transport::AmazonSqsTransport;
use super::connection::Connection;

/// `preg_match('#^https://sqs\.[\w\-]+\.amazonaws\.(?:com(?:\.cn)?|eu)/.+#',
/// $dsn)`.
fn is_sqs_queue_url(dsn: &str) -> bool {
    let Some(rest) = dsn.strip_prefix("https://sqs.") else {
        return false;
    };
    let Some(region_end) =
        rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
    else {
        return false;
    };
    let (region, rest) = rest.split_at(region_end);
    if region.is_empty() {
        return false;
    }
    let Some(rest) = rest.strip_prefix(".amazonaws.") else {
        return false;
    };
    ["com.cn/", "com/", "eu/"].iter().any(|domain| {
        rest.strip_prefix(domain)
            .is_some_and(|path| path.chars().next().is_some_and(|c| c != '\n'))
    })
}

/// Makes the Amazon SQS transport for `sqs://` DSNs and SQS queue URLs.
#[derive(Default, Clone)]
pub struct AmazonSqsTransportFactory {
    logger: Option<SharedLogger>,
    http_client: Option<SharedHttpClient>,
}

impl AmazonSqsTransportFactory {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\Transport\\AmazonSqsTransportFactory";

    /// `new AmazonSqsTransportFactory($logger, $httpClient)`.
    #[must_use]
    pub const fn new(logger: Option<SharedLogger>, http_client: Option<SharedHttpClient>) -> Self {
        Self {
            logger,
            http_client,
        }
    }
}

impl TransportFactoryInterface for AmazonSqsTransportFactory {
    fn create_transport(
        &self,
        dsn: &str,
        options: &PhpArray,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Result<Transport> {
        let mut options = options.clone();
        options.remove(&Key::from("transport_name"));

        let handle_retries = !options
            .get(&Key::from("delete_on_rejection"))
            .is_some_and(php2rs_compatibility_tools::value::Value::is_truthy);

        Ok(Arc::new(
            AmazonSqsTransport::new(
                Arc::new(Connection::from_dsn(
                    dsn,
                    &options,
                    self.http_client.clone(),
                    self.logger.clone(),
                )?),
                Some(serializer),
                None,
                None,
                handle_retries,
            )
            .with_logger(self.logger.clone()),
        ))
    }

    fn supports(&self, dsn: &str, _options: &PhpArray) -> bool {
        dsn.starts_with("sqs://") || is_sqs_queue_url(dsn)
    }
}
