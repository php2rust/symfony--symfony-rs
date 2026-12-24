//! Port of Symfony\Component\Console\Tests\Helper\FileInputHelperTest.php.
//!
//! Upstream calls the private `readWithPasteDetection()` and reads the
//! private constants through reflection; they are public here.
//!
//! Upstream: symfony/console Tests/Helper/FileInputHelperTest.php

#![expect(clippy::expect_used, reason = "a failed setup step is a test failure")]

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
    let input_helper = TerminalInputHelper::new(stream, false).expect("TerminalInputHelper");
    let mut helper = FileInputHelper::new();
    if let Some(protocol) = protocol {
        helper = helper.with_protocol(protocol);
    }
    helper.read_with_paste_detection(
        stream,
        &mut BufferedOutput::new(None, false, None),
        &Question::file("?", true, true).expect("FileQuestion"),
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
        .display_file(&mut output, &file)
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
