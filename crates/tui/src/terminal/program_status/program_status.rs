//! `Symfony\Component\Tui\Terminal\ProgramStatus\ProgramStatus`.
//!
//! Upstream: symfony/tui Terminal/ProgramStatus/ProgramStatus.php

use php2rs_compatibility_tools::value::base64;

use super::{ProgramBlockKind, ProgramState};
use crate::ansi::AnsiUtils;
use crate::php::{mb_scrub, rtrim, trim};
use crate::{Exception, Result};

const MAX_ID_BYTES: usize = 128;
const MAX_ID_SEGMENTS: usize = 8;
const MAX_NAME_BYTES: usize = 32;
const MAX_MESSAGE_BYTES: usize = 2048;
const MAX_TITLE_BYTES: usize = 192;

/// The optional arguments of `new ProgramStatus(...)`.
#[derive(Debug, Clone, Default)]
pub struct ProgramStatusOptions {
    /// `$message`: one human-readable line; control characters are replaced
    /// by spaces and long text is cut.
    pub message: Option<Vec<u8>>,
    /// `$app`: a stable identifier for the program, like "cargo" or
    /// "terraform".
    pub app: Option<String>,
    /// `$kind`: what a blocked program waits for.
    pub kind: Option<ProgramBlockKind>,
    /// `$progress`: a percentage for a working or blocked program, none
    /// when indeterminate.
    pub progress: Option<i64>,
    /// `$id`: the task the report is about, none for the program itself.
    pub id: Option<String>,
    /// `$title`: a short label for the task; control characters are
    /// replaced by spaces and long text is cut.
    pub title: Option<Vec<u8>>,
}

/// A program status report, as defined by the Program Status Protocol (OSC
/// 7501).
///
/// The terminal decides how to present it: a tab indicator, a notification,
/// an inbox, etc.
///
/// A report without an id describes the program itself. A program running
/// several tasks, like workers or sub-agents, can describe each of them with
/// its own id; a "/" in an id makes "build/test" a child of "build".
///
/// A report replaces the previous one with the same id as a whole, so each
/// report repeats the app and title it wants to keep.
///
/// See <https://www.superlogical.com/rex/docs/build/program-status>.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramStatus {
    state: ProgramState,
    message: Option<Vec<u8>>,
    app: Option<String>,
    kind: Option<ProgramBlockKind>,
    progress: Option<i64>,
    id: Option<String>,
    title: Option<Vec<u8>>,
}

impl ProgramStatus {
    /// `new ProgramStatus($state, ...)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an app, an id, a kind or a progress
    /// the protocol does not allow.
    pub fn new(state: ProgramState, options: ProgramStatusOptions) -> Result<Self> {
        let ProgramStatusOptions {
            message,
            app,
            kind,
            progress,
            id,
            title,
        } = options;

        if let Some(app) = &app
            && !is_name(app)
        {
            return Err(Exception::InvalidArgument(format!(
                "The program status app \"{app}\" must be 1 to 32 characters among letters, digits, \"_\", \".\", \"+\" and \"-\"."
            )));
        }

        if let Some(id) = &id {
            validate_id(id)?;
        }

        if kind.is_some() && state != ProgramState::Blocked {
            return Err(Exception::InvalidArgument(format!(
                "A program status kind is only supported for the \"blocked\" state, \"{}\" given.",
                state.value()
            )));
        }

        if let Some(progress) = progress {
            if !matches!(state, ProgramState::Working | ProgramState::Blocked) {
                return Err(Exception::InvalidArgument(format!(
                    "A program status progress is only supported for the \"working\" and \"blocked\" states, \"{}\" given.",
                    state.value()
                )));
            }

            if !(0..=100).contains(&progress) {
                return Err(Exception::InvalidArgument(format!(
                    "The program status progress must be between 0 and 100, {progress} given."
                )));
            }
        }

        Ok(Self {
            state,
            message: message.and_then(|message| normalize_text(&message, MAX_MESSAGE_BYTES)),
            app,
            kind,
            progress,
            id,
            title: title.and_then(|title| normalize_text(&title, MAX_TITLE_BYTES)),
        })
    }

