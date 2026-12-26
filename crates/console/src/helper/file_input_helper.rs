//! Port of Symfony\Component\Console\Helper\FileInputHelper.php: reads a
//! [`FileQuestion`](crate::question::file_question)'s answer, a file
//! pasted through a terminal image protocol (with bracketed paste mode)
//! or a path, and shows the file it got.
//!
//! `readWithPasteDetection()` is private upstream; its tests call it
//! through reflection, so it is public here. Rust's reads of a stream
//! block, so `readPathInput()` does not switch a non-blocking stream to
//! blocking mode around its read.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Helper/FileInputHelper.php

use php2rs_compatibility_tools::value::string;

use super::terminal_input_helper::TerminalInputHelper;
use crate::cursor::Cursor;
use crate::exception::{ConsoleError, Result};
use crate::formatter::output_formatter::OutputFormatter;
use crate::input::file::input_file::{InputFile, invalid_file, strip_control_bytes};
use crate::input::input_stream::InputStream;
use crate::output::output::{OUTPUT_NORMAL, OutputInterface};
use crate::question::question::Question;
use crate::terminal::image::image_protocol_interface::{ImageProtocolInterface, find};
use crate::terminal::image::iterm2_protocol::ITerm2Protocol;
use crate::terminal::image::kitty_graphics_protocol::KittyGraphicsProtocol;
use crate::terminal::{Terminal, shell_exec};

/// `FileInputHelper`.
#[derive(Default)]
pub struct FileInputHelper {
    protocol: Option<Box<dyn ImageProtocolInterface>>,
}

impl std::fmt::Debug for FileInputHelper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FileInputHelper")
            .field("protocol", &self.protocol.as_ref().map(|p| p.get_name()))
            .finish()
    }
}

impl FileInputHelper {
    /// `FileInputHelper::BPM_ENABLE`: bracketed paste mode on.
    pub const BPM_ENABLE: &'static str = "\x1b[?2004h";
    /// `FileInputHelper::BPM_DISABLE`.
    pub const BPM_DISABLE: &'static str = "\x1b[?2004l";
    /// `FileInputHelper::PASTE_START`.
    pub const PASTE_START: &'static [u8] = b"\x1b[200~";
    /// `FileInputHelper::PASTE_END`.
    pub const PASTE_END: &'static [u8] = b"\x1b[201~";
    /// `FileInputHelper::MAX_PASTE_BYTES`.
    pub const MAX_PASTE_BYTES: usize = 16 * 1024 * 1024;

    /// `new FileInputHelper()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The helper with `$protocol` set (upstream's tests set the private
    /// property through reflection).
    #[must_use]
    pub fn with_protocol(mut self, protocol: Box<dyn ImageProtocolInterface>) -> Self {
        self.protocol = Some(protocol);
        self
    }

    /// `readFileInput($inputStream, $output, $question, $writePrompt)`:
    /// `write_prompt` renders the prompt of a single-file question. A
    /// single answer may give several files, e.g. when dragging and
    /// dropping multiple files at once on a multiple question.
    pub fn read_file_input(
        &mut self,
        input_stream: &InputStream,
        output: &mut dyn OutputInterface,
        question: &Question,
        write_prompt: &mut dyn FnMut(&mut dyn OutputInterface) -> Result<()>,
    ) -> Result<Vec<InputFile>> {
        let can_paste = question.is_paste_allowed()
            && Terminal::supports_image_protocol()
            && Terminal::has_stty_available();
        if can_paste {
            self.protocol = Self::detect_protocol();
        } else if !question.is_path_allowed() {
            return Err(ConsoleError::MissingInput(
                "Terminal does not support image paste and path input is disabled.".to_owned(),
            ));
        }

        let mut input_helper = None;

        let files = (|| {
            // Configure the terminal once for the whole answer, even when several prompts are
            // stacked, instead of re-running stty on every round.
            if can_paste {
                input_helper = Some(TerminalInputHelper::new(input_stream, true)?);
                output.write(Self::BPM_ENABLE)?;
                shell_exec("stty -icanon -echo");
            }

            let read = |output: &mut dyn OutputInterface| match &input_helper {
                Some(helper) => {
                    self.read_with_paste_detection(input_stream, output, question, helper)
                }
                None => Self::read_path_input(input_stream, question),
            };

            if question.is_multiple() {
                return self.collect_files(output, question, &read, can_paste);
            }

            write_prompt(output)?;

            let files = read(output)?;

            for file in &files {
                assert_valid(file)?;
                self.display_file(output, file, true, "")?;
            }

            Ok(files)
        })();

        if can_paste {
            let disabled = output.write(Self::BPM_DISABLE);
            if let Some(helper) = input_helper.as_mut() {
                helper.finish();
            }
            disabled?;
        }

        files
    }

