//! Port of Symfony\Bridge\Twig\Mime\BodyRenderer.php: renders the text and
//! HTML templates of a `TemplatedEmail`, and the text body from the HTML
//! one when it has none.
//!
//! php2rust's Twig environment is not `Send`, and a renderer is a service
//! that any thread uses: the renderer holds a [`TwigEnvironment`], which
//! gives the environment of the thread that renders (the container's
//! `twig` service [`EnvironmentObject`], or an [`EnvironmentFn`]).
//!
//! While the templates render, the e-mail is shared with their `email`
//! variable ([`WrappedTemplatedEmail`]), as PHP shares the object.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Mime/BodyRenderer.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment is shared on its thread (Rc)"
)]

use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use php_value::{Key, PhpArray, Value};
use symfony_mime::html_to_text_converter::HtmlToTextConverterInterface;
use symfony_mime::part::Body;
use symfony_mime::{AnyMessage, BodyRendererInterface, Class, Email, Error, Result};
use symfony_translation::locale_switcher::LocaleSwitcher;
use twig::Environment;

use super::templated_email::{TemplatedEmail, TemplatedEmailExt};
use super::wrapped_templated_email::WrappedTemplatedEmail;
use crate::service::EnvironmentObject;

/// What gives the Twig environment of the thread that renders.
pub trait TwigEnvironment: Send + Sync {
    /// The environment of this thread.
    ///
    /// # Errors
    ///
    /// What building the environment throws.
    fn environment(&self) -> std::result::Result<Rc<Environment>, twig::Error>;
}

impl TwigEnvironment for EnvironmentObject {
    fn environment(&self) -> std::result::Result<Rc<Environment>, twig::Error> {
        Self::environment(self)
    }
}

/// An environment that a function builds, once on each thread that asks.
pub struct EnvironmentFn {
    id: usize,
    build: Box<dyn Fn() -> std::result::Result<Environment, twig::Error> + Send + Sync>,
}

