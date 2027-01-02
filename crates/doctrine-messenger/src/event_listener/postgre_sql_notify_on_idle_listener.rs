//! Port of Symfony\Component\Messenger\Bridge\Doctrine\EventListener\PostgreSqlNotifyOnIdleListener.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-messenger EventListener/PostgreSqlNotifyOnIdleListener.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::date_create::date_create;
use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, TimeZone};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rust_doctrine_dbal::types::Types;
use php2rust_doctrine_dbal::{ArrayParameterType, ParameterTypes, WrapperParameterType};
use psr_log::{ContextValue, LoggerInterface};
use symfony_clock::ClockInterface;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription,
};
use symfony_messenger::event::{
    WorkerMessageFailedEvent, WorkerMessageHandledEvent, WorkerMessageReceivedEvent,
    WorkerRunningEvent, WorkerStartedEvent, WorkerTransportCoolingDownEvent,
};
use symfony_messenger::exception::{
    ExceptionClass, MessengerException, Result, Throwable, ThrowableError,
};

use crate::transport::connection::{ConnectionInterface, get, now_ms, string_of};
use crate::transport::dbal::{CONNECTION_LOST, DBAL_EXCEPTION, same_connection};
use crate::transport::postgre_sql_connection::PostgreSqlConnection;

/// The mutable state of the listener.
#[derive(Default)]
struct State {
    /// `$connections`, in the order they were added.
    connections: Vec<(String, Arc<PostgreSqlConnection>)>,
    active_connection: Option<Arc<PostgreSqlConnection>>,
    deadline: Option<f64>,
    sleep_cap_ms: Option<i64>,
    queue_names: Vec<String>,
    connection_lost: bool,
    /// `$cooldownEnds` as Unix timestamps, by transport name; `None` when
    /// the end is not known.
    cooldown_ends: Vec<(String, Option<f64>)>,
    pending_messages: i64,
}

/// Waits for a PostgreSQL NOTIFY while the worker is idle, instead of
/// letting it sleep.
pub struct PostgreSqlNotifyOnIdleListener {
    logger: Option<Arc<dyn LoggerInterface>>,
    clock: Option<Arc<dyn ClockInterface>>,
    state: Mutex<State>,
}

impl fmt::Debug for PostgreSqlNotifyOnIdleListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PostgreSqlNotifyOnIdleListener")
            .finish_non_exhaustive()
    }
}

/// `new \LogicException($message)`.
fn logic(message: String) -> Throwable {
    MessengerException::new(ExceptionClass::Logic, message).into_throwable()
}

/// `toTimestamp($date)`, of its Unix timestamp and its microseconds.
fn to_timestamp(seconds: i64, microsecond: u32) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP adds the timestamp to a float"
    )]
    let seconds = seconds as f64;
    seconds + f64::from(microsecond) / 1e6
}

/// The Unix timestamp and the microseconds of `$date`.
fn timestamp_of(date: &symfony_clock::php::DateTimeImmutable) -> (i64, u32) {
    (
        date.format("U").parse().unwrap_or_default(),
        date.format("u").parse().unwrap_or_default(),
    )
}

/// `'exception' => $e` of a log record.
fn exception_context(e: &Throwable) -> (String, ContextValue) {
    (
        "exception".to_owned(),
        ContextValue::Exception(Arc::new(ThrowableError(Arc::clone(e)))),
    )
}

impl PostgreSqlNotifyOnIdleListener {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Bridge\\Doctrine\\EventListener\\PostgreSqlNotifyOnIdleListener";

