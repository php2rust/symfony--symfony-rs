//! Port of symfony/pager-duty-notifier: the `PagerDuty` push transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod pager_duty_options;
pub mod pager_duty_transport;
pub mod pager_duty_transport_factory;

pub use pager_duty_options::PagerDutyOptions;
pub use pager_duty_transport::PagerDutyTransport;
pub use pager_duty_transport_factory::PagerDutyTransportFactory;
