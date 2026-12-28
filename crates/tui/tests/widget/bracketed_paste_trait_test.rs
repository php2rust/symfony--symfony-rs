//! Upstream: symfony/tui Tests/Widget/BracketedPasteTraitTest.php

use php2rs_rustfony_tui::widget::BracketedPasteTrait;
use rstest::rstest;

/// `BracketedPasteHandler`: a class using the trait, its methods made
/// public.
#[derive(Default)]
struct BracketedPasteHandler {
    paste: BracketedPasteTrait,
}

impl BracketedPasteHandler {
    fn processBracketedPaste(&self, data: &mut Vec<u8>) -> Option<Vec<u8>> {
        self.paste.process_bracketed_paste(data)
    }

    fn isBufferingPaste(&self) -> bool {
        self.paste.is_buffering_paste()
    }
}

fn createHandler() -> BracketedPasteHandler {
    BracketedPasteHandler::default()
}

#[test]
fn testSingleChunkPaste() {
    let handler = createHandler();

    let mut data = b"\x1b[200~hello world\x1b[201~".to_vec();
    let result = handler.processBracketedPaste(&mut data);

    assert_eq!(Some(b"hello world".to_vec()), result);
    assert_eq!(b"", data.as_slice());
    assert!(!handler.isBufferingPaste());
}

#[test]
fn testMultiChunkPaste() {
    let handler = createHandler();

    // First chunk: start marker + partial content
    let mut data = b"\x1b[200~hello ".to_vec();
    let result = handler.processBracketedPaste(&mut data);
    assert_eq!(None, result);
    assert_eq!(b"", data.as_slice());
    assert!(handler.isBufferingPaste());

    // Second chunk: more content
    let mut data = b"world".to_vec();
    let result = handler.processBracketedPaste(&mut data);
    assert_eq!(None, result);
    assert_eq!(b"", data.as_slice());
    assert!(handler.isBufferingPaste());

    // Third chunk: end marker
    let mut data = b"!\x1b[201~".to_vec();
    let result = handler.processBracketedPaste(&mut data);
    assert_eq!(Some(b"hello world!".to_vec()), result);
    assert_eq!(b"", data.as_slice());
    assert!(!handler.isBufferingPaste());
}

#[test]
fn testDataAfterEndMarkerIsPreserved() {
    let handler = createHandler();

    let mut data = b"\x1b[200~pasted\x1b[201~extra input".to_vec();
    let result = handler.processBracketedPaste(&mut data);

    assert_eq!(Some(b"pasted".to_vec()), result);
    assert_eq!(b"extra input", data.as_slice());
}

#[test]
fn testDataBeforeStartMarkerIsPreserved() {
    let handler = createHandler();

    let mut data = b"AAA\x1b[200~pasted\x1b[201~BBB".to_vec();
    let result = handler.processBracketedPaste(&mut data);

    assert_eq!(Some(b"pasted".to_vec()), result);
    assert_eq!(b"AAABBB", data.as_slice());
    assert!(!handler.isBufferingPaste());
}

#[test]
fn testDataBeforeStartMarkerWithoutEndIsPreservedAsPrefix() {
    let handler = createHandler();

    let mut data = b"AAA\x1b[200~partial".to_vec();
    let result = handler.processBracketedPaste(&mut data);

    assert_eq!(None, result);
    assert_eq!(b"AAA", data.as_slice());
    assert!(handler.isBufferingPaste());

    let mut data = b"rest\x1b[201~".to_vec();
    let result = handler.processBracketedPaste(&mut data);
    assert_eq!(Some(b"partialrest".to_vec()), result);
    assert_eq!(b"", data.as_slice());
}

#[test]
fn testNoPasteMarkers() {
    let handler = createHandler();

    let mut data = b"regular input".to_vec();
    let result = handler.processBracketedPaste(&mut data);

    assert_eq!(None, result);
    assert_eq!(b"regular input", data.as_slice());
    assert!(!handler.isBufferingPaste());
}

#[test]
fn testEmptyPaste() {
    let handler = createHandler();

    let mut data = b"\x1b[200~\x1b[201~".to_vec();
    let result = handler.processBracketedPaste(&mut data);

    assert_eq!(Some(b"".to_vec()), result);
    assert_eq!(b"", data.as_slice());
    assert!(!handler.isBufferingPaste());
}

#[test]
fn testPasteWithNewlines() {
    let handler = createHandler();

    let mut data = b"\x1b[200~line1\nline2\nline3\x1b[201~".to_vec();
    let result = handler.processBracketedPaste(&mut data);

    assert_eq!(Some(b"line1\nline2\nline3".to_vec()), result);
    assert_eq!(b"", data.as_slice());
}

