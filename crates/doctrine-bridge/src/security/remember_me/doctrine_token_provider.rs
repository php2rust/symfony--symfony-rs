//! Port of Symfony\Bridge\Doctrine\Security\RememberMe\DoctrineTokenProvider:
//! remember-me tokens in the `rememberme_token` table of a DBAL connection.
//!
//! The ported `PersistentToken` has no `getClass()` (as upstream's
//! security-core of this tree), so the `class` column is written empty.
//! Every token given to `updateExistingToken()` is taken as a
//! `PersistentToken`: the token interface gives no class to check.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Security/RememberMe/DoctrineTokenProvider.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::datetime::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rust_doctrine_dbal::schema::name::UnqualifiedName;
use php2rust_doctrine_dbal::schema::{Column, PrimaryKeyConstraint, Schema, Table};
use php2rust_doctrine_dbal::{
    Connection, Exception, ParameterType, ParameterTypes, WrapperParameterType,
};
use php2rust_doctrine_orm::run_now::run_now;
use symfony_security_core::authentication::remember_me::{
    PersistentToken, PersistentTokenInterface, PersistentTokenRef, TokenProviderInterface,
    TokenVerifierInterface,
};
use symfony_security_core::exception::{Class, Error};

/// `final class DoctrineTokenProvider implements TokenProviderInterface,
/// TokenVerifierInterface`.
pub struct DoctrineTokenProvider {
    conn: Arc<Connection>,
}

impl fmt::Debug for DoctrineTokenProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DoctrineTokenProvider")
            .finish_non_exhaustive()
    }
}

/// A DBAL exception as the error the provider throws.
fn dbal_error(e: &Exception) -> Error {
    Error::php(e.class(), e.message().to_string_lossy().into_owned())
}

/// Runs a DBAL call now (the ported drivers never suspend).
fn run<T>(future: impl Future<Output = Result<T, Exception>>) -> Result<T, Error> {
    run_now(async { Ok(future.await) })
        .map_err(Error::thrown)?
        .map_err(|e| dbal_error(&e))
}

/// `hash_equals($known, $user)`: equal lengths and equal bytes, compared
/// in constant time for a given length.
fn hash_equals(known: &[u8], user: &[u8]) -> bool {
    let difference = known
        .iter()
        .zip(user)
        .fold(0_u8, |difference, (k, u)| difference | (k ^ u));
    known.len() == user.len() && 0 == std::hint::black_box(difference)
}

fn token_not_found() -> Error {
    Error::new(Class::TokenNotFound, "No token found.")
}

fn string(value: &str) -> Value {
    Value::string(value)
}

/// `[$name => ParameterType::STRING, ...]`, and `lastUsed` as
/// `Types::DATETIME_IMMUTABLE` when it is one of the names.
fn param_types(names: &[&str]) -> ParameterTypes {
    names
        .iter()
        .map(|&name| {
            let r#type = if "lastUsed" == name {
                WrapperParameterType::Name(PhpString::from("datetime_immutable"))
            } else {
                WrapperParameterType::Parameter(ParameterType::String)
            };
            (Key::from(name), r#type)
        })
        .collect()
}

fn params(values: Vec<(&str, Value)>) -> PhpArray {
    let mut params = PhpArray::new();
    for (name, value) in values {
        params.insert(name, value);
    }
    params
}

/// `getPreviousTokenSeries($series)`: the series under which a copy of
/// the previous token is stored, or `None` when none can be derived.
///
/// Series are base64 encoded without padding and shorter than the column,
/// so a `_` suffix keeps the copy apart from any series the remember-me
/// handler generates. Series created before Symfony 5.3 ended with `==`
/// and filled the column: their padding is replaced instead.
fn get_previous_token_series(series: &str) -> Option<String> {
    if series.ends_with('=') {
        return Some(format!("{}_", series.trim_end_matches('=')));
    }
    (series.len() < 88).then(|| format!("{series}_"))
}

/// `isGeneratedSeries($series)`: whether the series has one of the two
/// formats that the remember-me handler generates,
/// `{^(?:[A-Za-z0-9_-]{44}|[A-Za-z0-9+/]{86}==)$}D`.
///
/// The format is checked here because the collation of the series column
/// can make another series match the row of a copy, for example when it
/// ignores trailing spaces or accents.
fn is_generated_series(series: &str) -> bool {
    let all_of = |text: &str, others: &[u8]| {
        text.bytes()
            .all(|c| c.is_ascii_alphanumeric() || others.contains(&c))
    };
    match series.len() {
        44 => all_of(series, b"_-"),
        88 => series
            .strip_suffix("==")
            .is_some_and(|text| all_of(text, b"+/")),
        _ => false,
    }
}

