//! Port of `Symfony\Component\Messenger\Middleware\RouterContextMiddleware`:
//! keeps the router's context of the dispatch in a `RouterContextStamp`,
//! and puts it back on the router while a worker handles the message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/RouterContextMiddleware.php

use std::sync::Arc;

use symfony_routing::request_context::{RequestContext, RequestContextAwareInterface};

use super::{MiddlewareInterface, StackInterface};
use crate::Envelope;
use crate::exception::Result;
use crate::stamp::{ConsumedByWorkerStamp, RouterContextStamp};

/// `RouterContextMiddleware`: restores the router context when
/// processing the message.
pub struct RouterContextMiddleware {
    router: Arc<dyn RequestContextAwareInterface>,
}

impl RouterContextMiddleware {
    /// `new RouterContextMiddleware($router)`.
    pub fn new(router: Arc<dyn RequestContextAwareInterface>) -> Self {
        Self { router }
    }
}

/// The parts of a context that the stamp keeps.
#[derive(Clone)]
struct Parts {
    base_url: Vec<u8>,
    method: Vec<u8>,
    host: Vec<u8>,
    scheme: Vec<u8>,
    http_port: i64,
    https_port: i64,
    path_info: Vec<u8>,
    query_string: Vec<u8>,
}

impl Parts {
    fn of(context: &RequestContext) -> Self {
        Self {
            base_url: context.base_url().as_bytes().to_vec(),
            method: context.method().as_bytes().to_vec(),
            host: context.host().as_bytes().to_vec(),
            scheme: context.scheme().as_bytes().to_vec(),
            http_port: context.http_port(),
            https_port: context.https_port(),
            path_info: context.path_info().as_bytes().to_vec(),
            query_string: context.query_string().as_bytes().to_vec(),
        }
    }

    fn of_stamp(stamp: &RouterContextStamp) -> Self {
        Self {
            base_url: stamp.get_base_url().as_bytes().to_vec(),
            method: stamp.get_method().as_bytes().to_vec(),
            host: stamp.get_host().as_bytes().to_vec(),
            scheme: stamp.get_scheme().as_bytes().to_vec(),
            http_port: *stamp.get_http_port(),
            https_port: *stamp.get_https_port(),
            path_info: stamp.get_path_info().as_bytes().to_vec(),
            query_string: stamp.get_query_string().as_bytes().to_vec(),
        }
    }

    fn apply(&self, context: &mut RequestContext) {
        context
            .set_base_url(&self.base_url)
            .set_method(&self.method)
            .set_host(&self.host)
            .set_scheme(&self.scheme)
            .set_http_port(self.http_port)
            .set_https_port(self.https_port)
            .set_path_info(&self.path_info)
            .set_query_string(Some(&self.query_string));
    }

    fn stamp(&self) -> RouterContextStamp {
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        RouterContextStamp::new(
            text(&self.base_url),
            text(&self.method),
            text(&self.host),
            text(&self.scheme),
            self.http_port,
            self.https_port,
            text(&self.path_info),
            text(&self.query_string),
        )
    }
}

impl MiddlewareInterface for RouterContextMiddleware {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Messenger\\Middleware\\RouterContextMiddleware".to_owned()
    }

    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let context = self.router.get_context();

        let context_stamp = envelope
            .last(ConsumedByWorkerStamp::CLASS)
            .and_then(|_| envelope.last_of::<RouterContextStamp>(RouterContextStamp::CLASS));
        let Some(context_stamp) = context_stamp else {
            let stamp = context.with(|context| Parts::of(context).stamp());
            let envelope = envelope.with_stamp(stamp);

            return stack.next().handle(envelope, stack);
        };

        let current = context.with(Parts::of);

        context.with_mut(|context| Parts::of_stamp(&context_stamp).apply(context));

        let result = stack.next().handle(envelope, stack);
        context.with_mut(|context| current.apply(context));
        result
    }
}