    /// `collectFiles($output, $question, $read, $canPaste)`: collects
    /// several files, keeping the question on a single line and a hint
    /// pinned below the growing list of files instead of repeating the
    /// prompt for every answer.
    pub fn collect_files(
        &self,
        output: &mut dyn OutputInterface,
        question: &Question,
        read: &dyn Fn(&mut dyn OutputInterface) -> Result<Vec<InputFile>>,
        can_paste: bool,
    ) -> Result<Vec<InputFile>> {
        let question_line = format!(
            " <info>{}</info>",
            OutputFormatter::escape_trailing_backslash(question.get_question())
        );
        // A "// ..." note, like SymfonyStyle::comment(), reads as a hint rather than a value.
        let hint = " // Hit Enter to finish";
        let mut files = Vec::new();
        let mut append = |output: &mut dyn OutputInterface, batch: Vec<InputFile>| -> Result<()> {
            for file in batch {
                assert_valid(&file)?;
                self.display_file(output, &file, false, " ")?;
                files.push(file);
            }
            Ok(())
        };

        // Redrawing the footer needs a decorated, echo-free (paste) terminal. Otherwise fall back
        // to a plain listing that neither repeats the question nor moves the cursor.
        if !can_paste || !output.is_decorated() {
            output.write_messages(&[&question_line, "", hint], true, OUTPUT_NORMAL)?;

            loop {
                let batch = read(output)?;
                if batch.is_empty() {
                    break;
                }
                append(output, batch)?;
            }

            return Ok(files);
        }

        output.writeln(&question_line)?;

        loop {
            // Transient footer, kept one blank line below the files collected so far.
            output.write_messages(&["", hint], true, OUTPUT_NORMAL)?;
            output.write(" > ")?;

            let batch = read(output)?;

            // Erase the footer (the prompt line, the hint line, and the blank line) before appending.
            Cursor::new(output, None)
                .clear_line()?
                .move_up(1)?
                .clear_line()?
                .move_up(1)?
                .clear_line()?
                .move_to_column(1)?;

            if batch.is_empty() {
                break;
            }

            append(output, batch)?;
        }

        Ok(files)
    }

    /// `displayFile($output, $file, $thumbnail, $prefix)`: a link to the
    /// file (with its MIME type and size when very verbose), and with
    /// `thumbnail` the image when the terminal shows images.
    #[expect(clippy::unused_self, reason = "upstream's instance method")]
    pub fn display_file(
        &self,
        output: &mut dyn OutputInterface,
        file: &InputFile,
        thumbnail: bool,
        prefix: &str,
    ) -> Result<()> {
        let path = sanitize_for_display(&file.get_real_path().unwrap_or_default());
        let filename = sanitize_for_display(file.get_filename());
        let link = format!(
            "<href=file://{}>{}</>",
            OutputFormatter::escape(&path),
            OutputFormatter::escape(&filename)
        );

        if output.is_very_verbose() {
            let mime_type = file.get_mime_type().unwrap_or_else(|| "unknown".to_owned());
            output.writeln(&format!(
                "{prefix}<info>{}</info> {link} (<comment>{}, {}</comment>)",
                '\u{1F4CE}',
                OutputFormatter::escape(&sanitize_for_display(mime_type.as_bytes())),
                file.get_human_readable_size()?
            ))?;
        } else {
            output.writeln(&format!("{prefix}<info>{}</info> {link}", '\u{1F4CE}'))?;
        }

        if thumbnail && Terminal::supports_image_protocol() && Self::is_displayable_image(file) {
            Self::display_thumbnail(output, file)?;
        }

        Ok(())
    }

