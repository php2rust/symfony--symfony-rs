//! Port of Symfony\Component\Console\Tests\Helper\FileInputHelperTest.php.
//!
//! Upstream calls the private `readWithPasteDetection()` and
//! `collectFiles()`, and reads the
//! private constants through reflection; they are public here.
//!
//! Upstream: symfony/console Tests/Helper/FileInputHelperTest.php

#![expect(clippy::expect_used, reason = "a failed setup step is a test failure")]

use std::cell::RefCell;
use std::collections::VecDeque;

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::stream;
use php2rs_rustfony_console::exception::{ConsoleError, Result};
use php2rs_rustfony_console::helper::file_input_helper::FileInputHelper;
use php2rs_rustfony_console::helper::terminal_input_helper::TerminalInputHelper;
use php2rs_rustfony_console::input::file::input_file::{INVALID_FILE_EXCEPTION_CLASS, InputFile};
use php2rs_rustfony_console::input::input_stream::InputStream;
use php2rs_rustfony_console::output::output::{BufferedOutput, VERBOSITY_NORMAL};
use php2rs_rustfony_console::question::question::Question;
use php2rs_rustfony_console::terminal::image::image_protocol_interface::ImageProtocolInterface;
use php2rs_rustfony_console::terminal::image::kitty_graphics_protocol::KittyGraphicsProtocol;
use symfony_filesystem::php as fs;

/// `tearDown()`: the files a test made, removed afterwards.
#[derive(Default)]
struct TempFiles(Vec<Vec<u8>>);

impl TempFiles {
    /// `createTempFile()`.
    fn create_temp_file(&mut self) -> String {
        let path = format!(
            "{}/sf_console_{}.txt",
            String::from_utf8_lossy(&fs::sys_get_temp_dir()),
            random_hex()
        );
        std::fs::write(&path, "x").expect("file_put_contents");
        self.0.push(path.clone().into_bytes());
        path
    }

    /// `@file_put_contents($path, 'x')` of a path with any bytes: false
    /// on Windows, where the test is skipped as upstream's is, when the
    /// file system does not allow the name.
    fn put(&mut self, path: Vec<u8>) -> bool {
        let written = fs::file_put_contents(&path, b"x").value.is_some();
        assert!(written || cfg!(windows), "file_put_contents");
        if !written {
            eprintln!("skipped: Filesystem does not allow these characters in filenames.");
            return false;
        }
        self.0.push(path);
        true
    }
}

impl Drop for TempFiles {
    fn drop(&mut self) {
        for file in &self.0 {
            fs::unlink(file);
        }
    }
}

/// `bin2hex(random_bytes(4))`.
fn random_hex() -> String {
    let mut random = [0u8; 4];
    getrandom::fill(&mut random).expect("random bytes");
    format!("{:08x}", u32::from_be_bytes(random))
}

/// `sys_get_temp_dir().DIRECTORY_SEPARATOR.$name`.
fn temp_path(name: &[u8]) -> Vec<u8> {
    let mut path = fs::sys_get_temp_dir();
    path.push(b'/');
    path.extend_from_slice(name);
    path
}

/// `streamOf($contents)`: a `php://memory` stream holding the bytes.
fn stream_of(contents: &[u8]) -> InputStream {
    let stream = stream::fopen(b"php://memory", b"r+")
        .ok()
        .flatten()
        .expect("php://memory");
    stream::fwrite(&stream, contents).expect("fwrite");
    stream::rewind(&stream).expect("rewind");
    InputStream::Resource(stream)
}

/// `readWithPasteDetection($stream, $protocol)`.
fn read_with_paste_detection(
    stream: &InputStream,
    protocol: Option<Box<dyn ImageProtocolInterface>>,
) -> Result<InputFile> {
    read_all_with_paste_detection(stream, protocol, false)
        .map(|files| files.into_iter().next().expect("one file"))
}

/// `readAllWithPasteDetection($stream, $protocol, $multiple)`.
fn read_all_with_paste_detection(
    stream: &InputStream,
    protocol: Option<Box<dyn ImageProtocolInterface>>,
    multiple: bool,
) -> Result<Vec<InputFile>> {
    let input_helper = TerminalInputHelper::new(stream, false).expect("TerminalInputHelper");
    let mut helper = FileInputHelper::new();
    if let Some(protocol) = protocol {
        helper = helper.with_protocol(protocol);
    }
    helper.read_with_paste_detection(
        stream,
        &mut BufferedOutput::new(None, false, None),
        &Question::file("?", true, true)
            .expect("FileQuestion")
            .with_multiple(multiple),
        &input_helper,
    )
}

