<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-amp-sql-messenger

Port of [symfony/amp-sql-messenger](https://github.com/symfony/amp-sql-messenger)
v8.2.2: a transport of symfony/messenger that keeps its queue in a table of
an SQLite, MySQL, MariaDB or PostgreSQL database.

| PHP | Rust |
| --- | --- |
| `Transport\Connection` and its options | `transport::Connection`, `transport::connection::Configuration` |
| `Transport\Backend\*` | `transport::backend::{BackendInterface, SqliteBackend, MysqlBackend, PostgresBackend}` |
| `AmpSqlReceivedStamp`, `AmpSqlReceiver`, `AmpSqlSender`, `AmpSqlTransport`, `AmpSqlTransportFactory` | the same |
| `Amp\Sql\SqlConnection`, `SqlTransaction`, `SqlResult` and the errors | `sql::{SqlConnection, SqlTransaction, SqlResult, SqlError}` |
| `SqliteConfig`, `MysqlConfig`, `PostgresConfig` and the connection pools | the same in `sql`, `sql::SqlConnectionPool` |

The features `mysql` and `postgres` have the drivers of these servers, as
upstream needs `amphp/mysql` and `amphp/postgres`. SQLite is always there.

Differences from PHP:

- Upstream's calls suspend the calling fiber of the Revolt event loop. Here
  they block the calling thread; other threads can use the transport at the
  same time. The drivers are the ones of the doctrine/dbal port, so an error
  of a server has the message that PDO gives it.
- An idle connection is closed after `idle_timeout` seconds when the pool is
  used the next time, not by a timer.
- An error has no trace, so it cannot expose the contents of a message.

`AmpSqlDatabaseIntegrationTest` runs against servers at
`AMP_SQL_MYSQL_DSN` and `AMP_SQL_POSTGRES_DSN` (by default on this
computer) and skips without them.

The feature `dependency-injection` has
`dependency_injection::register_classes()`, which gives the constructor of
the transport factory to a container.