    /// `new PostgreSqlNotifyOnIdleListener($logger, $clock)`.
    pub fn new(
        logger: Option<Arc<dyn LoggerInterface>>,
        clock: Option<Arc<dyn ClockInterface>>,
    ) -> Self {
        Self {
            logger,
            clock,
            state: Mutex::new(State::default()),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `addConnection($transportName, $connection)`: registers a
    /// PostgreSQL connection candidate for LISTEN/NOTIFY. Called by
    /// `DoctrineTransportFactory` during transport creation.
    pub fn add_connection(&self, transport_name: &str, connection: Arc<PostgreSqlConnection>) {
        let mut state = self.state();
        if let Some(entry) = state
            .connections
            .iter_mut()
            .find(|(name, _)| name == transport_name)
        {
            entry.1 = connection;
        } else {
            state
                .connections
                .push((transport_name.to_owned(), connection));
        }
    }

    /// `onWorkerStarted($event)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` when the PostgreSQL transports do not share
    /// one DBAL connection and table; DBAL's exception of `LISTEN`.
    pub fn on_worker_started(&self, event: &WorkerStartedEvent) -> Result<()> {
        let mut state = self.state();
        state.active_connection = None;
        state.connection_lost = false;
        state.cooldown_ends = Vec::new();
        state.deadline = event.get_deadline();
        state.queue_names = Vec::new();
        state.pending_messages = 0;

        let all_transport_names = event
            .get_worker()
            .get_metadata()
            .get_transport_names()
            .to_vec();

        let mut matched: Vec<(String, Arc<PostgreSqlConnection>)> = Vec::new();
        for transport_name in &all_transport_names {
            if let Some((_, connection)) = state
                .connections
                .iter()
                .find(|(name, _)| name == transport_name)
            {
                let connection = Arc::clone(connection);
                state.queue_names.push(string_of(
                    get(&connection.get_configuration(), "queue_name").unwrap_or(&Value::Null),
                ));
                matched.push((transport_name.clone(), connection));
            }
        }

        // When non-PostgreSQL transports are also consumed, cap the NOTIFY wait to
        // the worker's sleep duration so those transports are still polled regularly.
        state.sleep_cap_ms =
            (matched.len() < all_transport_names.len()).then_some(event.get_idle_timeout() / 1000);

        if matched.len() > 1 {
            Self::validate_connections(&matched)?;
        }

        for (_, connection) in &matched {
            // Only the first (active) connection executes LISTEN on the database; the others just mark get() as externally
            // handled to avoid accumulating unread notifications on connections that never call waitForNotify().
            connection.listen(state.active_connection.is_none())?;
            if state.active_connection.is_none() {
                state.active_connection = Some(Arc::clone(connection));
            }
        }

        Ok(())
    }

    /// `onMessageReceived($event)`.
    pub fn on_message_received(&self, event: &mut WorkerMessageReceivedEvent) {
        let mut state = self.state();
        // the worker polls the transport again
        state
            .cooldown_ends
            .retain(|(name, _)| name != event.get_receiver_name());

        if event.should_handle(None) {
            state.pending_messages += 1;
        }
    }

    /// `onMessageSettled()`.
    pub fn on_message_settled(&self) {
        self.state().pending_messages -= 1;
    }

    /// `onTransportCoolingDown($event)`.
    pub fn on_transport_cooling_down(&self, event: &WorkerTransportCoolingDownEvent) {
        let name = event.get_transport_name();
        let end = event.get_status().get_end().map(|end| {
            let (seconds, microsecond) = timestamp_of(end);
            to_timestamp(seconds, microsecond)
        });
        let mut state = self.state();
        if let Some(entry) = state.cooldown_ends.iter_mut().find(|(key, _)| key == name) {
            entry.1 = end;
        } else {
            state.cooldown_ends.push((name.to_owned(), end));
        }
    }

    /// The time to wait, capped by the end of the cooldowns: no NOTIFY
    /// tells about the messages that already wait in a transport the
    /// worker skips. `None` when the worker must not wait.
    fn cap_by_cooldowns(&self, mut timeout: f64, now: f64) -> Option<f64> {
        let mut state = self.state();
        for i in 0..state.cooldown_ends.len() {
            let ms_until_end = (state.cooldown_ends[i].1? - now) * 1000.0;
            if ms_until_end <= 0.0 {
                state.cooldown_ends.remove(i);
                return None;
            }
            timeout = timeout.min(ms_until_end);
        }
        Some(timeout)
    }

    /// `onWorkerRunning($event)`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    pub fn on_worker_running(&self, event: &mut WorkerRunningEvent) -> Result<()> {
        let (active_connection, deadline, sleep_cap_ms, queue_names) = {
            let state = self.state();
            let Some(active_connection) = state.active_connection.clone() else {
                return Ok(());
            };
            // Messages that wait in a batch or that are handled in parallel need the worker to keep looping, to flush the batch or to acknowledge them
            if 0 != state.pending_messages {
                return Ok(());
            }
            (
                active_connection,
                state.deadline,
                state.sleep_cap_ms,
                state.queue_names.clone(),
            )
        };
        if !event.is_worker_idle() {
            return Ok(());
        }

        let config = active_connection.get_configuration();

        let mut timeout = get(&config, "get_notify_timeout")
            .map_or(0.0, php2rs_compatibility_tools::value::ops::to_float);
        if timeout <= 0.0 {
            return Ok(());
        }

        let now = self.now_seconds();

        // Cap by worker deadline (--time-limit) — checked first to avoid a SQL query
        // in getEarliestDelayedMessageTime() when the worker is already past its deadline.
        if let Some(deadline) = deadline {
            let deadline = (deadline - now) * 1000.0;
            timeout = timeout.min(deadline);
            if timeout <= 0.0 {
                return Ok(());
            }
        }

        let Some(timeout) = self.cap_by_cooldowns(timeout, now) else {
            return Ok(());
        };

        let error = match self.wait(&active_connection, &queue_names, timeout, now, sleep_cap_ms) {
            Ok(notified) => {
                if notified {
                    event.skip_sleep();
                }
                return Ok(());
            }
            Err(e) if e.is_a(DBAL_EXCEPTION) => e,
            Err(e) => return Err(e),
        };

        if !active_connection.close_if_disconnected()? && !error.is_a(CONNECTION_LOST) {
            return Err(error);
        }

        // The worker polls its receivers next, and DoctrineReceiver::get() reports the error if the database is still unreachable
        let already_lost = std::mem::replace(&mut self.state().connection_lost, true);
        if !already_lost && let Some(logger) = &self.logger {
            logger.warning(
                "Worker cannot wait for PostgreSQL LISTEN/NOTIFY wake-up, the database connection is lost: {error}",
                vec![
                    (
                        "error".to_owned(),
                        ContextValue::from(Value::String(error.message())),
                    ),
                    exception_context(&error),
                ],
            );
        }

        Ok(())
    }

    /// Waits for a notification up to `timeout` milliseconds, capped by
    /// the earliest delayed message and by `sleep_cap_ms`. Whether one
    /// came.
    fn wait(
        &self,
        active_connection: &PostgreSqlConnection,
        queue_names: &[String],
        mut timeout: f64,
        now: f64,
        sleep_cap_ms: Option<i64>,
    ) -> Result<bool> {
        let earliest = self.get_earliest_delayed_message_time(active_connection, queue_names)?;

        let was_lost = std::mem::take(&mut self.state().connection_lost);
        if was_lost && let Some(logger) = &self.logger {
            logger.info(
                "Worker can wait for PostgreSQL LISTEN/NOTIFY wake-up again, the database connection is back.",
                vec![],
            );
        }

        // Cap by earliest delayed message across all PG queues: wake up in time to process it
        if let Some(earliest) = earliest {
            let ms_until_earliest =
                (to_timestamp(earliest.timestamp(), earliest.microsecond()) - now) * 1000.0;
            timeout = timeout.min(ms_until_earliest);
            if timeout <= 0.0 {
                return Ok(false);
            }
        }

        // Cap by sleep duration when non-PG transports are present to ensure they are still polled regularly
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_precision_loss,
            reason = "PHP's (int) min($timeout, $this->sleepCapMs)"
        )]
        let timeout = sleep_cap_ms.map_or(timeout, |cap| timeout.min(cap as f64)) as i64;
        if timeout <= 0 {
            return Ok(false);
        }

