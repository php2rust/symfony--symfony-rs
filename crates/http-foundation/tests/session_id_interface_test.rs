//! Session/Storage/Handler/SessionIdInterfaceTest.php at
//! symfony/http-foundation v8.2.3. Names and assertions are PHPUnit's;
//! each data set of `provideHandlers()` is a case. symfony/cache's
//! `DefaultMarshaller` is not this crate's `MarshallerInterface`, so the
//! `marshalling` case wraps the shared `MockMarshaller`: `create_sid()`
//! does not call the marshaller.
//!
//! Upstream: symfony/http-foundation Tests/Session/Storage/Handler/SessionIdInterfaceTest.php

use std::sync::Arc;

use php2rs_rustfony_http_foundation::php_session::SessionHandler;
use php2rs_rustfony_http_foundation::session::storage::handler::SessionHandlerInterface;
use php2rs_rustfony_http_foundation::session::storage::handler::marshalling_session_handler::MarshallingSessionHandler;
use php2rs_rustfony_http_foundation::session::storage::handler::migrating_session_handler::MigratingSessionHandler;
use php2rs_rustfony_http_foundation::session::storage::handler::null_session_handler::NullSessionHandler;
use php2rs_rustfony_http_foundation::session::storage::handler::strict_session_handler::StrictSessionHandler;
use php2rs_rustfony_http_foundation::session::storage::proxy::session_handler_proxy::SessionHandlerProxy;
use rstest::rstest;
use session_handlers::{MockMarshaller, TestResult};

use crate::session_handlers;

type Handler = Result<Arc<dyn SessionHandlerInterface>, Box<dyn std::error::Error>>;

fn null() -> Arc<dyn SessionHandlerInterface> {
    Arc::new(NullSessionHandler::default())
}

fn strict() -> Handler {
    Ok(Arc::new(StrictSessionHandler::new(Arc::new(
        SessionHandler,
    ))?))
}

fn migrating() -> Handler {
    Ok(Arc::new(MigratingSessionHandler::new(null(), null())?))
}

fn proxy() -> Arc<dyn SessionHandlerInterface> {
    Arc::new(SessionHandlerProxy::new(null()))
}

fn marshalling() -> Handler {
    Ok(Arc::new(MarshallingSessionHandler::new(
        null(),
        Arc::new(MockMarshaller::default()),
    )?))
}

/// `/^[a-zA-Z0-9,-]{22,}$/`.
fn is_session_id(id: &[u8]) -> bool {
    id.len() >= 22
        && id
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b',' || c == b'-')
}

#[rstest]
#[case::null(Ok(null()))]
#[case::strict(strict())]
#[case::migrating(migrating())]
#[case::proxy(Ok(proxy()))]
#[case::marshalling(marshalling())]
fn testHandlersCreateSessionIds(#[case] handler: Handler) -> TestResult {
    let handler = handler?;
    let id = handler
        .as_session_id()
        .ok_or("not a \\SessionIdInterface")?
        .create_sid()?;
    assert!(is_session_id(id.as_bytes()), "{id:?}");
    Ok(())
}