fn pathname(file: &Result<InputFile>) -> String {
    String::from_utf8_lossy(file.as_ref().expect("an InputFile").get_pathname()).into_owned()
}

fn bytes(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// `displayFile()` into a decorated `BufferedOutput`.
fn display(path: &[u8]) -> String {
    let file = InputFile::new(path.to_vec(), false, None);
    let mut output = BufferedOutput::new(Some(VERBOSITY_NORMAL), true, None);

    FileInputHelper::new()
        .display_file(&mut output, &file, true, "")
        .expect("displayFile");

    output.fetch()
}

#[test]
fn testDisplayFileEscapesFormatterMetaCharactersInPath() {
    let mut files = TempFiles::default();
    let name = format!("sf_console_<error>bad<error>_{}.txt", random_hex());
    let path = temp_path(name.as_bytes());
    if !files.put(path.clone()) {
        return;
    }

    let display = display(&path);

    assert!(display.contains("<error>bad<error>"));
    assert!(!display.contains("\x1b[37;41m"));
    assert!(!display.contains("\x1b[39;49m"));
}

#[test]
fn testReadWithPasteDetectionReturnsPathFromLineInput() {
    let mut files = TempFiles::default();
    let path = files.create_temp_file();

    let file = read_with_paste_detection(&stream_of(format!("{path}\n").as_bytes()), None);

    assert_eq!(path, pathname(&file));
}

#[test]
fn testReadWithPasteDetectionReturnsPathWhenInputEndsWithoutNewline() {
    let mut files = TempFiles::default();
    let path = files.create_temp_file();

    let file = read_with_paste_detection(&stream_of(path.as_bytes()), None);

    assert_eq!(path, pathname(&file));
}

#[test]
fn testReadWithPasteDetectionStopsAtNewlineBeforePasteStart() {
    let mut files = TempFiles::default();
    let path = files.create_temp_file();

    // A newline ends the line even when a paste-start marker appears later in the stream.
    let input = bytes(&[
        path.as_bytes(),
        b"\n",
        FileInputHelper::PASTE_START,
        b"ignored",
        FileInputHelper::PASTE_END,
    ]);

    assert_eq!(
        path,
        pathname(&read_with_paste_detection(&stream_of(&input), None))
    );
}

#[test]
fn testReadWithPasteDetectionReassemblesPasteSpanningMultipleReadChunks() {
    let mut files = TempFiles::default();
    let start = FileInputHelper::PASTE_START;
    let path = files.create_temp_file();

    // Pad so the path straddles the 8192-byte read boundary: part lands in the first
    // fread() call, the rest in the second.
    let input = bytes(&[
        start,
        &vec![b' '; 8192 - start.len() - 5],
        path.as_bytes(),
        FileInputHelper::PASTE_END,
    ]);

    assert_eq!(
        path,
        pathname(&read_with_paste_detection(&stream_of(&input), None))
    );
}

#[test]
fn testReadWithPasteDetectionMatchesPasteStartSplitAcrossReadChunks() {
    let mut files = TempFiles::default();
    let start = FileInputHelper::PASTE_START;
    let path = files.create_temp_file();

    // Worst case for the boundary look-back: only PASTE_START's last byte lands in the second read.
    let input = bytes(&[
        &vec![b' '; 8192 - (start.len() - 1)],
        start,
        path.as_bytes(),
        FileInputHelper::PASTE_END,
    ]);

    assert_eq!(
        path,
        pathname(&read_with_paste_detection(&stream_of(&input), None))
    );
}

#[test]
fn testReadWithPasteDetectionMatchesPasteEndSplitAcrossReadChunks() {
    let mut files = TempFiles::default();
    let start = FileInputHelper::PASTE_START;
    let end = FileInputHelper::PASTE_END;
    let path = files.create_temp_file();

    // Worst case for the boundary look-back: only PASTE_END's last byte lands in the second read.
    let input = bytes(&[
        start,
        &vec![b' '; 8192 - (end.len() - 1) - start.len() - path.len()],
        path.as_bytes(),
        end,
    ]);

    assert_eq!(
        path,
        pathname(&read_with_paste_detection(&stream_of(&input), None))
    );
}

#[test]
fn testDisplayFileStripsTerminalControlCharactersFromName() {
    let mut files = TempFiles::default();
    let marker = random_hex();
    // ESC + OSC "set window title" + BEL smuggled into the file name
    let name = format!("sf_console_{marker}_\x1b]0;HIJACK\x07.txt");
    let path = temp_path(name.as_bytes());
    if !files.put(path.clone()) {
        return;
    }

    let display = display(&path);

    // The injected escape sequence must not survive into terminal output...
    assert!(!display.contains("\x1b]0;"));
    assert!(!display.contains('\x07'));
    // ...while the printable remainder of the name is still shown.
    assert!(display.contains("HIJACK"));
    assert!(display.contains(&marker));
}

#[test]
fn testDisplayFileStripsControlCharactersReassembledAfterAFirstPass() {
    let mut files = TempFiles::default();
    let marker = random_hex();
    // Removing the ESC splices "\xc2" and "\x9b" into "\xc2\x9b", the UTF-8
    // encoding of U+009B (CSI), which a single stripping pass would leave behind.
    let name = bytes(&[b"sf_console_", marker.as_bytes(), b"_\xc2\x1b\x9b.txt"]);
    let path = temp_path(&name);
    if !files.put(path.clone()) {
        return;
    }

    let display = display(&path);

    // A single stripping pass would leave the spliced "\xc2\x9b" (U+009B) behind;
    // the loop must remove it. (The legitimate OSC 8 link the formatter emits does
    // contain ESC, so a bare "\x1b" assertion would be wrong here.)
    assert!(!display.contains('\u{9b}'));
    assert!(display.contains(&marker));
}

#[test]
fn testInvalidFileExceptionStripsControlCharactersFromThePath() {
    // fromPath() embeds the missing path verbatim into the exception message,
    // which the console error output renders to the terminal.
    let path = b"/does/not/exist_\x1b]0;HIJACK\x07_\xc2\x1b\x9b";

    let error = InputFile::from_path(path).expect_err("an InvalidFileException");

    assert_eq!(INVALID_FILE_EXCEPTION_CLASS, error.class());
    assert!(!error.message().contains('\x1b'));
    assert!(!error.message().contains('\x07'));
    assert!(!error.message().contains('\u{9b}'));
    assert!(error.message().contains("HIJACK"));
}

/// `invokeCollectFiles()` with a `$read` that gives each batch in turn:
/// the paths of the files, and the display. A terminal has a decorated
/// output and accepts pasted files.
fn collect_files(terminal: bool, batches: Vec<Vec<InputFile>>) -> (Vec<String>, String) {
    let mut output = BufferedOutput::new(Some(VERBOSITY_NORMAL), terminal, None);
    let batches = RefCell::new(VecDeque::from(batches));
    let question = Question::file("Provide files:", true, true)
        .expect("FileQuestion")
        .with_multiple(true);

    let files = FileInputHelper::new()
        .collect_files(
            &mut output,
            &question,
            &|_| Ok(batches.borrow_mut().pop_front().unwrap_or_default()),
            terminal,
        )
        .expect("collectFiles");

    (pathnames(&files), output.fetch())
}

fn pathnames(files: &[InputFile]) -> Vec<String> {
    files
        .iter()
        .map(|file| String::from_utf8_lossy(file.get_pathname()).into_owned())
        .collect()
}

fn from_path(path: &str) -> InputFile {
    InputFile::from_path(path.as_bytes()).expect("an InputFile")
}

fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or_default()
}

