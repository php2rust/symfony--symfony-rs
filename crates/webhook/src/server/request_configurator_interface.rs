//! `RequestConfiguratorInterface`.
//!
//! Upstream: symfony/webhook Server/RequestConfiguratorInterface.php

use symfony_http_client::http_options::HttpOptions;
use symfony_remote_event::RemoteEvent;

use crate::exception::Result;

/// `RequestConfiguratorInterface`.
pub trait RequestConfiguratorInterface: Send + Sync {
    /// `configure($event, $secret, $options)`.
    ///
    /// # Errors
    ///
    /// What the configurator throws.
    fn configure(&self, event: &RemoteEvent, secret: &str, options: &mut HttpOptions)
    -> Result<()>;
}