    /// `$state`.
    #[must_use]
    pub const fn state(&self) -> ProgramState {
        self.state
    }

    /// `$message`.
    #[must_use]
    pub fn message(&self) -> Option<&[u8]> {
        self.message.as_deref()
    }

    /// `$app`.
    #[must_use]
    pub fn app(&self) -> Option<&str> {
        self.app.as_deref()
    }

    /// `$kind`.
    #[must_use]
    pub const fn kind(&self) -> Option<ProgramBlockKind> {
        self.kind
    }

    /// `$progress`.
    #[must_use]
    pub const fn progress(&self) -> Option<i64> {
        self.progress
    }

    /// `$id`.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// `$title`.
    #[must_use]
    pub fn title(&self) -> Option<&[u8]> {
        self.title.as_deref()
    }

    /// The sequence that removes the record of a task and the records
    /// beneath it, or every record when no id is given.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an id that is not valid.
    pub fn to_clear_escape_sequence(id: Option<&str>) -> Result<Vec<u8>> {
        let Some(id) = id else {
            return Ok(b"\x1b]7501;state=clear\x1b\\".to_vec());
        };

        validate_id(id)?;

        Ok(format!("\x1b]7501;state=clear:id={id}\x1b\\").into_bytes())
    }

    /// `toEscapeSequence()`.
    #[must_use]
    pub fn to_escape_sequence(&self) -> Vec<u8> {
        let mut pairs = vec![format!("state={}", self.state.value())];
        if let Some(id) = &self.id {
            pairs.push(format!("id={id}"));
        }
        if let Some(kind) = self.kind {
            pairs.push(format!("kind={}", kind.value()));
        }
        if let Some(progress) = self.progress {
            pairs.push(format!("progress={progress}"));
        }
        if let Some(app) = &self.app {
            pairs.push(format!("app={app}"));
        }
        if let Some(title) = &self.title {
            pairs.push(format!("title={}", base64::encode(title)));
        }
        if let Some(message) = &self.message {
            pairs.push(format!("msg={}", base64::encode(message)));
        }

        format!("\x1b]7501;{}\x1b\\", pairs.join(":")).into_bytes()
    }
}

/// `preg_match('/^[A-Za-z0-9_.+-]{1,32}$/D', $name)`.
fn is_name(name: &str) -> bool {
    (1..=MAX_NAME_BYTES).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'+' | b'-'))
}

fn validate_id(id: &str) -> Result<()> {
    if id.len() > MAX_ID_BYTES
        || id.split('/').count() > MAX_ID_SEGMENTS
        || !id.split('/').all(is_name)
    {
        return Err(Exception::InvalidArgument(format!(
            "The program status id \"{id}\" must be up to 8 \"/\"-separated segments of 1 to 32 characters among letters, digits, \"_\", \".\", \"+\" and \"-\", and at most 128 bytes."
        )));
    }

    Ok(())
}

/// Terminals discard a whole report whose text holds a control character or
/// exceeds the size limit, so the text is made safe instead.
fn normalize_text(text: &[u8], max_bytes: usize) -> Option<Vec<u8>> {
    let mut safe = String::with_capacity(text.len());
    let mut in_controls = false;
    // The C0 and C1 control characters: a run of them is one space
    for c in mb_scrub(&AnsiUtils::strip_ansi_codes(text)).chars() {
        if c.is_control() {
            if !in_controls {
                safe.push(' ');
            }
        } else {
            safe.push(c);
        }
        in_controls = c.is_control();
    }

    let mut text = trim(safe.as_bytes());
    if text.len() > max_bytes {
        // Cut between two characters; the text is valid UTF-8
        let mut end = max_bytes;
        while end > 0 && text[end] & 0xc0 == 0x80 {
            end -= 1;
        }
        text = rtrim(&text[..end]);
    }

    (!text.is_empty()).then(|| text.to_vec())
}
