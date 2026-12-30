<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# PHP PDO

Private workspace crate (`php2rs-ext-pdo`): PHP's `\PDO` and
`\PDOStatement`, the part the Symfony ports call, on the driver-level
connections of the Doctrine DBAL port (`pdo_sqlite` and `pdo_pgsql`). It
ports no PHP file. symfony/lock (`symfony_lock::pdo`, which re-exports it)
and symfony/http-foundation's `PdoSessionHandler` use it. MIT. Unofficial,
not affiliated with or endorsed by Symfony or PHP.

- `PdoInterface` and `PdoStatementInterface` are what the ports call on a
  `\PDO` and a `\PDOStatement`. A test gives its own implementation where
  upstream's tests give a mock of `\PDO`.
- `Pdo` implements them over the DBAL drivers. A DSN of another driver
  gives PHP's `PDOException` "could not find driver".
- Errors are `PdoException`s: PHP's message, the SQLSTATE (`getCode()`)
  and the driver's code (`errorInfo[1]`).
