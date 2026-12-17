//! The `Symfony\Bridge\Monolog\Handler` namespace.
//!
//! Upstream: none

mod browser_headers;
pub mod chrome_php_handler;
pub mod console_handler;
pub mod elasticsearch_logstash_handler;
pub mod fingers_crossed;
pub mod fire_php_handler;
pub mod mailer_handler;
pub mod notifier_handler;
pub mod server_log_handler;

pub use chrome_php_handler::ChromePhpHandler;
pub use console_handler::{ConsoleHandler, ConsoleHandlerOptions};
pub use elasticsearch_logstash_handler::{
    ElasticsearchLogstashHandler, ElasticsearchLogstashOptions,
};
pub use fire_php_handler::FirePHPHandler;
pub use mailer_handler::{MailerHandler, MailerHandlerOptions, MessageTemplate};
pub use notifier_handler::NotifierHandler;
pub use server_log_handler::ServerLogHandler;
