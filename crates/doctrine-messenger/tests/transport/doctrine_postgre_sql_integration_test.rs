//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Tests\Transport\DoctrinePostgreSqlIntegrationTest.php.
//!
//! Needs `POSTGRES_HOST` (user `postgres`, password `password`); skips
//! without it.
//!
//! Upstream: symfony/doctrine-messenger Tests/Transport/DoctrinePostgreSqlIntegrationTest.php

use std::sync::{Arc, Mutex, MutexGuard};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_doctrine_messenger::transport::connection::NewMessage;
use php2rs_rustfony_doctrine_messenger::transport::{
    ConnectionInterface, DbalConnection, DoctrineReceiver, PostgreSqlConnection,
};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _};
use symfony_messenger::cooldown::MultiplierCooldownStrategy;
use symfony_messenger::event_listener::StopWorkerOnMessageLimitListener;
use symfony_messenger::handler::{HandlerDescriptor, HandlersLocator};
use symfony_messenger::middleware::HandleMessageMiddleware;
use symfony_messenger::transport::receiver::Receiver;
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};
use symfony_messenger::worker::{RunOptions, WorkerOptions};
use symfony_messenger::{Envelope, MessageBus, Worker};

use crate::support::{
    DUMMY_MESSAGE, count_rows, drop_queue_table, dummy, fetch_first_column, lock, map,
    postgre_sql_driver_connection, register_dummy, send_and_get, serial, string_of,
};

fn table(extra: Vec<(&str, Value)>) -> php2rs_compatibility_tools::value::PhpArray {
    let mut configuration = map(extra);
    configuration.insert("table_name", Value::from("queue_table"));
    configuration
}

#[test]
fn testPostgreSqlConnectionSendAndGet() {
    let _serial = serial();
    let Some(driver) = postgre_sql_driver_connection("POSTGRES_HOST") else {
        return;
    };
    let connection = PostgreSqlConnection::new(
        table(vec![]),
        Arc::clone(&driver) as Arc<dyn DbalConnection>,
    );
    connection.setup().unwrap();

    send_and_get(&connection, &connection);

    drop(connection);
    drop_queue_table(&driver);
}

#[test]
fn testSkipLocked() {
    let _serial = serial();
    let Some(driver) = postgre_sql_driver_connection("POSTGRES_HOST") else {
        return;
    };
    let setup = PostgreSqlConnection::new(
        table(vec![]),
        Arc::clone(&driver) as Arc<dyn DbalConnection>,
    );
    setup.setup().unwrap();

    let connection = PostgreSqlConnection::new(
        table(vec![("skip_locked", Value::Bool(true))]),
        Arc::clone(&driver) as Arc<dyn DbalConnection>,
    );

    send_and_get(&connection, &connection);

    drop(connection);
    drop(setup);
    drop_queue_table(&driver);
}

/// `setUp()`: a connection on `queue_table`.
fn set_up() -> Option<(
    MutexGuard<'static, ()>,
    Arc<php2rust_doctrine_dbal::Connection>,
    Arc<PostgreSqlConnection>,
)> {
    let serial = serial();
    let driver = postgre_sql_driver_connection("POSTGRES_HOST")?;
    let connection = Arc::new(PostgreSqlConnection::new(
        table(vec![]),
        Arc::clone(&driver) as Arc<dyn DbalConnection>,
    ));
    connection.setup().unwrap();
    Some((serial, driver, connection))
}

#[test]
fn testSendBatchReturnsTheIds() {
    let Some((_serial, driver, connection)) = set_up() else {
        return;
    };
    let message = |text: &str| NewMessage {
        body: format!("{{\"message\": \"{text}\"}}").into(),
        headers: Value::Array(PhpArray::new()),
        delay: 0,
    };
    let ids = connection
        .send_batch(&[
            (Key::from("a"), message("a")),
            (Key::from("b"), message("b")),
        ])
        .unwrap();

    assert_eq!(
        ["a", "b"].map(Key::from).to_vec(),
        ids.iter().map(|(key, _)| key.clone()).collect::<Vec<_>>()
    );
    for (_, id) in &ids {
        let next = connection.get(1).unwrap().unwrap();
        assert_eq!(id, &string_of(next[0].get(&Key::from("id")).unwrap()));
    }

    drop(connection);
    drop_queue_table(&driver);
}

/// `terminateBackend()`: the server ends the connection of `driver`.
fn terminate_backend(driver: &php2rust_doctrine_dbal::Connection) {
    let pid = &fetch_first_column(driver, "SELECT pg_backend_pid()")[0];
    let admin = postgre_sql_driver_connection("POSTGRES_HOST").unwrap();
    fetch_first_column(&admin, &format!("SELECT pg_terminate_backend({pid}, 5000)"));
    admin.close();
}

#[test]
fn testWorkerWithACooldownStrategySurvivesALostConnection() {
    let Some((_serial, driver, connection)) = set_up() else {
        return;
    };
    register_dummy();
    let encoded = PhpSerializer::new()
        .encode(&Envelope::new(dummy("Hi"), Vec::new()))
        .unwrap();
    let Some(Value::String(body)) = encoded.get(&Key::from("body")) else {
        panic!("the serializer gives a body");
    };
    connection
        .send(body, &Value::Array(PhpArray::new()), 0)
        .unwrap();
    terminate_backend(&driver);

    let received = Arc::new(Mutex::new(Vec::new()));
    let messages = Arc::clone(&received);
    let handler_driver = Arc::clone(&driver);
    let handler = HandlerDescriptor::new(
        "Closure",
        Arc::new(move |arguments: &[Value]| {
            let Some(Value::Object(message)) = arguments.first() else {
                panic!("the handler gets the message");
            };
            lock(&messages).extend(message.properties().values().map(string_of));
            terminate_backend(&handler_driver);
            Ok(Value::Null)
        }),
        PhpArray::new(),
    );
    let bus = Arc::new(MessageBus::new(vec![Arc::new(
        HandleMessageMiddleware::new(
            Arc::new(HandlersLocator::new(vec![(
                DUMMY_MESSAGE.to_owned(),
                vec![handler],
            )])),
            false,
            None,
        ),
    )]));
    let dispatcher = Arc::new(EventDispatcher::new());
    dispatcher
        .add_subscriber(Arc::new(
            StopWorkerOnMessageLimitListener::new(1, None).unwrap(),
        ))
        .unwrap();

    let worker = Worker::new(
        vec![(
            "async".to_owned(),
            Arc::new(DoctrineReceiver::new(
                Arc::clone(&connection) as Arc<dyn ConnectionInterface>,
                None,
            )) as Receiver,
        )],
        bus,
        WorkerOptions {
            event_dispatcher: Some(dispatcher),
            cooldown_strategies: vec![(
                "async".to_owned(),
                Arc::new(MultiplierCooldownStrategy::new(1, 0, 2.0, 60_000, 0.1).unwrap()),
            )],
            ..WorkerOptions::default()
        },
    );
    worker
        .run(&RunOptions {
            sleep: 1000,
            time_limit: Some(10.0),
            ..RunOptions::default()
        })
        .unwrap();

    assert_eq!(vec!["Hi"], *lock(&received));
    assert_eq!(0, count_rows(&driver, "queue_table"));

    drop(worker);
    drop(connection);
    drop_queue_table(&driver);
}
