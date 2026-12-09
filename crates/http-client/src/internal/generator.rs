//! PHP generators: a function body that yields values one at a time and
//! runs only as far as the consumer asks, written as an `async` block.
//!
//! [`Generator::new`] takes a function that gets a [`Co`] and returns the
//! body as a future; `co.yield_(value).await` is PHP's `yield $value`,
//! and the body's `Err` is a throw out of the generator, given as the
//! last item. The future is polled with a no-op waker and never waits on
//! anything else, so no async runtime is involved: `next()` runs the body
//! to its next `yield_` or to its end, as PHP's `next()` does. A
//! `yield from $inner` is a loop over the inner iterator with a
//! `yield_` for each item.
//!
//! Upstream: none

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Waker};

use crate::exception::Result;

/// The body of a generator.
type Body = Pin<Box<dyn Future<Output = Result<()>> + Send>>;

/// The handle a generator's body yields through.
pub struct Co<T> {
    slot: Arc<Mutex<Option<T>>>,
}

impl<T> Clone for Co<T> {
    fn clone(&self) -> Self {
        Self {
            slot: Arc::clone(&self.slot),
        }
    }
}

impl<T> fmt::Debug for Co<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Co")
    }
}

impl<T: Send> Co<T> {
    /// `yield $value`: the body stops here until the next `next()`.
    pub fn yield_(&self, value: T) -> impl Future<Output = ()> + Send + use<T> {
        *self.slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(value);
        YieldOnce(false)
    }
}

/// A future that is pending once, which hands control back to `next()`.
struct YieldOnce(bool);

impl Future for YieldOnce {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            Poll::Ready(())
        } else {
            self.0 = true;
            Poll::Pending
        }
    }
}

/// A PHP generator of `Result<T>` items.
pub struct Generator<T> {
    slot: Arc<Mutex<Option<T>>>,
    body: Option<Body>,
}

impl<T> fmt::Debug for Generator<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Generator")
    }
}

impl<T: Send + 'static> Generator<T> {
    /// A generator running `body`, which does not start before the first
    /// `next()`.
    pub fn new<F, Fut>(body: F) -> Self
    where
        F: FnOnce(Co<T>) -> Fut,
        Fut: Future<Output = Result<()>> + Send + 'static,
    {
        let slot = Arc::new(Mutex::new(None));
        let co = Co {
            slot: Arc::clone(&slot),
        };
        Self {
            slot,
            body: Some(Box::pin(body(co))),
        }
    }

    /// Whether the body ran to its end.
    pub const fn is_done(&self) -> bool {
        self.body.is_none()
    }
}

impl<T: Send + 'static> Iterator for Generator<T> {
    type Item = Result<T>;

    fn next(&mut self) -> Option<Result<T>> {
        let body = self.body.as_mut()?;
        let mut cx = Context::from_waker(Waker::noop());
        match body.as_mut().poll(&mut cx) {
            Poll::Pending => {
                let value = self
                    .slot
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .take();
                // A body awaits nothing but `yield_`, so a pending body
                // always left a value.
                value.map(Ok)
            }
            Poll::Ready(result) => {
                self.body = None;
                result.err().map(Err)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exception::Exception;

    #[test]
    fn runs_lazily_and_in_order() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&log);
        let mut generator = Generator::new(move |co| async move {
            seen.lock().unwrap().push("start");
            co.yield_(1).await;
            seen.lock().unwrap().push("after 1");
            co.yield_(2).await;
            seen.lock().unwrap().push("end");
            Ok(())
        });
        assert!(log.lock().unwrap().is_empty());
        assert_eq!(1, generator.next().unwrap().unwrap());
        assert_eq!(vec!["start"], *log.lock().unwrap());
        assert_eq!(2, generator.next().unwrap().unwrap());
        assert!(generator.next().is_none());
        assert_eq!(vec!["start", "after 1", "end"], *log.lock().unwrap());
        assert!(generator.is_done());
    }

    #[test]
    fn a_throw_is_the_last_item() {
        let mut generator = Generator::new(|co| async move {
            co.yield_(1).await;
            Err(Exception::transport("boom"))
        });
        assert_eq!(1, generator.next().unwrap().unwrap());
        assert_eq!(
            b"boom",
            generator.next().unwrap().unwrap_err().message().as_bytes()
        );
        assert!(generator.next().is_none());
    }

    #[test]
    fn yields_from_an_inner_generator() {
        let mut generator = Generator::new(|co| async move {
            let inner = Generator::new(|inner_co| async move {
                inner_co.yield_(1).await;
                inner_co.yield_(2).await;
                Ok(())
            });
            for item in inner {
                co.yield_(item?).await;
            }
            co.yield_(3).await;
            Ok(())
        });
        let items: Vec<i32> = generator.by_ref().map(|i| i.unwrap()).collect();
        assert_eq!(vec![1, 2, 3], items);
    }
}
