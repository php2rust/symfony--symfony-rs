//! Port of Symfony\Component\Messenger\Bridge\AmpSql\Tests\Transport\AmpSqlEventLoopIntegrationTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amp-sql-messenger Tests/Transport/AmpSqlEventLoopIntegrationTest.php

use std::sync::Arc;

use php2rs_rustfony_amp_sql_messenger::sql::SqlConnection;
use php2rs_rustfony_amp_sql_messenger::transport::backend::SqliteBackend;
use php2rs_rustfony_amp_sql_messenger::transport::connection::Configuration;
use php2rs_rustfony_amp_sql_messenger::transport::{AmpSqlTransport, Connection};
use symfony_messenger::transport::receiver::MessageCountAwareInterface;
use symfony_messenger::transport::sender::SenderInterface;
use symfony_messenger::transport::{CloseableTransportInterface, SetupableTransportInterface};

use crate::support::{DatabaseFile, delay, dummy, php_serializer};

/// Only the calling thread waits, as only the calling fiber does upstream.
#[test]
fn testQueueOperationSuspendsTheCallingFiber() {
    let database = DatabaseFile::new();
    let transport_pool = database.pool(1);
    let locker_pool = database.pool(1);
    let transport = AmpSqlTransport::new(
        Arc::new(Connection::new(
            Box::new(move || Ok(Arc::new(transport_pool.clone()))),
            Box::new(SqliteBackend),
            Configuration::default(),
        )),
        php_serializer(),
    );

    transport.setup().unwrap();
    let transaction = locker_pool.begin_transaction().unwrap();
    std::thread::scope(|scope| {
        let future = scope.spawn(|| transport.send(dummy("cooperative", vec![])));
        let timer = scope.spawn(|| delay(0.02));

        timer.join().unwrap();
        assert!(!future.is_finished());

        transaction.commit().unwrap();
        future.join().unwrap().unwrap();
    });
    assert_eq!(1, transport.get_message_count().unwrap());

    transport.close().unwrap();
    locker_pool.close();
}