thread_local! {
    /// The environments built on this thread, by [`EnvironmentFn`] id.
    static BUILT: std::cell::RefCell<Vec<(usize, Rc<Environment>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

impl EnvironmentFn {
    /// The environment `build` gives.
    pub fn new(
        build: impl Fn() -> std::result::Result<Environment, twig::Error> + Send + Sync + 'static,
    ) -> Arc<Self> {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        Arc::new(Self {
            id: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            build: Box::new(build),
        })
    }
}

impl TwigEnvironment for EnvironmentFn {
    fn environment(&self) -> std::result::Result<Rc<Environment>, twig::Error> {
        if let Some(environment) = BUILT.with(|built| {
            built
                .borrow()
                .iter()
                .find(|(id, _)| *id == self.id)
                .map(|(_, environment)| Rc::clone(environment))
        }) {
            return Ok(environment);
        }
        let environment = Rc::new((self.build)()?);
        BUILT.with(|built| built.borrow_mut().push((self.id, Rc::clone(&environment))));
        Ok(environment)
    }
}

/// An HTML to text converter of a renderer.
pub type SharedConverter = Arc<dyn HtmlToTextConverterInterface + Send + Sync>;

/// `final class BodyRenderer implements BodyRendererInterface`.
pub struct BodyRenderer {
    twig: Arc<dyn TwigEnvironment>,
    context: PhpArray,
    converter: SharedConverter,
    locale_switcher: Option<Arc<LocaleSwitcher>>,
}

/// A Twig error as the renderer throws it.
#[expect(clippy::needless_pass_by_value, reason = "used as map_err(twig_error)")]
fn twig_error(error: twig::Error) -> Error {
    let thrown = crate::service::thrown(&error);
    Error::foreign(
        vec![
            thrown.class,
            "Twig\\Error\\Error".to_owned(),
            "Exception".to_owned(),
            "Throwable".to_owned(),
        ],
        thrown.message.to_string_lossy(),
    )
}

/// `array_merge(...$arrays)`: string keys are replaced, integer keys are
/// numbered again.
fn array_merge(arrays: &[&PhpArray]) -> PhpArray {
    let mut merged = PhpArray::new();
    for array in arrays {
        for (key, value) in array.iter() {
            match key {
                Key::Int(_) => {
                    let index = merged.next_index().unwrap_or_default();
                    merged.insert(index, value.clone());
                }
                Key::Str(_) => merged.insert(key.clone(), value.clone()),
            }
        }
    }
    merged
}

/// `!$body` of a text body: none, `''` or `'0'`.
fn is_empty(body: Option<&Body>) -> bool {
    match body {
        None => true,
        Some(Body::String(text)) => text.is_empty() || text == b"0",
        Some(_) => false,
    }
}

impl BodyRenderer {
    /// `new BodyRenderer($twig, $context, $converter, $localeSwitcher)`:
    /// without a converter, league/html-to-markdown's when symfony-mime
    /// has it (its feature `html-to-markdown`), else the default one.
    pub fn new(
        twig: Arc<dyn TwigEnvironment>,
        context: PhpArray,
        converter: Option<SharedConverter>,
        locale_switcher: Option<Arc<LocaleSwitcher>>,
    ) -> Self {
        let converter = converter.unwrap_or_else(|| {
            Arc::new(symfony_mime::html_to_text_converter::LeagueHtmlToMarkdownConverter::new())
        });
        Self {
            twig,
            context,
            converter,
            locale_switcher,
        }
    }

    /// The callback of `render()`: renders the templates of `message`.
    fn render_templates(&self, message: &mut Email) -> Result<()> {
        let message_context = message.get_context()?;

        if message_context
            .get(&Key::from("email"))
            .is_some_and(|value| !matches!(value, Value::Null))
        {
            return Err(Error::new(
                Class::InvalidArgument,
                format!(
                    "A \"{}\" context cannot have an \"email\" entry as this is a reserved variable.",
                    message.class()
                ),
            ));
        }

        let shared = Arc::new(Mutex::new(std::mem::take(message)));
        let wrapped = WrappedTemplatedEmail::new(Arc::clone(&self.twig), Arc::clone(&shared));
        let mut email = PhpArray::new();
        email.insert("email", Value::new_object(wrapped));
        let vars = array_merge(&[&self.context, &message_context, &email]);
        drop(email);

        let rendered = self.render_with(&shared, vars);
        *message = match Arc::try_unwrap(shared) {
            Ok(mutex) => mutex.into_inner().unwrap_or_else(PoisonError::into_inner),
            Err(shared) => shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone(),
        };
        rendered?;

        message.mark_as_rendered()?;

        // if text body is empty, compute one from the HTML body
        if is_empty(message.get_text_body())
            && let Some(html) = message.get_html_body()
        {
            let html = match html {
                Body::String(html) => html.clone(),
                Body::Stream(stream) => stream
                    .read_rest()
                    .map_err(|error| Error::new(Class::Runtime, error.to_string()))?,
                Body::File(_) => Vec::new(),
            };
            let charset = message.get_html_charset().unwrap_or("utf-8").to_owned();
            let text = self.converter.convert(&html, &charset)?;
            message.text(Some(Body::from(text)), &charset)?;
        }
        Ok(())
    }

    /// The text and HTML templates of the e-mail in `shared`, rendered
    /// with `vars`.
    fn render_with(&self, shared: &Arc<Mutex<Email>>, vars: PhpArray) -> Result<()> {
        let lock = || shared.lock().unwrap_or_else(PoisonError::into_inner);
        let environment = self.twig.environment().map_err(twig_error)?;
        let template = lock()
            .get_text_template()?
            .filter(|t| !t.is_empty() && t != "0");
        if let Some(template) = template {
            let text = environment
                .render(template.as_bytes(), vars.clone())
                .map_err(twig_error)?;
            lock().text(Some(Body::from(text)), "utf-8")?;
        }
        let template = lock()
            .get_html_template()?
            .filter(|t| !t.is_empty() && t != "0");
        if let Some(template) = template {
            let html = environment
                .render(template.as_bytes(), vars)
                .map_err(twig_error)?;
            lock().html(Some(Body::from(html)), "utf-8")?;
        }
        Ok(())
    }
}

impl BodyRendererInterface for BodyRenderer {
    fn render(&self, message: &mut AnyMessage) -> Result<()> {
        let AnyMessage::Email(message) = message else {
            return Ok(());
        };
        if message.subclass_of::<TemplatedEmail>().is_none() {
            return Ok(());
        }

        if message.is_rendered()? {
            // email has already been rendered
            return Ok(());
        }

        let locale = message.get_locale()?.filter(|l| !l.is_empty() && l != "0");
        if let (Some(locale), Some(locale_switcher)) = (locale, &self.locale_switcher) {
            return locale_switcher
                .run_with_locale(&locale, |_| self.render_templates(message))
                .map_err(|thrown| {
                    Error::foreign(vec![thrown.class], thrown.message.to_string_lossy())
                })?;
        }

        self.render_templates(message)
    }
}
