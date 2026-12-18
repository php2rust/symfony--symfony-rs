//! `Transport`: posts the event to the subscriber's URL.
//!
//! Upstream: symfony/webhook Server/Transport.php

use std::fmt;
use std::sync::Arc;

use symfony_http_client::contracts::HttpClientInterface;
use symfony_http_client::http_options::HttpOptions;
use symfony_remote_event::RemoteEvent;

use super::request_configurator_interface::RequestConfiguratorInterface;
use super::transport_interface::TransportInterface;
use crate::exception::Result;
use crate::subscriber::Subscriber;

/// `Transport`.
#[derive(Clone)]
pub struct Transport {
    client: Arc<dyn HttpClientInterface>,
    headers: Arc<dyn RequestConfiguratorInterface>,
    body: Arc<dyn RequestConfiguratorInterface>,
    signer: Arc<dyn RequestConfiguratorInterface>,
}

impl Transport {
    /// `new Transport($client, $headers, $body, $signer)`.
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        headers: Arc<dyn RequestConfiguratorInterface>,
        body: Arc<dyn RequestConfiguratorInterface>,
        signer: Arc<dyn RequestConfiguratorInterface>,
    ) -> Self {
        Self {
            client,
            headers,
            body,
            signer,
        }
    }
}

impl fmt::Debug for Transport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Transport").finish_non_exhaustive()
    }
}

impl TransportInterface for Transport {
    fn send(&self, subscriber: &Subscriber, event: &RemoteEvent) -> Result<()> {
        let mut options = HttpOptions::new();

        self.headers
            .configure(event, subscriber.get_secret(), &mut options)?;
        self.body
            .configure(event, subscriber.get_secret(), &mut options)?;
        self.signer
            .configure(event, subscriber.get_secret(), &mut options)?;

        // Subscriber URLs are not URI templates
        let url = subscriber.get_url().replace('{', "%7B").replace('}', "%7D");
        self.client
            .request("POST", url.as_bytes(), options.to_array())?;
        Ok(())
    }
}
