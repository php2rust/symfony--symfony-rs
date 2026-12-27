//! The AMQP transport (symfony/amqp-messenger's `Transport` namespace).
//!
//! Upstream: none

pub mod amqp_factory;
pub mod amqp_priority_stamp;
pub mod amqp_received_stamp;
pub mod amqp_receiver;
pub mod amqp_sender;
pub mod amqp_stamp;
pub mod amqp_transport;
pub mod amqp_transport_factory;
pub mod connection;

pub use amqp_factory::{AmqpFactory, DefaultAmqpFactory};
pub use amqp_priority_stamp::AmqpPriorityStamp;
pub use amqp_received_stamp::AmqpReceivedStamp;
pub use amqp_receiver::AmqpReceiver;
pub use amqp_sender::AmqpSender;
pub use amqp_stamp::AmqpStamp;
pub use amqp_transport::AmqpTransport;
pub use amqp_transport_factory::AmqpTransportFactory;
pub use connection::{BatchMessage, Connection, ConnectionInterface};