#[test]
fn testCollectFilesRedrawsTheFooterInPasteMode() {
    let mut files = TempFiles::default();
    let a = files.create_temp_file();
    let b = files.create_temp_file();

    // One answer with two files, then an empty answer to finish.
    let batches = vec![vec![from_path(&a), from_path(&b)], Vec::new()];
    let (files, display) = collect_files(true, batches);

    assert_eq!(vec![a.clone(), b.clone()], files);

    // The question is printed once, not repeated per answer.
    assert_eq!(1, display.matches("Provide files:").count());
    // The hint is pinned below and the cursor is moved up to redraw it (footer erase).
    assert!(display.contains("// Hit Enter to finish"), "{display}");
    assert!(display.contains("\x1b[1A"), "{display}");
    assert!(display.contains(basename(&a)), "{display}");
    assert!(display.contains(basename(&b)), "{display}");
}

#[test]
fn testCollectFilesListsFilesWithoutCursorControlWhenNotDecorated() {
    let mut files = TempFiles::default();
    let a = files.create_temp_file();

    let batches = vec![vec![from_path(&a)], Vec::new()];
    let (files, display) = collect_files(false, batches);

    assert_eq!(1, files.len());

    assert_eq!(1, display.matches("Provide files:").count());
    assert!(display.contains("// Hit Enter to finish"), "{display}");
    assert!(!display.contains("\x1b["), "{display}");
}