        if let Some(logger) = &self.logger {
            logger.debug(
                "Worker waiting for PostgreSQL LISTEN/NOTIFY wake-up.",
                vec![(
                    "timeout_ms".to_owned(),
                    ContextValue::from(Value::Int(timeout)),
                )],
            );
        }

        active_connection.wait_for_notify(timeout, Some(queue_names))
    }

    /// `null !== $this->clock ? self::toTimestamp($this->clock->now()) :
    /// microtime(true)`.
    fn now_seconds(&self) -> f64 {
        self.clock.as_ref().map_or_else(
            || now_ms() / 1000.0,
            |clock| {
                let (seconds, microsecond) = timestamp_of(&clock.now());
                to_timestamp(seconds, microsecond)
            },
        )
    }

    /// `validateConnections($connections)`.
    fn validate_connections(connections: &[(String, Arc<PostgreSqlConnection>)]) -> Result<()> {
        let Some(((reference_name, reference), rest)) = connections.split_first() else {
            return Ok(());
        };
        let reference_config = reference.get_configuration();
        let reference_table =
            get(&reference_config, "table_name").map_or_else(String::new, string_of);

        for (transport_name, connection) in rest {
            if !same_connection(
                connection.get_driver_connection().as_ref(),
                reference.get_driver_connection().as_ref(),
            ) {
                return Err(logic(format!(
                    "PostgreSQL transports \"{reference_name}\" and \"{transport_name}\" use different DBAL connections. When consuming from multiple PostgreSQL queues in one worker, all transports must share the same DBAL connection."
                )));
            }

            let table = get(&connection.get_configuration(), "table_name")
                .map_or_else(String::new, string_of);
            if table != reference_table {
                return Err(logic(format!(
                    "PostgreSQL transports \"{reference_name}\" and \"{transport_name}\" use different table_name values (\"{reference_table}\" vs \"{table}\"). When consuming from multiple PostgreSQL queues in one worker, all transports must use the same table."
                )));
            }
        }

        Ok(())
    }

    /// `getEarliestDelayedMessageTime()`: the earliest `available_at` of
    /// the delayed messages across all tracked PG queues, or `None`.
    fn get_earliest_delayed_message_time(
        &self,
        active_connection: &PostgreSqlConnection,
        queue_names: &[String],
    ) -> Result<Option<DateTimeImmutable>> {
        let config = active_connection.get_configuration();
        let dbal = active_connection.get_driver_connection();

        let sql = format!(
            "SELECT MIN(available_at) FROM {} WHERE queue_name IN (?) AND available_at > ? AND delivered_at IS NULL",
            get(&config, "table_name").map_or_else(String::new, string_of)
        );
        let mut queues = PhpArray::new();
        for name in queue_names {
            let _ = queues.push(Value::from(name.as_str()));
        }
        let now = self
            .clock
            .as_ref()
            .map_or_else(crate::transport::connection::now_utc, |clock| {
                let (seconds, microsecond) = timestamp_of(&clock.now());
                DateTimeImmutable::from_timestamp(seconds, microsecond, utc())
            });
        let mut params = PhpArray::new();
        let _ = params.push(Value::Array(queues));
        let _ = params.push(now.object());
        let mut types = ParameterTypes::new();
        types.insert(
            Key::Int(0),
            WrapperParameterType::from(ArrayParameterType::String),
        );
        types.insert(
            Key::Int(1),
            WrapperParameterType::from(Types::DATETIME_IMMUTABLE),
        );

        let result = dbal.execute_query(&sql, &params, &types)?.fetch_one()?;

        let Some(result) = result.filter(Value::is_truthy) else {
            return Ok(None);
        };

        Ok(date_create(string_of(&result).as_bytes(), Some(utc()))
            .ok()
            .and_then(std::result::Result::ok))
    }
}

