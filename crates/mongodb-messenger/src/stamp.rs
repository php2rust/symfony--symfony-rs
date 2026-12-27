//! The stamps: `Symfony\Component\Messenger\Bridge\MongoDb\Stamp`.
//!
//! Upstream: none

pub mod mongo_db_received_stamp;
pub mod mongo_db_session_stamp;

pub use mongo_db_received_stamp::MongoDbReceivedStamp;
pub use mongo_db_session_stamp::MongoDbSessionStamp;