    /// `readWithPasteDetection($inputStream, $output, $question,
    /// $inputHelper)`.
    pub fn read_with_paste_detection(
        &self,
        input_stream: &InputStream,
        _output: &mut dyn OutputInterface,
        question: &Question,
        input_helper: &TerminalInputHelper,
    ) -> Result<Vec<InputFile>> {
        let mut buffer: Vec<u8> = Vec::new();
        let mut in_paste = false;
        let mut paste_buffer: Vec<u8> = Vec::new();
        let mut scanned: usize = 0;

        loop {
            input_helper.wait_for_input();
            let chunk = input_stream.fread(8192)?;

            let Some(chunk) = chunk.filter(|c| !c.is_empty()) else {
                if buffer.is_empty() && paste_buffer.is_empty() {
                    return Err(ConsoleError::MissingInput("Aborted.".to_owned()));
                }
                break;
            };

            buffer.extend_from_slice(&chunk);

            if buffer.len() > Self::MAX_PASTE_BYTES {
                return Err(invalid_file(format!(
                    "Pasted input exceeds the maximum allowed size of {} bytes.",
                    Self::MAX_PASTE_BYTES
                )));
            }

            // Scan whole reads at once; appending byte by byte is quadratic for large pastes.
            if !in_paste {
                // Look back so a marker split across two reads is still matched.
                let paste_start = find(
                    &buffer,
                    Self::PASTE_START,
                    (scanned + 1).saturating_sub(Self::PASTE_START.len()),
                );
                let newline = scanned
                    + buffer[scanned..]
                        .iter()
                        .position(|&c| c == b'\r' || c == b'\n')
                        .unwrap_or(buffer.len() - scanned);
                let has_newline = newline < buffer.len();

                let paste_start = match paste_start {
                    Some(start) if !(has_newline && newline < start + Self::PASTE_START.len()) => {
                        start
                    }
                    _ => {
                        if has_newline {
                            buffer.truncate(newline);
                            break;
                        }

                        scanned = buffer.len();
                        continue;
                    }
                };

                in_paste = true;
                buffer.drain(paste_start..paste_start + Self::PASTE_START.len());
                scanned = paste_start;
            }

            let paste_end = find(
                &buffer,
                Self::PASTE_END,
                (scanned + 1).saturating_sub(Self::PASTE_END.len()),
            );

            if let Some(paste_end) = paste_end {
                paste_buffer = buffer[..paste_end].to_vec();
                buffer.truncate(paste_end + Self::PASTE_END.len());
                break;
            }

            scanned = buffer.len();
        }

        if !paste_buffer.is_empty() {
            if let Some(protocol) = &self.protocol
                && protocol.detect_pasted_image(&paste_buffer)
            {
                let decoded = protocol.decode(&paste_buffer);

                if decoded.data.is_empty() {
                    return Err(invalid_file("The pasted image could not be decoded."));
                }

                return Ok(vec![InputFile::from_data(
                    &decoded.data,
                    decoded.format.as_deref(),
                )?]);
            }

            let files = extract_paths(&paste_buffer, question)?;
            if !files.is_empty() {
                return Ok(files);
            }
        }

        let files = extract_paths(&buffer, question)?;
        // An empty answer ends the collection of a multiple question.
        if !files.is_empty() || question.is_multiple() {
            return Ok(files);
        }

        Err(ConsoleError::MissingInput(
            "No file input provided.".to_owned(),
        ))
    }

