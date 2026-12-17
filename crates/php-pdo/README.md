# PHP PDO

Private workspace crate (`symfony-php-pdo`): PHP's `\PDO` and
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
