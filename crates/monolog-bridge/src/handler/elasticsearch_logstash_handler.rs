//! Port of Symfony\Bridge\Monolog\Handler\ElasticsearchLogstashHandler.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Handler/ElasticsearchLogstashHandler.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use monolog::formatter::LogstashFormatter;
use monolog::handler::{
    AbstractHandler, FormattableHandlerInterface, HandlerInterface, ProcessableHandlerInterface,
};
use monolog::{LevelSpec, LogRecord, SharedFormatter, SharedProcessor};
use php2rs_compatibility_tools::value::json::encode;
use php2rs_compatibility_tools::value::version::version_compare_op;
use php2rs_compatibility_tools::value::{Thrown, Value, php_array};
use symfony_http_client::{HttpClient, HttpClientInterface, Response};

/// `Symfony\Bridge\Monolog\Handler\ElasticsearchLogstashHandler`.
pub const CLASS: &str = "Symfony\\Bridge\\Monolog\\Handler\\ElasticsearchLogstashHandler";

/// The constructor's arguments, with upstream's defaults.
#[derive(Clone)]
pub struct ElasticsearchLogstashOptions {
    /// `$endpoint`: `http://127.0.0.1:9200`.
    pub endpoint: String,
    /// `$index`: `monolog`.
    pub index: String,
    /// `$client`: `HttpClient::create(['timeout' => 1])` when `None`.
    pub client: Option<Arc<dyn HttpClientInterface>>,
    /// `$level`: `Level::Debug`.
    pub level: LevelSpec,
    /// `$bubble`: `true`.
    pub bubble: bool,
    /// `$elasticsearchVersion`: `1.0.0`.
    pub elasticsearch_version: String,
}

impl Default for ElasticsearchLogstashOptions {
    fn default() -> Self {
        Self {
            endpoint: "http://127.0.0.1:9200".to_owned(),
            index: "monolog".to_owned(),
            client: None,
            level: LevelSpec::Level(monolog::Level::Debug),
            bubble: true,
            elasticsearch_version: "1.0.0".to_owned(),
        }
    }
}

/// `ElasticsearchLogstashHandler`: records sent with the `_bulk` API of
/// Elasticsearch, without waiting for the responses (they are waited for
/// when the handler is dropped).
pub struct ElasticsearchLogstashHandler {
    base: AbstractHandler,
    endpoint: String,
    index: String,
    client: Arc<dyn HttpClientInterface>,
    elasticsearch_version: String,
    responses: Mutex<Vec<Response>>,
}

impl std::fmt::Debug for ElasticsearchLogstashHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ElasticsearchLogstashHandler")
            .field("endpoint", &self.endpoint)
            .field("index", &self.index)
            .field("elasticsearch_version", &self.elasticsearch_version)
            .finish_non_exhaustive()
    }
}

impl ElasticsearchLogstashHandler {
    /// `new ElasticsearchLogstashHandler($endpoint, $index, $client,
    /// $level, $bubble, $elasticsearchVersion)`.
    ///
    /// # Errors
    ///
    /// `Psr\Log\InvalidArgumentException` for an unknown level, or what the
    /// default client's constructor throws.
    pub fn new(options: ElasticsearchLogstashOptions) -> Result<Self, Thrown> {
        let base = AbstractHandler::new(options.level, options.bubble)?;
        let client = match options.client {
            Some(client) => client,
            None => Arc::new(
                HttpClient::create(php_array!["timeout" => 1], 6, 50)
                    .map_err(|e| Thrown::new("LogicException", e.to_string(), 0))?,
            ),
        };
        Ok(Self {
            base,
            endpoint: options.endpoint,
            index: options.index,
            client,
            elasticsearch_version: options.elasticsearch_version,
            responses: Mutex::default(),
        })
    }

    fn responses(&self) -> MutexGuard<'_, Vec<Response>> {
        self.responses
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `getDefaultFormatter()`.
    fn get_default_formatter() -> SharedFormatter {
        Arc::new(LogstashFormatter::new(
            "application",
            None,
            "extra",
            "context",
        ))
    }

