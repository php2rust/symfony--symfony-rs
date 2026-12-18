//! `Symfony\Component\Tui\Widget\LoaderWidget`: an animated spinner with a
//! message, ticking on its TUI while it runs.
//!
//! Upstream: symfony/tui Widget/LoaderWidget.php
#![expect(
    clippy::disallowed_types,
    reason = "a widget is shared by its parent and the application, as a PHP object"
)]

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use indexmap::IndexMap;

use super::util::string_utils;
use super::{AbstractWidget, Lines, ScheduledTickTrait, Widget, WidgetContext};
use crate::ansi::AnsiUtils;
use crate::r#loop::PeriodicStepper;
use crate::render::RenderContext;
use crate::{Exception, Result};

const DEFAULT_STYLE: &str = "dots";
const DEFAULT_INTERVAL_MS: i64 = 80;

thread_local! {
    /// `LoaderWidget::$styles`: the spinners by name, which
    /// `addSpinner()` extends.
    static STYLES: RefCell<IndexMap<String, Vec<String>>> = RefCell::new(default_styles());
}

fn default_styles() -> IndexMap<String, Vec<String>> {
    let styles: [(&str, &[&str]); 8] = [
        ("line", &["-", "\\", "|", "/"]),
        ("dots", &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"]),
        ("bounce", &["⠁", "⠂", "⠄", "⡀", "⢀", "⠠", "⠐", "⠈"]),
        (
            "pulse",
            &[
                "⠁", "⠉", "⠋", "⠛", "⠟", "⠿", "⡿", "⣿", "⡿", "⠿", "⠟", "⠛", "⠋", "⠉", "⠁",
            ],
        ),
        (
            "bar",
            &[
                "▁", "▂", "▃", "▄", "▅", "▆", "▇", "█", "▇", "▆", "▅", "▄", "▃", "▂", "▁",
            ],
        ),
        ("shade", &["░", "▒", "▓", "█", "▓", "▒", "░"]),
        ("arc", &["◜", "◝", "◞", "◟"]),
        ("circle", &["◐", "◓", "◑", "◒"]),
    ];

    styles
        .into_iter()
        .map(|(name, frames)| {
            (
                name.to_owned(),
                frames.iter().map(|&frame| frame.to_owned()).collect(),
            )
        })
        .collect()
}

/// The loader part of a widget, from the widget: how the tick callback
/// reaches the `LoaderWidget` of a subclass.
type LoaderOf = fn(&dyn Widget) -> Option<&LoaderWidget>;

/// `LoaderWidget`.
pub struct LoaderWidget {
    base: AbstractWidget,
    scheduled_tick: ScheduledTickTrait,
    loader_of: LoaderOf,
    frames: RefCell<Vec<Vec<u8>>>,
    finished_indicator: RefCell<Vec<u8>>,
    frame: Cell<usize>,
    running: Cell<bool>,
    finished: Cell<bool>,
    frame_stepper: RefCell<PeriodicStepper>,
    message: RefCell<Vec<u8>>,
}

/// The message on one line, without control bytes.
fn clean_message(message: &[u8]) -> Vec<u8> {
    string_utils::strip_control_bytes(&to_single_line(&string_utils::sanitize_utf8(message)))
}

impl LoaderWidget {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Tui\\Widget\\LoaderWidget";

    /// `new LoaderWidget()`: "Loading...".
    #[must_use]
    pub fn new() -> Rc<Self> {
        Self::with_message("Loading...")
    }

    /// `new LoaderWidget($message)`.
    #[must_use]
    pub fn with_message(message: impl AsRef<[u8]>) -> Rc<Self> {
        AbstractWidget::share(Self::with_hierarchy(&[Self::CLASS], message, |widget| {
            (widget as &dyn Any).downcast_ref::<Self>()
        }))
    }

    /// The loader part of a widget whose class extends `LoaderWidget`:
    /// `class_hierarchy` starts with `LoaderWidget`, and `loader_of` finds
    /// this part in the widget.
    #[must_use]
    pub fn with_hierarchy(
        class_hierarchy: &'static [&'static str],
        message: impl AsRef<[u8]>,
        loader_of: LoaderOf,
    ) -> Self {
        let frames = STYLES.with_borrow(|styles| {
            styles.get(DEFAULT_STYLE).map_or_default(|frames| {
                frames
                    .iter()
                    .map(|frame| frame.as_bytes().to_vec())
                    .collect()
            })
        });
        let frame_stepper = PeriodicStepper::every_ms(DEFAULT_INTERVAL_MS, 8)
            .unwrap_or_else(|_| unreachable!("80 ms is a valid interval"));

        Self {
            base: AbstractWidget::new(class_hierarchy),
            scheduled_tick: ScheduledTickTrait::default(),
            loader_of,
            frames: RefCell::new(frames),
            finished_indicator: RefCell::new(Vec::new()),
            frame: Cell::new(0),
            running: Cell::new(false),
            finished: Cell::new(false),
            frame_stepper: RefCell::new(frame_stepper),
            message: RefCell::new(clean_message(message.as_ref())),
        }
    }

    /// `start()`: the spinner runs from its first frame.
    ///
    /// # Errors
    ///
    /// None for the intervals the stepper holds.
    pub fn start(&self) -> Result<()> {
        if self.running.get() {
            return Ok(());
        }

        self.running.set(true);
        self.finished.set(false);
        self.frame.set(0);
        self.frame_stepper.borrow_mut().reset();
        self.base.invalidate();
        if let Some(context) = self.base.get_context() {
            context.request_render(false);
        }

        self.start_scheduled_tick()
    }

    /// `stop()`: the spinner stops, showing the finished indicator if any.
    pub fn stop(&self) {
        let was_running = self.running.get();
        self.running.set(false);
        self.finished.set(true);
        if was_running {
            self.scheduled_tick
                .clear_scheduled_tick(self.base.get_context().as_ref());
        }
        self.base.invalidate();
        if let Some(context) = self.base.get_context() {
            context.request_render(false);
        }
    }

    /// `isRunning()`.
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.running.get()
    }

    /// `setMessage()`.
    pub fn set_message(&self, message: impl AsRef<[u8]>) -> &Self {
        let message = clean_message(message.as_ref());
        if *self.message.borrow() != message {
            self.message.replace(message);
            self.base.invalidate();
            if let Some(context) = self.base.get_context() {
                context.request_render(false);
            }
        }
        self
    }

    /// `LoaderWidget::addSpinner()`: a spinner style for every loader.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for fewer than 2 frames.
    pub fn add_spinner(name: &str, frames: &[&str]) -> Result<()> {
        if frames.len() < 2 {
            return Err(Exception::InvalidArgument(
                "Must have at least 2 indicator frame characters.".to_owned(),
            ));
        }

        STYLES.with_borrow_mut(|styles| {
            styles.insert(
                name.to_owned(),
                frames.iter().map(|&frame| frame.to_owned()).collect(),
            );
        });

        Ok(())
    }

    /// `setSpinner()`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an unknown style.
    pub fn set_spinner(&self, name: &str) -> Result<&Self> {
        let frames = STYLES.with_borrow(|styles| match styles.get(name) {
            Some(frames) => Ok(frames
                .iter()
                .map(|frame| frame.as_bytes().to_vec())
                .collect()),
            None => Err(Exception::InvalidArgument(format!(
                "Unknown loader style \"{name}\". Available styles: \"{}\".",
                styles
                    .keys()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join("\", \"")
            ))),
        })?;

        self.frames.replace(frames);
        self.frame.set(0);
        self.base.invalidate();
        Ok(self)
    }

    /// `setIntervalMs()`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an interval that is not positive.
    pub fn set_interval_ms(&self, interval_ms: i64) -> Result<&Self> {
        self.frame_stepper
            .borrow_mut()
            .set_interval_ms(interval_ms)?;
        if self.running.get() {
            self.start_scheduled_tick()?;
        }
        Ok(self)
    }

    /// `setFinishedIndicator()`.
    pub fn set_finished_indicator(&self, finished_indicator: impl Into<Vec<u8>>) -> &Self {
        self.finished_indicator.replace(finished_indicator.into());
        self.base.invalidate();
        self
    }

    /// `getMessage()`.
    #[must_use]
    pub fn get_message(&self) -> Vec<u8> {
        self.message.borrow().clone()
    }

    /// `getSpinnerFrame()`.
    #[must_use]
    pub fn get_spinner_frame(&self) -> Vec<u8> {
        self.frames
            .borrow()
            .get(self.frame.get())
            .cloned()
            .unwrap_or_default()
    }

    /// `tick()`: advance the spinner by the frames due; whether it moved.
    pub fn tick(&self, delta_time: Option<f64>) -> bool {
        if !self.running.get() {
            return false;
        }

        let steps = self.frame_stepper.borrow_mut().advance(delta_time);
        if steps == 0 {
            return false;
        }

        let count = self.frames.borrow().len().max(1);
        let steps = usize::try_from(steps).unwrap_or(0);
        self.frame.set((self.frame.get() + steps) % count);
        self.base.invalidate();
        true
    }

    /// The scheduled tick. Rust only: upstream's tests read the private
    /// trait state by reflection.
    #[must_use]
    pub const fn scheduled_tick(&self) -> &ScheduledTickTrait {
        &self.scheduled_tick
    }

    /// The base. Rust only: what a subclass renders and attaches through.
    #[must_use]
    pub const fn base(&self) -> &AbstractWidget {
        &self.base
    }

    /// `startScheduledTick($this->frameStepper->getIntervalSeconds())`.
    fn start_scheduled_tick(&self) -> Result<()> {
        let interval = self.frame_stepper.borrow().get_interval_seconds();
        self.scheduled_tick.start_scheduled_tick(
            interval,
            self.base.get_context().as_ref(),
            self.tick_callback(),
        )
    }

    /// `onScheduledTick()`: `$this->tick()`, through a weak reference.
    fn tick_callback(&self) -> impl FnMut() + 'static {
        let this: Weak<dyn Widget> = self.base.this().map_or_else(
            || Weak::<Self>::new() as Weak<dyn Widget>,
            |this| Rc::downgrade(&this),
        );
        let loader_of = self.loader_of;
        move || {
            if let Some(widget) = this.upgrade()
                && let Some(loader) = loader_of(&*widget)
            {
                loader.tick(None);
            }
        }
    }

    /// `render()`.
    #[must_use]
    pub fn render_loader(&self, context: &RenderContext) -> Lines {
        let columns = context.get_columns();

        let indicator = if self.running.get() {
            self.get_spinner_frame()
        } else if self.finished.get() && !self.finished_indicator.borrow().is_empty() {
            self.finished_indicator.borrow().clone()
        } else {
            return Vec::new();
        };

        let Some(this) = self.base.this() else {
            return Vec::new();
        };
        let styled_indicator = this.apply_element("spinner", &indicator);
        let styled_message = this.apply_element("message", &self.message.borrow());
        let text = [styled_indicator.as_slice(), b" ", &styled_message].concat();
        let line = AnsiUtils::truncate_to_width(&text, columns, b"...", false);
        let visible_len = i64::try_from(AnsiUtils::visible_width(&line)).unwrap_or(i64::MAX);
        let right_fill = vec![b' '; usize::try_from((columns - visible_len).max(0)).unwrap_or(0)];

        vec![Vec::new(), [line, right_fill].concat()]
    }

    /// `onAttach()`.
    pub fn attach_loader(&self) {
        if self.running.get() {
            self.frame_stepper.borrow_mut().reset();
            let interval_known = self
                .scheduled_tick
                .resume_scheduled_tick(self.base.get_context().as_ref(), self.tick_callback());
            // The interval was valid when it was started.
            drop(interval_known);
        }
    }

    /// `onDetach()`.
    pub fn detach_loader(&self) {
        self.scheduled_tick
            .stop_scheduled_tick(self.base.get_context().as_ref());
    }
}

impl Widget for LoaderWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, context: &RenderContext) -> Result<Lines> {
        Ok(self.render_loader(context))
    }

    fn on_attach(&self, _context: &Rc<WidgetContext>) {
        self.attach_loader();
    }

    fn on_detach(&self) {
        self.detach_loader();
    }
}

/// `preg_replace('/[\r\n]+/', ' ', $text)`.
fn to_single_line(text: &[u8]) -> Vec<u8> {
    let mut result = Vec::with_capacity(text.len());
    let mut in_break = false;
    for &b in text {
        if b == b'\r' || b == b'\n' {
            if !in_break {
                result.push(b' ');
                in_break = true;
            }
        } else {
            result.push(b);
            in_break = false;
        }
    }
    result
}
