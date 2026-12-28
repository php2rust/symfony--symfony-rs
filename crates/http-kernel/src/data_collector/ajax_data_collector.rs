//! Port of Symfony\Component\HttpKernel\DataCollector\AjaxDataCollector.php:
//! all collecting is done client side.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel DataCollector/AjaxDataCollector.php

use std::any::Any;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;

use super::{DataCollector, DataCollectorInterface};
use crate::exception::Throwable;
use crate::profiler::ProfiledCollector;

/// The collector's class.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\DataCollector\\AjaxDataCollector";

/// `AjaxDataCollector`.
#[derive(Debug, Clone, Default)]
pub struct AjaxDataCollector {
    base: DataCollector,
}

impl AjaxDataCollector {
    /// `new AjaxDataCollector()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The collector made again from its `__serialize()` data.
    pub fn from_serialized(data: &PhpArray) -> Self {
        let mut collector = Self::new();
        collector.base.unserialize(data);
        collector
    }
}

impl DataCollectorInterface for AjaxDataCollector {
    fn collect(
        &mut self,
        _request: &Request,
        _response: &Response,
        _exception: Option<&Throwable>,
    ) {
        // all collecting is done client side
    }

    fn get_name(&self) -> String {
        "ajax".to_owned()
    }

    fn reset(&mut self) {
        // all collecting is done client side
    }
}

impl ProfiledCollector for AjaxDataCollector {
    fn class(&self) -> &str {
        CLASS
    }

    fn serialize(&self) -> PhpArray {
        self.base.serialize()
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