impl DoctrineTokenProvider {
    /// `new DoctrineTokenProvider($conn)`.
    #[must_use]
    pub fn new(conn: Arc<Connection>) -> Self {
        Self { conn }
    }

    /// `configureSchema($schema, $forConnection, $isSameDatabase)`: adds
    /// the `rememberme_token` table to the schema, unless the schema has
    /// it or `for_connection` is another database. `is_same_database`
    /// gets `$this->conn->executeStatement(...)`.
    ///
    /// # Errors
    ///
    /// DBAL's exception of building the table.
    pub fn configure_schema(
        &self,
        schema: Schema,
        for_connection: &Connection,
        is_same_database: impl FnOnce(&dyn Fn(&str) -> Result<i64, Exception>) -> bool,
    ) -> Result<Schema, Exception> {
        if schema.has_table("rememberme_token") {
            return Ok(schema);
        }

        if !std::ptr::eq(for_connection, Arc::as_ptr(&self.conn))
            && !is_same_database(&|sql| {
                run_now(async {
                    Ok(self
                        .conn
                        .execute_statement(sql, &PhpArray::new(), &ParameterTypes::new())
                        .await)
                })
                .unwrap_or_else(|thrown| Err(Exception::new("RuntimeException", thrown.message)))
            })
        {
            return Ok(schema);
        }

        Self::add_table_to_schema(&schema)
    }

    fn add_table_to_schema(schema: &Schema) -> Result<Schema, Exception> {
        schema
            .edit()
            .add_table(Self::build_schema_table()?)
            .create()
    }

    fn build_schema_table() -> Result<Table, Exception> {
        let string = |name: &str, length: i64| {
            Column::editor()
                .set_unquoted_name(name)
                .set_type_name("string")
                .set_length(Some(length))
        };
        Table::editor()
            .set_unquoted_name("rememberme_token", None)
            .add_column(string("series", 88).create()?)
            .add_column(string("value", 88).create()?)
            .add_column(
                Column::editor()
                    .set_unquoted_name("lastUsed")
                    .set_type_name("datetime_immutable")
                    .create()?,
            )
            .add_column(
                string("class", 100)
                    .set_default_value(Value::from(""))
                    .create()?,
            )
            .add_column(string("username", 200).create()?)
            .add_primary_key_constraint(PrimaryKeyConstraint::new(
                None,
                vec![UnqualifiedName::unquoted("series")?],
                true,
            )?)
            .create()
    }

    /// `loadTokenBySeries($series)` as a `PersistentToken`.
    fn load(&self, series: &str) -> Result<PersistentToken, Error> {
        let sql =
            "SELECT class, username, value, lastUsed FROM rememberme_token WHERE series=:series";
        let param_values = params(vec![("series", string(series))]);
        let row = run(async {
            let mut stmt = self
                .conn
                .execute_query(sql, &param_values, &param_types(&["series"]))
                .await?;
            // fetching numeric because column name casing depends on platform, eg. Oracle converts all not quoted names to uppercase
            stmt.fetch_numeric()
        })?
        .ok_or_else(token_not_found)?;
        let column = |i: i64| {
            row.get(&Key::Int(i))
                .and_then(Value::to_php_string)
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
        };
        let (username, value, last_used) = (column(1), column(2), column(3));
        let last_used =
            php2rs_compatibility_tools::value::date_create::date_create(last_used.as_bytes(), None)
                .ok()
                .and_then(Result::ok)
                .ok_or_else(|| {
                    Error::php(
                        "DateMalformedStringException",
                        format!("Failed to parse time string ({last_used})"),
                    )
                })?;
        PersistentToken::new(&username, series, &value, &last_used)
    }

