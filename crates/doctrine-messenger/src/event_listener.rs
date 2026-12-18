//! The event listeners:
//! `Symfony\Component\Messenger\Bridge\Doctrine\EventListener`.
//!
//! Upstream: none

pub mod postgre_sql_notify_on_idle_listener;

pub use postgre_sql_notify_on_idle_listener::PostgreSqlNotifyOnIdleListener;