fn utc() -> TimeZone {
    TimeZone::identifier("UTC")
        .unwrap_or_else(php2rs_compatibility_tools::value::datetime::date_default_timezone_get)
}

impl Callable for PostgreSqlNotifyOnIdleListener {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> std::result::Result<(), symfony_event_dispatcher::Throwable> {
        let into = |result: Result<()>| {
            result.map_err(|e| {
                Box::new(symfony_messenger::exception::ThrowableError(e))
                    as symfony_event_dispatcher::Throwable
            })
        };
        match method {
            "onWorkerStarted" => match event.downcast_mut::<WorkerStartedEvent>() {
                Some(event) => into(self.on_worker_started(event)),
                None => Ok(()),
            },
            "onMessageReceived" => {
                if let Some(event) = event.downcast_mut::<WorkerMessageReceivedEvent>() {
                    self.on_message_received(event);
                }
                Ok(())
            }
            "onMessageSettled" => {
                self.on_message_settled();
                Ok(())
            }
            "onTransportCoolingDown" => {
                if let Some(event) = event.downcast_mut::<WorkerTransportCoolingDownEvent>() {
                    self.on_transport_cooling_down(event);
                }
                Ok(())
            }
            "onWorkerRunning" => match event.downcast_mut::<WorkerRunningEvent>() {
                Some(event) => into(self.on_worker_running(event)),
                None => Ok(()),
            },
            other => Err(symfony_event_dispatcher::UndefinedMethod::error(
                Self::CLASS,
                other,
            )),
        }
    }
}

impl EventSubscriber for PostgreSqlNotifyOnIdleListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![
            (
                WorkerStartedEvent::CLASS,
                Subscription::Method("onWorkerStarted"),
            ),
            // after the listeners that can skip the message
            (
                WorkerMessageReceivedEvent::CLASS,
                Subscription::Prioritized("onMessageReceived", -1024),
            ),
            (
                WorkerMessageHandledEvent::CLASS,
                Subscription::Method("onMessageSettled"),
            ),
            (
                WorkerMessageFailedEvent::CLASS,
                Subscription::Method("onMessageSettled"),
            ),
            // before the listeners that stop the worker, so that they check their condition once the wait is over
            (
                WorkerRunningEvent::CLASS,
                Subscription::Prioritized("onWorkerRunning", 1024),
            ),
            (
                WorkerTransportCoolingDownEvent::CLASS,
                Subscription::Method("onTransportCoolingDown"),
            ),
        ]
    }
}
