//! The Amazon SQS transport (symfony/amazon-sqs-messenger's `Transport`
//! namespace).
//!
//! Upstream: none

pub mod amazon_sqs_fair_queue_stamp;
pub mod amazon_sqs_fifo_stamp;
pub mod amazon_sqs_received_stamp;
pub mod amazon_sqs_receiver;
pub mod amazon_sqs_sender;
pub mod amazon_sqs_transport;
pub mod amazon_sqs_transport_factory;
pub mod amazon_sqs_xray_trace_header_stamp;
pub mod connection;
pub mod sender_stamps;

pub use amazon_sqs_fair_queue_stamp::AmazonSqsFairQueueStamp;
pub use amazon_sqs_fifo_stamp::AmazonSqsFifoStamp;
pub use amazon_sqs_received_stamp::AmazonSqsReceivedStamp;
pub use amazon_sqs_receiver::AmazonSqsReceiver;
pub use amazon_sqs_sender::AmazonSqsSender;
pub use amazon_sqs_transport::AmazonSqsTransport;
pub use amazon_sqs_transport_factory::AmazonSqsTransportFactory;
pub use amazon_sqs_xray_trace_header_stamp::AmazonSqsXrayTraceHeaderStamp;
pub use connection::{
    AsyncAwsThrowable, Connection, ConnectionInterface, SqsApi, SqsEnvelope, SqsMessage, StsApi,
    is_async_aws_exception,
};
