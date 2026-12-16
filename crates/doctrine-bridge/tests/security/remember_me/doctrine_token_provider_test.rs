//! Port of Symfony\Bridge\Doctrine\Tests\Security\RememberMe\DoctrineTokenProviderTest
//! and `DoctrineTokenProviderPostgresTest`.
//!
//! Each test runs on an in-memory SQLite database (`sqlite` case) and on
//! the PostgreSQL server of `POSTGRES_HOST` (`postgres` case, user
//! `postgres`, password `password`), which is skipped with a note when the
//! variable is not set. The PostgreSQL cases share one table, so they run
//! one at a time.
//!
//! Upstream: symfony/doctrine-bridge Tests/Security/RememberMe/DoctrineTokenProviderTest.php Tests/Security/RememberMe/DoctrineTokenProviderPostgresTest.php

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php_value::datetime::{DateTimeImmutable, date_default_timezone_get};
use php_value::{PhpArray, Value};
use php2rust_doctrine_dbal::{DriverManager, ParameterTypes};
use php2rust_doctrine_orm::run_now::run_now;
use rstest::rstest;
use symfony_doctrine_bridge::security::remember_me::DoctrineTokenProvider;
use symfony_security_core::authentication::remember_me::{
    PersistentToken, PersistentTokenInterface, TokenProviderInterface, TokenVerifierInterface,
};
use symfony_security_core::exception::Class;

/// The database of a case.
#[derive(Debug, Clone, Copy)]
enum Backend {
    Sqlite,
    Postgres,
}

/// The PostgreSQL cases share the `rememberme_token` table.
static POSTGRES: Mutex<()> = Mutex::new(());

/// A provider, and for PostgreSQL the lock on its table.
struct Bootstrapped {
    provider: DoctrineTokenProvider,
    _table: Option<MutexGuard<'static, ()>>,
}

/// `new \DateTimeImmutable($text)` (and `new \DateTime($text)`): a date,
/// or `-N seconds` before now (which `date_create` does not read).
fn date(text: &str) -> DateTimeImmutable {
    if let Some(seconds) = text
        .strip_prefix('-')
        .and_then(|rest| rest.strip_suffix(" seconds"))
    {
        let now = DateTimeImmutable::now(date_default_timezone_get());
        return DateTimeImmutable::from_timestamp(
            now.timestamp() - seconds.parse::<i64>().unwrap(),
            now.microsecond(),
            now.timezone(),
        );
    }
    php_value::date_create::date_create(text.as_bytes(), None)
        .unwrap()
        .unwrap()
}

/// `random_bytes($length)`: random enough for a series of a test.
fn random_bytes(length: usize) -> Vec<u8> {
    let state = RandomState::new();
    (0..length)
        .map(|i| {
            let mut hasher = state.build_hasher();
            hasher.write_usize(i);
            hasher.finish().to_le_bytes()[0]
        })
        .collect()
}

fn base64_encode(bytes: &[u8]) -> String {
    php_value::base64::encode(bytes)
}

fn execute(conn: &php2rust_doctrine_dbal::Connection, sql: &str) {
    run_now(async {
        conn.execute_statement(sql, &PhpArray::new(), &ParameterTypes::new())
            .await
            .unwrap();
        Ok(())
    })
    .unwrap();
}

/// `bootstrapProvider()`, or `None` for PostgreSQL without
/// `POSTGRES_HOST` (`setUpBeforeClass()` skips the class).
fn bootstrap_provider(backend: Backend) -> Option<Bootstrapped> {
    let mut params = PhpArray::new();
    let (create, table) = match backend {
        Backend::Sqlite => {
            params.insert("driver", Value::from("pdo_sqlite"));
            params.insert("memory", Value::Bool(true));
            (
                "CREATE TABLE rememberme_token (\n    series   char(88)     UNIQUE PRIMARY KEY NOT NULL,\n    value    char(88)     NOT NULL,\n    lastUsed datetime     NOT NULL,\n    class    varchar(100) NOT NULL,\n    username varchar(200) NOT NULL\n);",
                None,
            )
        }
        Backend::Postgres => {
            let Ok(host) = std::env::var("POSTGRES_HOST") else {
                eprintln!("skipped: Missing POSTGRES_HOST env variable");
                return None;
            };
            params.insert("driver", Value::from("pdo_pgsql"));
            params.insert("host", Value::from(host));
            params.insert("user", Value::from("postgres"));
            params.insert("password", Value::from("password"));
            (
                "CREATE TABLE rememberme_token (\n    series   CHAR(88)     UNIQUE PRIMARY KEY NOT NULL,\n    value    VARCHAR(88)  NOT NULL, -- CHAR(88) adds spaces at the end\n    lastUsed TIMESTAMP    NOT NULL,\n    class    VARCHAR(100) NOT NULL,\n    username VARCHAR(200) NOT NULL\n);",
                Some(POSTGRES.lock().unwrap_or_else(PoisonError::into_inner)),
            )
        }
    };
    let connection = DriverManager::get_connection(params, None).unwrap();
    if table.is_some() {
        execute(&connection, "DROP TABLE IF EXISTS rememberme_token;");
    }
    execute(&connection, create);

    Some(Bootstrapped {
        provider: DoctrineTokenProvider::new(Arc::new(connection)),
        _table: table,
    })
}

fn token(series: &str, value: &str) -> PersistentToken {
    PersistentToken::new("someUser", series, value, &date("2013-01-26T18:23:51")).unwrap()
}