    /// `sendToElasticsearch($records)`.
    fn send_to_elasticsearch(&self, records: Vec<LogRecord>) -> Result<(), Thrown> {
        let formatter = self.get_formatter()?;

        let mut index = php_array!["_index" => self.index.as_str()];
        if version_compare_op(self.elasticsearch_version.as_bytes(), b"7", ">=") != Some(true) {
            index.insert("_type", Value::from("_doc"));
        }
        let headers = encode(&Value::Array(php_array!["index" => index]), 0, 512)
            .ok()
            .and_then(|encoded| encoded.json)
            .unwrap_or_default();

        let mut body = String::new();
        for record in records {
            let record = self.base.process_record(record)?;
            body.push_str(&headers);
            body.push('\n');
            let line = formatter.format(&record)?;
            body.push_str(&String::from_utf8_lossy(
                line.to_php_string().unwrap_or_default().as_bytes(),
            ));
            body.push('\n');
        }

        let url = format!("{}/_bulk", self.endpoint);
        let response = self
            .client
            .request(
                "POST",
                url.as_bytes(),
                php_array![
                    "body" => body,
                    "headers" => php_array!["Content-Type" => "application/json"],
                ],
            )
            .map_err(|e| {
                Thrown::new(
                    "Symfony\\Component\\HttpClient\\Exception\\TransportException",
                    e.to_string(),
                    0,
                )
            })?;

        self.responses().push(response);
        self.wait(false);
        Ok(())
    }

    /// `wait($blocking)`: a response leaves the list once complete or
    /// failed; a failure is written to the error log.
    fn wait(&self, blocking: bool) {
        let responses = self.responses().clone();
        if responses.is_empty() {
            return;
        }
        let stream = self
            .client
            .stream(responses, if blocking { None } else { Some(0.0) });
        for item in stream {
            let (response, chunk) = match item {
                Ok(pair) => pair,
                Err(e) => {
                    log_error(&e.to_string());
                    break;
                }
            };
            let complete = (|| {
                if chunk.is_timeout()? && !blocking {
                    return Ok(false);
                }
                if chunk.is_first()? {
                    // throws on error status codes, or the client would do it outside of this closure
                    response.get_headers(true)?;
                }
                chunk.is_last()
            })();
            match complete {
                Ok(false) => {}
                Ok(true) => self.forget(&response),
                Err(e) => {
                    self.forget(&response);
                    log_error(&e.to_string());
                }
            }
        }
    }

    /// `unset($this->responses[$response])`.
    fn forget(&self, response: &Response) {
        self.responses().retain(|r| !Arc::ptr_eq(r, response));
    }
}

/// `error_log(sprintf("Could not push logs to Elasticsearch:\n%s", $e))`:
/// the CLI error log is standard error.
#[expect(
    clippy::print_stderr,
    reason = "PHP's error_log() writes to stderr in the CLI"
)]
fn log_error(error: &str) {
    eprintln!("Could not push logs to Elasticsearch:\n{error}");
}

impl Drop for ElasticsearchLogstashHandler {
    /// `__destruct()`.
    fn drop(&mut self) {
        self.wait(true);
    }
}

impl HandlerInterface for ElasticsearchLogstashHandler {
    fn is_handling(&self, record: &LogRecord) -> bool {
        self.base.is_handling(record)
    }

    fn handle(&self, record: LogRecord) -> Result<bool, Thrown> {
        if !self.is_handling(&record) {
            return Ok(false);
        }

        self.send_to_elasticsearch(vec![record])?;

        Ok(!self.base.get_bubble())
    }

    fn handle_batch(&self, records: Vec<LogRecord>) -> Result<(), Thrown> {
        let records: Vec<LogRecord> = records
            .into_iter()
            .filter(|record| self.is_handling(record))
            .collect();
        if !records.is_empty() {
            self.send_to_elasticsearch(records)?;
        }
        Ok(())
    }

    fn class(&self) -> String {
        CLASS.to_owned()
    }

    fn as_processable(&self) -> Option<&dyn ProcessableHandlerInterface> {
        Some(self)
    }

    fn as_formattable(&self) -> Option<&dyn FormattableHandlerInterface> {
        Some(self)
    }
}

impl ProcessableHandlerInterface for ElasticsearchLogstashHandler {
    fn push_processor(&self, processor: SharedProcessor) {
        self.base.push_processor(processor);
    }

    fn pop_processor(&self) -> Result<SharedProcessor, Thrown> {
        self.base.pop_processor()
    }
}

impl FormattableHandlerInterface for ElasticsearchLogstashHandler {
    fn set_formatter(&self, formatter: SharedFormatter) -> Result<(), Thrown> {
        self.base.set_formatter(formatter);
        Ok(())
    }

    fn get_formatter(&self) -> Result<SharedFormatter, Thrown> {
        self.base
            .get_formatter(|| Ok(Self::get_default_formatter()))
    }
}
