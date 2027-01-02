<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-doctrine-messenger

Port of [symfony/doctrine-messenger](https://github.com/symfony/doctrine-messenger)
v8.2.3 (`c0a0d5a3`): the Doctrine DBAL transport of symfony/messenger, on
the doctrine/dbal port (`php2rust-doctrine-dbal`).

| PHP | Rust |
| --- | --- |
| `Transport\Connection` | `transport::Connection` (`build_configuration()`, `new()`; `send()`, `get()`, `ack()`, `reject()`, `keepalive()`, `setup()`, `get_message_count()`, `send_batch()`, `find_all()`, `find_all_in_batches()`, `find()`, `configure_schema()`, `reset()`) |
| the methods of `Connection` that the receiver and sender call | `ConnectionInterface` (what upstream's tests mock) |
| `Doctrine\DBAL\Connection`, its query builder and schema manager | `transport::DbalConnection`, `QueryBuilderInterface`, `SchemaManagerInterface` (implemented for the DBAL port's types; upstream's tests mock them) |
| `Transport\PostgreSqlConnection` | `transport::PostgreSqlConnection` (`listen()`, `wait_for_notify()`, `is_listening()`; `UNLISTEN` on drop) |
| `DoctrineReceivedStamp`, `DoctrineReceiver`, `DoctrineSender`, `DoctrineTransport`, `DoctrineTransportFactory` | the same |
| `Doctrine\Persistence\ConnectionRegistry` | `ConnectionRegistry` (`get_connection()`) |
| `Inbox\DoctrineInbox` | `inbox::DoctrineInbox` |
| `EventListener\PostgreSqlNotifyOnIdleListener` | `event_listener::PostgreSqlNotifyOnIdleListener` |
| the exceptions | symfony-messenger's `MessengerException` with upstream's messages; a DBAL error is the DBAL port's exception |

- The DBAL port's pgsql driver has `pg_get_notify()` (its native
  connection, `PgSql`), which `getPgSqlNotification()` waits on; its
  `pdo_pgsql` driver has no `getNotify()` yet. The factory makes a
  `PostgreSqlConnection` only when `use_notify` is set, the platform is
  PostgreSQL and `DbalConnection::supports_notify()` is true (the pgsql
  driver). Otherwise it makes a plain `Connection`, which polls.
- `PostgreSqlConnection::destruct()` is `__destruct()`, which a test calls
  directly; dropping the connection calls it.
- symfony-messenger got `WorkerRunningEvent::skip_sleep()` (upstream
  v8.1.15), which the listener uses.

## Tests

`tests/` holds the upstream tests. The mocks of the DBAL connection, its
query builder and result, `Connection` and `SerializerInterface` are in
`tests/support.rs`. `DoctrineIntegrationTest` runs on SQLite in memory. The
PostgreSQL tests run against a server (`POSTGRES_HOST`, user `postgres`,
password `password`; `PGBOUNCER_HOST` for the pgbouncer test) and skip
without one, one test at a time. `DoctrinePostgreSqlNotifyIntegrationTest`
runs on the pgsql driver, as upstream's does.

N/A: `PostgreSqlConnectionTest` `testSerialize` and
`testUnserialize` (PHP `serialize()`), the 2 signal tests of
`DoctrineReceiverTest` and `DoctrinePostgreSqlKeepaliveIntegrationTest`
(pcntl signals).
