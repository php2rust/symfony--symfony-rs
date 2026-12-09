//! Port of Symfony\Bundle\FrameworkBundle\DataCollector\TemplateAwareDataCollectorInterface.php.
//!
//! Upstream: symfony/framework-bundle DataCollector/TemplateAwareDataCollectorInterface.php

use symfony_http_kernel::data_collector::DataCollectorInterface;

/// `TemplateAwareDataCollectorInterface`: a collector that names the
/// template the profiler shows it with.
pub trait TemplateAwareDataCollectorInterface: DataCollectorInterface {
    /// `getTemplate()`: the template name, or `None`.
    fn get_template() -> Option<String>
    where
        Self: Sized;
}