#[test]
fn testBufferingClearsDataWhileInPaste() {
    let handler = createHandler();

    // Start paste
    let mut data = b"\x1b[200~partial".to_vec();
    let result = handler.processBracketedPaste(&mut data);
    assert_eq!(None, result);
    assert_eq!(b"", data.as_slice());

    // Still buffering - data should be emptied
    let mut data = b" more content".to_vec();
    let result = handler.processBracketedPaste(&mut data);
    assert_eq!(None, result);
    assert_eq!(b"", data.as_slice());

    // End paste
    let mut data = b" end\x1b[201~".to_vec();
    let result = handler.processBracketedPaste(&mut data);
    assert_eq!(Some(b"partial more content end".to_vec()), result);
}

#[test]
fn testConsecutivePastes() {
    let handler = createHandler();

    // First paste
    let mut data = b"\x1b[200~first\x1b[201~".to_vec();
    let result = handler.processBracketedPaste(&mut data);
    assert_eq!(Some(b"first".to_vec()), result);

    // Second paste
    let mut data = b"\x1b[200~second\x1b[201~".to_vec();
    let result = handler.processBracketedPaste(&mut data);
    assert_eq!(Some(b"second".to_vec()), result);
}

#[test]
fn testUnterminatedPasteAbortsAtCap() {
    let handler = createHandler();

    let mut data = b"\x1b[200~".to_vec();
    handler.processBracketedPaste(&mut data);
    assert!(handler.isBufferingPaste());

    let mut data = vec![b'A'; 17 * 1024 * 1024];
    let result = handler.processBracketedPaste(&mut data);

    assert_eq!(Some(b"[paste exceeded 16 MiB limit]".to_vec()), result);
    assert_eq!(b"", data.as_slice());
    assert!(
        handler.isBufferingPaste(),
        "The paste stays open until the end marker"
    );

    // The terminal is still sending the paste, so what follows is pasted
    // content and not typing.
    let mut data = b"plain".to_vec();
    let result = handler.processBracketedPaste(&mut data);
    assert_eq!(None, result);
    assert_eq!(b"", data.as_slice());

    let mut data = b"more\x1b[201~after".to_vec();
    let result = handler.processBracketedPaste(&mut data);
    assert_eq!(None, result, "The dropped content is not returned");
    assert_eq!(b"after", data.as_slice());
    assert!(!handler.isBufferingPaste());

    let mut data = b"\x1b[200~next\x1b[201~".to_vec();
    let result = handler.processBracketedPaste(&mut data);
    assert_eq!(
        Some(b"next".to_vec()),
        result,
        "The next paste is delivered"
    );
}

#[test]
fn testPartialPasteEndMarkerIsKeptAsContent() {
    let handler = createHandler();

    let mut data = b"\x1b[200~AA\x1b[2".to_vec();
    assert_eq!(None, handler.processBracketedPaste(&mut data));

    let mut data = b"XX\x1b[201~".to_vec();
    assert_eq!(
        Some(b"AA\x1b[2XX".to_vec()),
        handler.processBracketedPaste(&mut data)
    );
}

/// `provideSplitPasteEndMarkers()`: the end marker split after 1 to 5
/// bytes.
#[rstest]
#[case::split_after_1_byte_s(b"\x1b", b"[201~")]
#[case::split_after_2_byte_s(b"\x1b[", b"201~")]
#[case::split_after_3_byte_s(b"\x1b[2", b"01~")]
#[case::split_after_4_byte_s(b"\x1b[20", b"1~")]
#[case::split_after_5_byte_s(b"\x1b[201", b"~")]
fn testOverflowedPasteEndMarkerCanBeSplitAcrossChunks(#[case] first: &[u8], #[case] second: &[u8]) {
    let handler = createHandler();

    let mut data = b"\x1b[200~".to_vec();
    handler.processBracketedPaste(&mut data);

    let mut data = vec![b'A'; 17 * 1024 * 1024];
    assert_eq!(
        Some(b"[paste exceeded 16 MiB limit]".to_vec()),
        handler.processBracketedPaste(&mut data)
    );

    let mut data = [b"tail".as_slice(), first].concat();
    assert_eq!(None, handler.processBracketedPaste(&mut data));
    assert_eq!(b"", data.as_slice());

    let mut data = [second, b"after".as_slice()].concat();
    assert_eq!(None, handler.processBracketedPaste(&mut data));
    assert_eq!(b"after", data.as_slice());
    assert!(!handler.isBufferingPaste());
}
