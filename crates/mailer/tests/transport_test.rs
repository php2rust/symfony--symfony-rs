//! Upstream: symfony/mailer Tests/TransportTest.php

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_rustfony_mailer::transport::round_robin_transport::Kind;
use php2rs_rustfony_mailer::transport::smtp::EsmtpTransport;
use php2rs_rustfony_mailer::transport::{
    Dsn, RoundRobinTransport, SharedTransport, TransportFactoryInterface, TransportInterface,
};
use php2rs_rustfony_mailer::{EnvelopeRef, Result, SentMessage, SharedMessage, Transport};
use rstest::rstest;
use symfony_rate_limiter::policy::no_limiter::NoLimiter;
use symfony_rate_limiter::{LimiterInterface, RateLimiterFactoryInterface};

use crate::support::CountingTransport;

/// `DummyTransport`.
struct DummyTransport {
    host: String,
}

impl fmt::Display for DummyTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("dummy://local")
    }
}

impl TransportInterface for DummyTransport {
    fn send(&self, _: &SharedMessage, _: Option<&EnvelopeRef>) -> Result<Option<SentMessage>> {
        panic!("This method newer should be called.")
    }
}

/// `DummyTransportFactory`.
struct DummyTransportFactory;

impl TransportFactoryInterface for DummyTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(DummyTransport {
            host: dsn.get_host().to_owned(),
        }))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        dsn.get_scheme() == "dummy"
    }
}

/// The transport `assertEquals()` expects.
enum Expected {
    Dummy(&'static str),
    /// `new EsmtpTransport($host)`, compared by its properties (`Debug`).
    Esmtp(&'static str),
    Group(Kind, Vec<Self>, i64),
}

fn a() -> Expected {
    Expected::Dummy("a")
}

fn b() -> Expected {
    Expected::Dummy("b")
}

/// `assertEquals($expected, $actual)`.
fn assert_equals(expected: &Expected, actual: &SharedTransport) {
    let actual: &dyn Any = &**actual;
    match expected {
        Expected::Dummy(host) => {
            let dummy = actual
                .downcast_ref::<DummyTransport>()
                .expect("a DummyTransport");
            assert_eq!(*host, dummy.host);
        }
        Expected::Esmtp(host) => {
            let esmtp = actual
                .downcast_ref::<EsmtpTransport>()
                .expect("an EsmtpTransport");
            assert_eq!(
                format!(
                    "{:?}",
                    EsmtpTransport::new(host, 0, None, None, None, None, None)
                ),
                format!("{esmtp:?}")
            );
        }
        Expected::Group(kind, transports, retry_period) => {
            let group = actual
                .downcast_ref::<RoundRobinTransport>()
                .expect("a RoundRobinTransport");
            assert_eq!(*kind, group.kind());
            assert_eq!(*retry_period, group.retry_period());
            assert_eq!(-1, group.cursor());
            assert!(group.dead_transports().is_empty());
            assert_eq!(transports.len(), group.transports().len());
            for (expected, actual) in transports.iter().zip(group.transports()) {
                assert_equals(expected, actual);
            }
        }
    }
}

fn factory() -> Transport {
    Transport::new(vec![Arc::new(DummyTransportFactory)])
}

#[rstest]
#[case::simple_transport("dummy://a", a())]
#[case::failover_transport("failover(dummy://a dummy://b)", Expected::Group(Kind::Failover, vec![a(), b()], 60))]
#[case::round_robin_transport(
    "roundrobin(dummy://a dummy://b)",
    Expected::Group(Kind::RoundRobin, vec![a(), b()], 60)
)]
#[case::mixed_transport(
    "roundrobin(dummy://a failover(dummy://b dummy://a) dummy://b)",
    Expected::Group(Kind::RoundRobin, vec![a(), Expected::Group(Kind::Failover, vec![b(), a()], 60), b()], 60)
)]
#[case::round_robin_transport_with_retry_period(
    "roundrobin(dummy://a dummy://b)?retry_period=15",
    Expected::Group(Kind::RoundRobin, vec![a(), b()], 15)
)]
#[case::nested_transport_with_retry_period_followed_by_another_transport(
    "failover(roundrobin(dummy://a dummy://b)?retry_period=5 dummy://a)",
    Expected::Group(Kind::Failover, vec![Expected::Group(Kind::RoundRobin, vec![a(), b()], 5), a()], 60)
)]
#[case::nested_and_outer_transports_with_retry_periods(
    "failover(roundrobin(dummy://a dummy://b)?retry_period=5 dummy://b)?retry_period=15",
    Expected::Group(Kind::Failover, vec![Expected::Group(Kind::RoundRobin, vec![a(), b()], 5), b()], 15)
)]
fn testFromString(#[case] dsn: &str, #[case] transport: Expected) {
    assert_equals(
        &transport,
        &factory().from_string(dsn).expect("a transport"),
    );
}

