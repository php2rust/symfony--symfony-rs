//! Port of symfony/notifier Channel/BrowserChannel.php (feature
//! `http-foundation`): the notification as a flash message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Channel/BrowserChannel.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;

use super::ChannelInterface;
use crate::flash_message::{FlashMessageImportanceMapperInterface, ImportanceMapper};
use crate::notification::{Notification, SharedNotification};
use crate::recipient::RecipientInterface;
use crate::{Error, Result};

/// `final class BrowserChannel implements ChannelInterface`.
pub struct BrowserChannel {
    stack: RequestStack,
    mapper: Arc<dyn FlashMessageImportanceMapperInterface>,
}

impl BrowserChannel {
    /// `BrowserChannel::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Channel\\BrowserChannel";

    /// `new BrowserChannel($stack, $mapper)`; the mapper is a
    /// `DefaultFlashMessageImportanceMapper` by default.
    pub fn new(
        stack: RequestStack,
        mapper: Option<Arc<dyn FlashMessageImportanceMapperInterface>>,
    ) -> Self {
        Self {
            stack,
            mapper: mapper.unwrap_or_else(|| Arc::new(ImportanceMapper::DEFAULT)),
        }
    }
}

fn foreign(error: impl std::error::Error + Send + Sync + 'static) -> Error {
    Error::from_throwable(Box::new(error))
}

impl ChannelInterface for BrowserChannel {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn notify(
        &self,
        notification: &SharedNotification,
        _recipient: &dyn RecipientInterface,
        _transport_name: Option<&str>,
    ) -> Result<()> {
        let Some(request) = self.stack.get_current_request() else {
            return Ok(());
        };
        let mut message = notification.get_subject();
        let emoji = notification.get_emoji();
        if !emoji.is_empty() {
            message = format!("{emoji} {message}");
        }
        let session = request.with_mut(Request::get_session).map_err(foreign)?;
        let Some(aware) = session.as_flash_bag_aware() else {
            return Err(Error::other(
                vec!["Error".to_owned(), "Throwable".to_owned()],
                "Call to undefined method Symfony\\Component\\HttpFoundation\\Session\\SessionInterface::getFlashBag()",
            ));
        };
        let flash_bag = aware.get_flash_bag().map_err(foreign)?;
        let kind = self
            .mapper
            .flash_message_type_from_importance(&notification.get_importance())?;
        flash_bag
            .add(&kind, Value::string(message))
            .map_err(foreign)
    }

    fn supports(&self, _notification: &Notification, _recipient: &dyn RecipientInterface) -> bool {
        true
    }
}