/// `readAllWithPasteDetection($this->streamOf($input), null, true)`: the
/// paths.
fn read_all(input: &[u8]) -> Vec<String> {
    pathnames(
        &read_all_with_paste_detection(&stream_of(input), None, true).expect("the input files"),
    )
}

#[test]
fn testReadWithPasteDetectionReturnsSeveralPathsFromASinglePaste() {
    let mut files = TempFiles::default();
    let a = files.create_temp_file();
    let b = files.create_temp_file();

    // Dropping several files at once inserts them as space-separated, quoted paths.
    let input = bytes(&[
        FileInputHelper::PASTE_START,
        format!("'{a}' '{b}'").as_bytes(),
        FileInputHelper::PASTE_END,
    ]);

    assert_eq!(vec![a, b], read_all(&input));
}

#[test]
fn testReadWithPasteDetectionReturnsSeveralPathsFromALine() {
    let mut files = TempFiles::default();
    let a = files.create_temp_file();
    let b = files.create_temp_file();

    let input = format!("{a} {b}\n");

    assert_eq!(vec![a, b], read_all(input.as_bytes()));
}

#[cfg(not(windows))]
#[test]
fn testReadWithPasteDetectionKeepsQuotedAndEscapedSpacesWithinEachPath() {
    let mut files = TempFiles::default();
    let a = temp_path(format!("sf console {}.txt", random_hex()).as_bytes());
    assert!(files.put(a.clone()));
    let a = String::from_utf8(a).expect("UTF-8");
    let b = files.create_temp_file();

    // First path backslash-escaped, second path quoted.
    let input = format!("{} '{b}'\n", a.replace(' ', "\\ "));

    assert_eq!(vec![a, b], read_all(input.as_bytes()));
}

#[test]
fn testReadWithPasteDetectionReturnsNoFileForAnEmptyMultipleAnswer() {
    // An empty answer ends the collection of a multiple question instead of aborting.
    assert_eq!(Vec::<String>::new(), read_all(b"\n"));
}

#[test]
fn testReadWithPasteDetectionRejectsAnUndecodablePastedImage() {
    let truncated = bytes(&[
        b"\x1b_Ga=T,f=100,m=1;",
        php_value::base64::encode(b"chunk one").as_bytes(),
        b"\x1b\\",
    ]);
    let input = bytes(&[
        FileInputHelper::PASTE_START,
        &truncated,
        FileInputHelper::PASTE_END,
    ]);

    let error =
        read_with_paste_detection(&stream_of(&input), Some(Box::new(KittyGraphicsProtocol)))
            .expect_err("an InvalidFileException");

    assert_eq!(INVALID_FILE_EXCEPTION_CLASS, error.class());
    assert!(
        error
            .message()
            .contains("The pasted image could not be decoded.")
    );
}

#[test]
fn testReadWithPasteDetectionAbortsBeyondMaxBytes() {
    let cap = FileInputHelper::MAX_PASTE_BYTES;

    let error = read_with_paste_detection(&stream_of(&vec![b'A'; cap + 1]), None)
        .expect_err("an InvalidFileException");

    assert_eq!(INVALID_FILE_EXCEPTION_CLASS, error.class());
    assert!(
        error
            .message()
            .contains("Pasted input exceeds the maximum allowed size")
    );
}

#[test]
fn testReadWithPasteDetectionAbortsOnEmptyInput() {
    let error = read_with_paste_detection(&stream_of(b""), None).expect_err("an exception");

    assert_eq!(ConsoleError::MissingInput("Aborted.".to_owned()), error);
}

#[test]
fn testReadWithPasteDetectionRejectsEmptyLine() {
    let error = read_with_paste_detection(&stream_of(b"\n"), None).expect_err("an exception");

    assert_eq!(
        ConsoleError::MissingInput("No file input provided.".to_owned()),
        error
    );
}

#[test]
fn testReadWithPasteDetectionIgnoresInputTypedAfterAnEmptyPaste() {
    let mut files = TempFiles::default();
    let path = files.create_temp_file();
    let input = bytes(&[
        FileInputHelper::PASTE_START,
        FileInputHelper::PASTE_END,
        path.as_bytes(),
        b"\n",
    ]);

    let error =
        read_with_paste_detection(&stream_of(&input), None).expect_err("an InvalidFileException");

    assert_eq!(INVALID_FILE_EXCEPTION_CLASS, error.class());
    assert!(!error.message().contains(&path));
}
