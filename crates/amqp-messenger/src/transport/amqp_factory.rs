//! Port of Symfony\Component\Messenger\Bridge\Amqp\Transport\AmqpFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amqp-messenger Transport/AmqpFactory.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_messenger::exception::Result;

use crate::ext_amqp::{
    AmqpChannel, AmqpConnection, AmqpException, AmqpExceptionClass, AmqpExchange, AmqpQueue,
};
use crate::lapin_client::{LapinChannel, LapinConnection, LapinExchange, LapinQueue};

/// `AmqpFactory`: makes the extension's objects. The connection,
/// channel, queue and exchange of [`DefaultAmqpFactory`] are the lapin
/// ones; tests give their own factory.
pub trait AmqpFactory: Send + Sync {
    /// `createConnection($credentials)`.
    ///
    /// # Errors
    ///
    /// `\AMQPConnectionException` for invalid credentials.
    fn create_connection(&self, credentials: &PhpArray) -> Result<Arc<dyn AmqpConnection>>;

    /// `createChannel($connection)`.
    ///
    /// # Errors
    ///
    /// `\AMQPConnectionException` when the connection is not open.
    fn create_channel(&self, connection: &Arc<dyn AmqpConnection>) -> Result<Arc<dyn AmqpChannel>>;

    /// `createQueue($channel)`.
    ///
    /// # Errors
    ///
    /// `\AMQPConnectionException` when the channel is not open.
    fn create_queue(&self, channel: &Arc<dyn AmqpChannel>) -> Result<Arc<dyn AmqpQueue>>;

    /// `createExchange($channel)`.
    ///
    /// # Errors
    ///
    /// `\AMQPConnectionException` when the channel is not open.
    fn create_exchange(&self, channel: &Arc<dyn AmqpChannel>) -> Result<Arc<dyn AmqpExchange>>;
}

/// `new AmqpFactory()`: the objects of the lapin client.
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultAmqpFactory;

impl DefaultAmqpFactory {
    /// `new AmqpFactory()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

fn foreign(what: &str) -> symfony_messenger::exception::Throwable {
    AmqpException::new(
        AmqpExceptionClass::Connection,
        format!("The {what} was not made by this factory."),
    )
    .into_throwable()
}

/// A trait object as the lapin type it was made from.
fn downcast<T: Any + Send + Sync>(value: Arc<dyn Any + Send + Sync>) -> Option<Arc<T>> {
    value.downcast::<T>().ok()
}

impl AmqpFactory for DefaultAmqpFactory {
    fn create_connection(&self, credentials: &PhpArray) -> Result<Arc<dyn AmqpConnection>> {
        Ok(Arc::new(LapinConnection::new(credentials)?))
    }

    fn create_channel(&self, connection: &Arc<dyn AmqpConnection>) -> Result<Arc<dyn AmqpChannel>> {
        let connection =
            downcast::<LapinConnection>(Arc::clone(connection) as Arc<dyn Any + Send + Sync>)
                .ok_or_else(|| foreign("connection"))?;
        Ok(Arc::new(LapinChannel::new(connection)?))
    }

    fn create_queue(&self, channel: &Arc<dyn AmqpChannel>) -> Result<Arc<dyn AmqpQueue>> {
        let channel = downcast::<LapinChannel>(Arc::clone(channel) as Arc<dyn Any + Send + Sync>)
            .ok_or_else(|| foreign("channel"))?;
        Ok(Arc::new(LapinQueue::new(channel)))
    }

    fn create_exchange(&self, channel: &Arc<dyn AmqpChannel>) -> Result<Arc<dyn AmqpExchange>> {
        let channel = downcast::<LapinChannel>(Arc::clone(channel) as Arc<dyn Any + Send + Sync>)
            .ok_or_else(|| foreign("channel"))?;
        Ok(Arc::new(LapinExchange::new(channel)))
    }
}