#[rstest]
#[case::multiple_transports(
    "failover(smtp://a smtp://b)",
    Expected::Group(Kind::Failover, vec![Expected::Esmtp("a"), Expected::Esmtp("b")], 60)
)]
fn testFromDsn(#[case] dsn: &str, #[case] transport: Expected) {
    assert_equals(
        &transport,
        &Transport::from_dsn(dsn, None, None).expect("a transport"),
    );
}

#[rstest]
#[case::garbage_at_the_end(
    "dummy://a some garbage here",
    "The mailer DSN has some garbage at the end."
)]
#[case::not_a_valid_dsn("something not a dsn", "The mailer DSN must contain a scheme.")]
#[case::failover_not_closed("failover(dummy://a", "The mailer DSN must contain a scheme.")]
#[case::not_a_valid_keyword(
    "foobar(dummy://a)",
    "The \"foobar\" keyword is not valid (valid ones are \"failover\", \"roundrobin\")"
)]
fn testFromWrongString(#[case] dsn: &str, #[case] error: &str) {
    let Err(exception) = factory().from_string(dsn) else {
        panic!("an invalid DSN");
    };
    assert!(exception.is_a("Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException"));
    // expectExceptionMessage(): the message contains the text
    assert!(
        exception.message().contains(error),
        "{}",
        exception.message()
    );
}

#[test]
fn testSetsRateLimiter() {
    let locator = |name: &str| -> Result<Option<Arc<dyn RateLimiterFactoryInterface>>> {
        Ok(match name {
            "foobar" => Some(Arc::new(NoLimiterFactory)),
            _ => None,
        })
    };
    let created = Arc::new(Mutex::new(Vec::new()));
    let transport = Transport::new(vec![Arc::new(CountingTransportFactory(created.clone()))])
        .with_rate_limiters(Arc::new(locator));

    transport
        .from_strings(vec![
            ("foobar".to_owned(), "dummy://a".to_owned()),
            ("moobar".to_owned(), "dummy://b".to_owned()),
        ])
        .expect("transports");

    let created = created.lock().unwrap_or_else(PoisonError::into_inner);
    let limited: Vec<bool> = created
        .iter()
        .map(|transport| transport.base.has_rate_limiter_factory())
        .collect();
    assert_eq!(vec![true, false], limited);
}

/// The stub of `RateLimiterFactoryInterface`.
struct NoLimiterFactory;

impl RateLimiterFactoryInterface for NoLimiterFactory {
    fn create(
        &self,
        _key: Option<&str>,
    ) -> std::result::Result<Arc<dyn LimiterInterface>, symfony_rate_limiter::Error> {
        Ok(Arc::new(NoLimiter))
    }
}

/// The mocked factory: keeps the transports that it makes.
struct CountingTransportFactory(Arc<Mutex<Vec<Arc<CountingTransport>>>>);

impl TransportFactoryInterface for CountingTransportFactory {
    fn create(&self, _dsn: &Dsn) -> Result<SharedTransport> {
        let transport = Arc::new(CountingTransport::new(None));
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(transport.clone());
        Ok(transport)
    }

    fn supports(&self, _dsn: &Dsn) -> bool {
        true
    }
}
