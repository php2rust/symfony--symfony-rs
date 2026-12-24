//! Port of Symfony\Component\VarDumper\Dumper\ServerDumper.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Dumper/ServerDumper.php

use php2rs_compatibility_tools::value::{PhpString, Thrown};

use super::abstract_dumper::DataDumperInterface;
use super::context_provider::ContextProviderInterface;
use crate::cloner::data::Data;
use crate::server::connection::Connection;

/// `ServerDumper`: sends the data to a dump server, or dumps it with the
/// wrapped dumper when the server cannot be reached.
pub struct ServerDumper {
    connection: Connection,
    wrapped_dumper: Option<Box<dyn DataDumperInterface + Send>>,
}

impl std::fmt::Debug for ServerDumper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServerDumper")
            .field("connection", &self.connection)
            .finish_non_exhaustive()
    }
}

impl ServerDumper {
    /// `new ServerDumper($host, $wrappedDumper, $contextProviders)`:
    /// providers by context name.
    pub fn new(
        host: &str,
        wrapped_dumper: Option<Box<dyn DataDumperInterface + Send>>,
        context_providers: Vec<(String, Box<dyn ContextProviderInterface>)>,
    ) -> Self {
        Self {
            connection: Connection::new(host, context_providers),
            wrapped_dumper,
        }
    }

    /// `getContextProviders()`.
    pub fn get_context_providers(&self) -> &[(String, Box<dyn ContextProviderInterface>)] {
        self.connection.get_context_providers()
    }
}

impl DataDumperInterface for ServerDumper {
    fn dump(&mut self, data: &Data, return_dump: bool) -> Result<Option<PhpString>, Thrown> {
        if !self.connection.write(data)
            && let Some(wrapped) = &mut self.wrapped_dumper
        {
            return wrapped.dump(data, return_dump);
        }
        Ok(None)
    }
}