    /// `readPathInput($inputStream, $question)`: one line (`fgets()`).
    fn read_path_input(input_stream: &InputStream, question: &Question) -> Result<Vec<InputFile>> {
        let mut line = Vec::new();
        loop {
            match input_stream.fread(1)? {
                Some(byte) if !byte.is_empty() => {
                    line.extend_from_slice(&byte);
                    if byte == b"\n" {
                        break;
                    }
                }
                _ => break,
            }
        }

        if line.is_empty() {
            return Err(ConsoleError::MissingInput("Aborted.".to_owned()));
        }

        let files = extract_paths(&line, question)?;
        // An empty answer ends the collection of a multiple question.
        if !files.is_empty() || question.is_multiple() {
            return Ok(files);
        }

        Err(ConsoleError::MissingInput(
            "No file path provided.".to_owned(),
        ))
    }

    /// `detectProtocol()`.
    fn detect_protocol() -> Option<Box<dyn ImageProtocolInterface>> {
        if Terminal::supports_kitty_graphics() {
            return Some(Box::new(KittyGraphicsProtocol));
        }

        if Terminal::supports_iterm2_images() {
            return Some(Box::new(ITerm2Protocol));
        }

        None
    }

    /// `isDisplayableImage($file)`.
    fn is_displayable_image(file: &InputFile) -> bool {
        file.get_mime_type()
            .is_some_and(|mime_type| mime_type.starts_with("image/"))
    }

    /// `displayThumbnail($output, $file)`.
    fn display_thumbnail(output: &mut dyn OutputInterface, file: &InputFile) -> Result<()> {
        let Ok(contents) = file.get_contents() else {
            return Ok(());
        };

        let encoded = if Terminal::supports_kitty_graphics() {
            KittyGraphicsProtocol.encode(&contents, Some(16))
        } else {
            ITerm2Protocol.encode(&contents, Some(16))
        };

        output.write(&String::from_utf8_lossy(&encoded))?;
        output.writeln("")
    }
}

/// `assertValid($file)`.
fn assert_valid(file: &InputFile) -> Result<()> {
    if file.is_valid() {
        return Ok(());
    }
    Err(invalid_file(format!(
        "File \"{}\" is not valid or readable.",
        String::from_utf8_lossy(file.get_pathname())
    )))
}

/// `extractPaths($raw, $question)`: turns a raw answer into the files it
/// references: a single path for a regular question, or one file per
/// whitespace-separated path for a multiple question.
fn extract_paths(raw: &[u8], question: &Question) -> Result<Vec<InputFile>> {
    if !question.is_path_allowed() {
        return Ok(Vec::new());
    }

    if !question.is_multiple() {
        let path = string::trim(raw);

        return if path.is_empty() {
            Ok(Vec::new())
        } else {
            Ok(vec![InputFile::from_path(path)?])
        };
    }

    tokenize_paths(raw)
        .iter()
        .map(|path| InputFile::from_path(path))
        .collect()
}

/// `tokenizePaths($input)`: splits an answer into individual paths,
/// honoring shell-style quoting and escaping so a single drag&drop of
/// several files - which the terminal inserts as space-separated, quoted
/// or backslash-escaped paths - yields one entry per file.
///
/// Quotes and escapes are kept in the returned tokens;
/// `InputFile::from_path()` normalizes each.
fn tokenize_paths(input: &[u8]) -> Vec<Vec<u8>> {
    let mut tokens = Vec::new();
    let mut current: Option<Vec<u8>> = None;
    let mut quote = None;

    let mut chars = input.iter().copied();
    while let Some(char) = chars.next() {
        if quote.is_none() && matches!(char, b' ' | b'\t' | b'\n' | b'\r') {
            tokens.extend(current.take());
            continue;
        }

        let token = current.get_or_insert_default();
        token.push(char);
        if quote.is_some() {
            if quote == Some(char) {
                quote = None;
            }
        } else if char == b'\\' && !cfg!(windows) {
            token.extend(chars.next());
        } else if matches!(char, b'\'' | b'"') {
            quote = Some(char);
        }
    }

    tokens.extend(current);
    tokens
}

/// `sanitizeForDisplay()`: the text without terminal control bytes, so a
/// crafted file name cannot inject escape sequences
/// (`OutputFormatter::escape()` only neutralizes `<` and `>`).
fn sanitize_for_display(value: &[u8]) -> String {
    String::from_utf8_lossy(&strip_control_bytes(value)).into_owned()
}
