//! Port of `Symfony\Component\Messenger\Middleware\RouterContextMiddleware`:
//! keeps the router's context of the dispatch in a `RouterContextStamp`,
//! and puts it back on the router while a worker handles the message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/RouterContextMiddleware.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_routing::request_context::{
    RequestContext, RequestContextAwareInterface, RunWith, run_with,
};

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

/// The stamp of the current context. The parameters keep only what a
/// stamp can carry: scalars, `null`, and the text of `\Stringable`
/// objects.
fn stamp_of(context: &RequestContext) -> RouterContextStamp {
    let text = |text: &PhpString| text.to_string_lossy().into_owned();
    let mut parameters = PhpArray::new();
    for (name, value) in context.parameters() {
        let value = match value {
            Value::Object(object) if object.is_stringable() => match object.to_php_string() {
                Some(text) => Value::String(text),
                None => continue,
            },
            Value::Object(_) | Value::Array(_) => continue,
            scalar => scalar.clone(),
        };
        parameters.insert(name.clone(), value);
    }

    RouterContextStamp::new(
        text(context.base_url()),
        text(context.method()),
        text(context.host()),
        text(context.scheme()),
        context.http_port(),
        context.https_port(),
        text(context.path_info()),
        text(context.query_string()),
    )
    .with_parameters(parameters)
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
            let stamp = context.with(stamp_of);
            let envelope = envelope.with_stamp(stamp);

            return stack.next().handle(envelope, stack);
        };

        let mut parameters = context.with(|context| context.parameters().clone());
        for (name, value) in context_stamp.get_parameters() {
            parameters.insert(name.clone(), value.clone());
        }

        run_with(
            &context,
            || stack.next().handle(envelope, stack),
            &RunWith {
                base_url: Some(context_stamp.get_base_url()),
                method: Some(context_stamp.get_method()),
                host: Some(context_stamp.get_host()),
                scheme: Some(context_stamp.get_scheme()),
                http_port: Some(*context_stamp.get_http_port()),
                https_port: Some(*context_stamp.get_https_port()),
                path_info: Some(context_stamp.get_path_info()),
                query_string: Some(context_stamp.get_query_string()),
                parameters: Some(parameters),
            },
        )
    }
}