/// `assertEquals()` on tokens: the same fields, the same instant.
fn fields(token: &dyn PersistentTokenInterface) -> (String, String, String, String) {
    (
        token.get_user_identifier().to_owned(),
        token.get_series().to_owned(),
        token.get_token_value().to_owned(),
        token.get_last_used().format("U.u"),
    )
}

#[rstest]
#[case::sqlite(Backend::Sqlite)]
#[case::postgres(Backend::Postgres)]
fn testCreateNewToken(#[case] backend: Backend) {
    let Some(Bootstrapped { provider, _table }) = bootstrap_provider(backend) else {
        return;
    };

    let token = token("someSeries", "tokenValue");
    provider.create_new_token(Arc::new(token.clone())).unwrap();

    assert_eq!(
        fields(
            provider
                .load_token_by_series("someSeries")
                .unwrap()
                .as_ref()
        ),
        fields(&token)
    );
}

#[rstest]
#[case::sqlite(Backend::Sqlite)]
#[case::postgres(Backend::Postgres)]
fn testLoadTokenBySeriesThrowsNotFoundException(#[case] backend: Backend) {
    let Some(Bootstrapped { provider, _table }) = bootstrap_provider(backend) else {
        return;
    };

    let error = provider.load_token_by_series("someSeries").unwrap_err();
    assert!(matches!(error.class, Class::TokenNotFound), "{error:?}");
}

#[rstest]
#[case::sqlite(Backend::Sqlite)]
#[case::postgres(Backend::Postgres)]
fn testUpdateToken(#[case] backend: Backend) {
    let Some(Bootstrapped { provider, _table }) = bootstrap_provider(backend) else {
        return;
    };

    provider
        .create_new_token(Arc::new(token("someSeries", "tokenValue")))
        .unwrap();
    let last_used = date("2014-06-26T22:03:46");
    provider
        .update_token("someSeries", "newValue", &last_used)
        .unwrap();
    let token = provider.load_token_by_series("someSeries").unwrap();

    assert_eq!(
        ("newValue".to_owned(), last_used.format("U.u")),
        (
            token.get_token_value().to_owned(),
            token.get_last_used().format("U.u")
        )
    );
}

#[rstest]
#[case::sqlite(Backend::Sqlite)]
#[case::postgres(Backend::Postgres)]
fn testDeleteToken(#[case] backend: Backend) {
    let Some(Bootstrapped { provider, _table }) = bootstrap_provider(backend) else {
        return;
    };
    provider
        .create_new_token(Arc::new(token("someSeries", "tokenValue")))
        .unwrap();
    provider.delete_token_by_series("someSeries").unwrap();

    let error = provider.load_token_by_series("someSeries").unwrap_err();
    assert!(matches!(error.class, Class::TokenNotFound), "{error:?}");
}

/// The steps of the parallel request tests: the token is created with
/// `oldValue`, updated with `newValue` (the previous one kept with
/// `previous_last_used`), then read again. Gives the stored value and
/// whether the new and the old values verify.
fn parallel_request(
    backend: Backend,
    series: &str,
    previous_last_used: &str,
) -> Option<(String, bool, bool)> {
    let Bootstrapped { provider, _table } = bootstrap_provider(backend)?;
    let (old_value, new_value) = ("oldValue", "newValue");

    // setup existing token
    let token = token(series, old_value);
    provider.create_new_token(Arc::new(token.clone())).unwrap();

    // new request comes in requiring remember-me auth, which updates the token
    provider
        .update_existing_token(&token, new_value, &date(previous_last_used))
        .unwrap();
    provider
        .update_token(series, new_value, &date("-5 seconds"))
        .unwrap();

    // parallel request comes in with the old remember-me cookie and session, which also requires reauth
    let token = provider.load_token_by_series(series).unwrap();
    Some((
        token.get_token_value().to_owned(),
        provider.verify_token(token.as_ref(), new_value).unwrap(),
        provider.verify_token(token.as_ref(), old_value).unwrap(),
    ))
}

#[rstest]
#[case::sqlite(Backend::Sqlite)]
#[case::postgres(Backend::Postgres)]
fn testVerifyOutdatedTokenAfterParallelRequest(#[case] backend: Backend) {
    let series = base64_encode(&random_bytes(64));
    let Some(result) = parallel_request(backend, &series, "-5 seconds") else {
        return;
    };

    // new token is valid; old token is still valid
    assert_eq!(("newValue".to_owned(), true, true), result);
}

#[rstest]
#[case::sqlite(Backend::Sqlite)]
#[case::postgres(Backend::Postgres)]
fn testVerifyOutdatedTokenAfterParallelRequestFailsAfter60Seconds(#[case] backend: Backend) {
    let series = base64_encode(&random_bytes(64));
    let Some(result) = parallel_request(backend, &series, "-61 seconds") else {
        return;
    };

    // new token is valid; old token is not valid anymore after 60 seconds
    assert_eq!(("newValue".to_owned(), true, false), result);
}

#[rstest]
#[case::sqlite(Backend::Sqlite)]
#[case::postgres(Backend::Postgres)]
fn testVerifyOutdatedTokenAfterParallelRequestWithASeriesGeneratedByTheHandler(
    #[case] backend: Backend,
) {
    // the series generated by PersistentRememberMeHandler carry no base64 padding
    let series: String = base64_encode(&random_bytes(33))
        .chars()
        .map(|c| match c {
            '+' => '-',
            '/' => '_',
            '=' => '~',
            c => c,
        })
        .collect();
    let Some(result) = parallel_request(backend, &series, "-5 seconds") else {
        return;
    };

    assert_eq!(("newValue".to_owned(), true, true), result);
}