    /// `createNewToken($token)`.
    fn create(&self, token: &dyn PersistentTokenInterface) -> Result<(), Error> {
        let sql = "INSERT INTO rememberme_token (class, username, series, value, lastUsed) VALUES (:class, :username, :series, :value, :lastUsed)";
        let param_values = params(vec![
            ("class", string("")),
            ("username", string(token.get_user_identifier())),
            ("series", string(token.get_series())),
            ("value", string(token.get_token_value())),
            ("lastUsed", token.get_last_used().object()),
        ]);
        let types = param_types(&["class", "username", "series", "value", "lastUsed"]);
        run(self.conn.execute_statement(sql, &param_values, &types))?;
        Ok(())
    }
}

impl TokenProviderInterface for DoctrineTokenProvider {
    fn load_token_by_series(&self, series: &str) -> Result<PersistentTokenRef, Error> {
        Ok(Arc::new(self.load(series)?))
    }

    fn delete_token_by_series(&self, series: &str) -> Result<(), Error> {
        let sql = "DELETE FROM rememberme_token WHERE series IN (:series, :tmpSeries)";
        let tmp_series = get_previous_token_series(series);
        let param_values = params(vec![
            ("series", string(series)),
            ("tmpSeries", string(tmp_series.as_deref().unwrap_or(series))),
        ]);
        let types = param_types(&["series", "tmpSeries"]);
        run(self.conn.execute_statement(sql, &param_values, &types))?;
        Ok(())
    }

    fn update_token(
        &self,
        series: &str,
        token_value: &str,
        last_used: &DateTimeImmutable,
    ) -> Result<(), Error> {
        let sql =
            "UPDATE rememberme_token SET value=:value, lastUsed=:lastUsed WHERE series=:series";
        let param_values = params(vec![
            ("value", string(token_value)),
            ("lastUsed", last_used.clone().object()),
            ("series", string(series)),
        ]);
        let types = param_types(&["value", "lastUsed", "series"]);
        let updated = run(self.conn.execute_statement(sql, &param_values, &types))?;

        if updated < 1 {
            return Err(token_not_found());
        }
        Ok(())
    }

    fn create_new_token(&self, token: PersistentTokenRef) -> Result<(), Error> {
        self.create(token.as_ref())
    }

    fn as_token_verifier(&self) -> Option<&dyn TokenVerifierInterface> {
        Some(self)
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }
}

impl TokenVerifierInterface for DoctrineTokenProvider {
    fn verify_token(
        &self,
        token: &dyn PersistentTokenInterface,
        token_value: &str,
    ) -> Result<bool, Error> {
        // Only the series generated by the remember-me handler are valid, so the copies of previous tokens are not
        if !is_generated_series(token.get_series()) {
            return Ok(false);
        }

        // Check if the token value matches the current persisted token
        if hash_equals(token.get_token_value().as_bytes(), token_value.as_bytes()) {
            return Ok(true);
        }

        let Some(tmp_series) = get_previous_token_series(token.get_series()) else {
            return Ok(false);
        };

        // Check if the previous token is present. If the given $tokenValue
        // matches the previous token (and it is outdated by at most 60seconds)
        // we also accept it as a valid value.
        let tmp_token = match self.load(&tmp_series) {
            Ok(tmp_token) => tmp_token,
            Err(e) if matches!(e.class, Class::TokenNotFound) => return Ok(false),
            Err(e) => return Err(e),
        };

        let last_used: i64 = tmp_token.get_last_used().format("U").parse().unwrap_or(0);
        if last_used + 60 < php2rs_compatibility_tools::value::clock::time() {
            return Ok(false);
        }

        Ok(hash_equals(
            tmp_token.get_token_value().as_bytes(),
            token_value.as_bytes(),
        ))
    }

    fn update_existing_token(
        &self,
        token: &dyn PersistentTokenInterface,
        _token_value: &str,
        last_used: &DateTimeImmutable,
    ) -> Result<(), Error> {
        // Persist a copy of the previous token for authentication
        // in verifyToken should the old token still be sent by the browser
        // in a request concurrent to the one that did this token update
        let Some(tmp_series) = get_previous_token_series(token.get_series()) else {
            return Ok(());
        };

        run(self.conn.begin_transaction())?;
        let result = (|| {
            self.delete_token_by_series(&tmp_series)?;
            let persistent_token = PersistentToken::new(
                token.get_user_identifier(),
                &tmp_series,
                token.get_token_value(),
                last_used,
            )?;
            self.create(&persistent_token)?;
            run(self.conn.commit())
        })();
        if let Err(e) = result {
            run(self.conn.roll_back())?;
            return Err(e);
        }
        Ok(())
    }
}
