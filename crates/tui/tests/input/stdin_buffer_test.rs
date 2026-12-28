//! Upstream: symfony/tui Tests/Input/StdinBufferTest.php
#![expect(
    clippy::disallowed_types,
    reason = "the callbacks and the test share what they received, as PHP's `use (&$sequences)`"
)]

use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;

use php2rs_rustfony_tui::event::{EventDispatcher, PasteCompletedEvent, PasteStartedEvent};
use php2rs_rustfony_tui::input::StdinBuffer;
use rstest::rstest;

/// What a callback received, in order.
type Received = Rc<RefCell<Vec<Vec<u8>>>>;

/// `$buffer->onData(static function (string $data) use (&$sequences) { $sequences[] = $data; })`.
fn on_data(buffer: &mut StdinBuffer) -> Received {
    let received = Received::default();
    let sink = Rc::clone(&received);
    buffer.on_data(move |data| sink.borrow_mut().push(data.to_vec()));
    received
}

/// The same for `onPaste()`.
fn on_paste(buffer: &mut StdinBuffer) -> Received {
    let received = Received::default();
    let sink = Rc::clone(&received);
    buffer.on_paste(move |data| sink.borrow_mut().push(data.to_vec()));
    received
}

/// `bin2hex()` of each.
fn hex(received: &Received) -> Vec<String> {
    received
        .borrow()
        .iter()
        .map(|data| {
            data.iter().fold(String::new(), |mut out, b| {
                let _ = write!(out, "{b:02x}");
                out
            })
        })
        .collect()
}

/// A list of byte strings of any lengths, as `&[&[u8]]`.
macro_rules! seq {
    ($($bytes:expr),* $(,)?) => {
        &[$(&$bytes[..]),*]
    };
}

fn bytes(list: &[&[u8]]) -> Vec<Vec<u8>> {
    list.iter().map(|b| b.to_vec()).collect()
}

#[rstest]
#[case::single_escape(b"\x1b", &[])] // Incomplete, waiting for more
#[case::double_escape(b"\x1b\x1b", &[])] // Need to wait for third char to decide
#[case::escape_then_down_arrow(b"\x1b\x1b[B", &["1b", "1b5b42"])]
#[case::escape_then_up_arrow(b"\x1b\x1b[A", &["1b", "1b5b41"])]
#[case::escape_then_ss3_sequence(b"\x1b\x1bOP", &["1b", "1b4f50"])]
#[case::down_arrow(b"\x1b[B", &["1b5b42"])]
#[case::up_arrow(b"\x1b[A", &["1b5b41"])]
#[case::multiple_arrows(b"\x1b[A\x1b[B\x1b[C", &["1b5b41", "1b5b42", "1b5b43"])]
#[case::escape_then_multiple_arrows(b"\x1b\x1b[A\x1b[B", &["1b", "1b5b41", "1b5b42"])]
#[case::plain_text(b"hello", &["68", "65", "6c", "6c", "6f"])]
#[case::enter_key(b"\r", &["0d"])]
#[case::alt_a(b"\x1ba", &["1b61"])]
#[case::ss3_f1(b"\x1bOP", &["1b4f50"])]
#[case::csi_with_params(b"\x1b[1;5A", &["1b5b313b3541"])]
#[case::linux_console_f1(b"\x1b[[A", &["1b5b5b41"])]
#[case::linux_console_f5_then_a_letter(b"\x1b[[Ea", &["1b5b5b45", "61"])]
#[case::page_up_after_esc_bracket_bracket(b"\x1b[[5~", &["1b5b5b357e"])]
#[case::incomplete_linux_console_sequence(b"\x1b[[", &[])]
#[case::double_escape_then_letter(b"\x1b\x1ba", &["1b1b", "61"])] // Double-escape then 'a'
// First two ESC are double-escape, then ESC+arrow
#[case::triple_escape_then_arrow(b"\x1b\x1b\x1b[A", &["1b1b", "1b5b41"])]
#[case::alt_backspace_del(b"\x1b\x7f", &["1b7f"])]
#[case::alt_backspace_bs(b"\x1b\x08", &["1b08"])]
#[case::alt_space(b"\x1b\x20", &["1b20"])]
#[case::alt_enter(b"\x1b\r", &["1b0d"])]
#[case::ctrl_alt_closing_bracket(b"\x1b\x1d", &["1b1d"])]
#[case::ctrl_alt_backslash(b"\x1b\x1c", &["1b1c"])]
#[case::ctrl_alt_minus(b"\x1b\x1f", &["1b1f"])]
fn testProcess(#[case] input: &[u8], #[case] expected_sequences: &[&str]) {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);

    buffer.process(input);

    assert_eq!(expected_sequences, hex(&sequences));
}

#[rstest]
#[case::high_byte_alt_backspace_0xff(b"\xFF", &["1b7f"])] // Converted to ESC + DEL
#[case::high_byte_alt_d_0xe4(b"\xE4", &["1b64"])] // Converted to ESC + d
#[case::high_byte_alt_space_0xa0(b"\xA0", &["1b20"])] // Converted to ESC + space
#[case::multi_byte_utf_8_not_converted(b"\xC3\xA9", &["c3a9"])] // é preserved as-is
fn testHighByteMetaConversion(#[case] input: &[u8], #[case] expected_sequences: &[&str]) {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);

    buffer.process(input);

    assert_eq!(expected_sequences, hex(&sequences));
}

#[test]
fn testBracketedPaste() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);
    let pasted = on_paste(&mut buffer);

    buffer.process(b"\x1b[200~Hello World\x1b[201~");

    assert!(sequences.borrow().is_empty());
    assert_eq!(
        Some(b"Hello World".to_vec()),
        pasted.borrow().last().cloned()
    );
}

#[test]
fn testIncrementalInput() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);

    // Send escape alone
    buffer.process(b"\x1b");
    assert!(hex(&sequences).is_empty(), "Escape alone should wait");

    // Now send the rest of the arrow sequence
    buffer.process(b"[A");
    assert_eq!(["1b5b41"], hex(&sequences)[..]);
}

#[test]
fn testEscapeThenArrowIncremental() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);

    // Send escape alone - should wait
    buffer.process(b"\x1b");
    assert!(hex(&sequences).is_empty(), "Single escape should wait");

    // Send the CSI sequence - now we have ESC + ESC[B
    buffer.process(b"\x1b[B");

    // The buffer should see \x1b\x1b[B and parse as ESC then Down
    assert_eq!(["1b", "1b5b42"], hex(&sequences)[..]);
}

#[test]
fn testFlushEmitsStandaloneEscape() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);

    buffer.process(b"\x1b");
    assert_eq!(hex(&sequences), Vec::<String>::new());

    buffer.flush();
    assert_eq!(["1b"], hex(&sequences)[..]);
    assert_eq!(b"", buffer.get_buffer());
}

#[test]
fn testFlushDoesNothingWithoutPendingEscape() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);

    buffer.process(b"a");
    buffer.flush();

    assert_eq!(bytes(&[b"a"]), *sequences.borrow());
}

#[rstest]
#[case::alt_closing_bracket(b"\x1b]")]
#[case::alt_shift_p(b"\x1bP")]
#[case::alt_underscore(b"\x1b_")]
fn testFlushPendingEmitsAnUnterminatedSequenceIntroducerAsAnAltKey(#[case] alt_key: &[u8]) {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);

    // Legacy Alt+], Alt+Shift+P and Alt+_ open an OSC, DCS or APC sequence that no terminator will ever close
    buffer.process(alt_key);
    buffer.process(b"abc\x03");

    assert!(sequences.borrow().is_empty());

    buffer.flush_pending();

    assert_eq!(
        bytes(&[alt_key, b"a", b"b", b"c", b"\x03"]),
        *sequences.borrow()
    );
    assert_eq!(b"", buffer.get_buffer());
}

#[test]
fn testFlushPendingEmitsEveryUnterminatedSequenceIntroducer() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);

    buffer.process(b"\x1b]a\x1b_b");
    buffer.flush_pending();

    assert_eq!(
        bytes(&[b"\x1b]", b"a", b"\x1b_", b"b"]),
        *sequences.borrow()
    );
    assert_eq!(b"", buffer.get_buffer());
}

#[rstest]
#[case::ctrl_up(b"\x1b[1;5", b"A", seq![b"\x1b[1;5A"], seq![])]
#[case::delete(b"\x1b[3", b"~", seq![b"\x1b[3~"], seq![])]
#[case::kitty_key_release(b"\x1b[104;1:3", b"ua", seq![b"\x1b[104;1:3u", b"a"], seq![])]
#[case::start_of_a_paste(b"\x1b[200", b"~one\rtwo\x1b[201~", seq![], seq![b"one\rtwo"])]
#[case::abandoned_then_enter(b"\x1b[1;5", b"\r", seq![b"\r"], seq![])]
#[case::abandoned_then_another_sequence(b"\x1b[1;5", b"\x1b[A", seq![b"\x1b[A"], seq![])]
#[case::abandoned_then_a_paste(b"\x1b[1;5", b"\x1b[200~one\x1b[201~", seq![], seq![b"one"])]
fn testFlushPendingWaitsForTheRestOfACsiSequence(
    #[case] first: &[u8],
    #[case] second: &[u8],
    #[case] expected_sequences: &[&[u8]],
    #[case] expected_pastes: &[&[u8]],
) {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);
    let pastes = on_paste(&mut buffer);

    buffer.process(first);
    buffer.flush_pending();

    assert!(
        sequences.borrow().is_empty(),
        "The start of the sequence is not typed as text"
    );

    buffer.process(second);

    assert_eq!(bytes(expected_sequences), *sequences.borrow());
    assert_eq!(bytes(expected_pastes), *pastes.borrow());
    assert_eq!(b"", buffer.get_buffer());
}

#[test]
fn testTheShiftedKeysOfRxvtAreCompleteSequences() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);

    buffer.process(b"\x1b[3$\x1b[3$");
    buffer.process(b"\x1b[23$");

    assert_eq!(
        bytes(&[b"\x1b[3$", b"\x1b[3$", b"\x1b[23$"]),
        *sequences.borrow()
    );
    assert_eq!(b"", buffer.get_buffer());
}

#[test]
fn testDropPendingForgetsTheStartOfASequence() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);

    buffer.process(b"\x1b[1;5");
    buffer.flush_pending();
    buffer.drop_pending();
    buffer.process(b"42 a");

    assert_eq!(bytes(&[b"4", b"2", b" ", b"a"]), *sequences.borrow());
}

#[test]
fn testDropPendingKeepsAnOpenPaste() {
    let mut buffer = StdinBuffer::new();
    let pastes = on_paste(&mut buffer);

    buffer.process(b"\x1b[200~AA\x1b[20");
    buffer.drop_pending();
    buffer.process(b"1~");

    assert_eq!(bytes(&[b"AA"]), *pastes.borrow());
}

#[test]
fn testFlushPendingEmitsAltOpeningBracket() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);

    buffer.process(b"\x1b[");
    buffer.flush_pending();
    buffer.process(b"1");

    assert_eq!(bytes(&[b"\x1b[", b"1"]), *sequences.borrow());
}

#[test]
fn testFlushPendingDoesNothingWithoutPendingEscape() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);

    buffer.process(b"a\xc3");
    buffer.flush_pending();

    assert_eq!(bytes(&[b"a"]), *sequences.borrow());
    assert_eq!(b"\xc3", buffer.get_buffer());
}

#[test]
fn testFlushPendingKeepsAnOpenPaste() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);
    let pastes = on_paste(&mut buffer);

    // The held ESC is the start of the end marker, not an Alt key
    buffer.process(b"\x1b[200~AA\x1b");
    buffer.flush_pending();
    buffer.process(b"[201~x");

    assert_eq!(bytes(&[b"AA"]), *pastes.borrow());
    assert_eq!(bytes(&[b"x"]), *sequences.borrow());
}

#[test]
fn testClearResetsAllState() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);

    // Start a paste and leave it incomplete
    buffer.process(b"\x1b[200~partial");
    buffer.clear();

    assert_eq!(b"", buffer.get_buffer());

    // After clear, should process normally again
    buffer.process(b"a");
    assert_eq!(bytes(&[b"a"]), *sequences.borrow());
}

#[rstest]
#[case::osc_with_bel_terminator(b"\x1b]0;My Title\x07")]
#[case::osc_with_st_terminator(b"\x1b]0;Title\x1b\\")]
#[case::dcs_sequence(b"\x1bPq#0;2;0;0;0\x1b\\")]
#[case::apc_sequence(b"\x1b_G;data\x07")]
#[case::old_style_mouse(b"\x1b[M !\"")]
#[case::sgr_mouse(b"\x1b[<0;10;20M")]
fn testSingleSequence(#[case] input: &[u8]) {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);

    buffer.process(input);

    assert_eq!(bytes(&[input]), *sequences.borrow());
}

#[test]
fn testIncrementalPaste() {
    let mut buffer = StdinBuffer::new();
    let pastes = on_paste(&mut buffer);

    // Send paste start
    buffer.process(b"\x1b[200~Hello");
    assert_eq!(
        0,
        pastes.borrow().len(),
        "Paste should not fire until end marker"
    );

    // Send more paste content
    buffer.process(b" World");
    assert_eq!(0, pastes.borrow().len(), "Paste should still not fire");

    // Send paste end
    buffer.process(b"\x1b[201~");
    assert_eq!(bytes(&[b"Hello World"]), *pastes.borrow());
}

/// A buffer whose dispatcher records the paste events, in order.
fn with_paste_events() -> (StdinBuffer, Rc<RefCell<Vec<&'static str>>>) {
    let dispatcher = Rc::new(EventDispatcher::default());
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&events);
    dispatcher.listen(
        move |_: &mut PasteStartedEvent| sink.borrow_mut().push("started"),
        0,
    );
    let sink = Rc::clone(&events);
    dispatcher.listen(
        move |_: &mut PasteCompletedEvent| sink.borrow_mut().push("completed"),
        0,
    );
    (StdinBuffer::with_event_dispatcher(dispatcher), events)
}

#[test]
fn testPasteLifecycleEventsAreDispatched() {
    let (mut buffer, events) = with_paste_events();
    let pastes = on_paste(&mut buffer);

    buffer.process(b"\x1b[200~Hello");

    assert_eq!(["started"], **events.borrow());
    assert_eq!(bytes(&[]), *pastes.borrow());

    buffer.process(b" World\x1b[201~");

    assert_eq!(["started", "completed"], **events.borrow());
    assert_eq!(bytes(&[b"Hello World"]), *pastes.borrow());
}

#[test]
fn testPasteLifecycleEventsAreDispatchedOnOverflow() {
    let (mut buffer, events) = with_paste_events();
    buffer.on_data(|_| {});
    buffer.on_paste(|_| {});

    buffer.process(b"\x1b[200~");
    buffer.process(&vec![b'A'; 17 * 1024 * 1024]);

    assert_eq!(["started"], **events.borrow());

    buffer.process(b"\x1b[201~");

    assert_eq!(["started", "completed"], **events.borrow());
}

#[test]
fn testClearMidPasteDispatchesPasteCompleted() {
    let (mut buffer, events) = with_paste_events();
    let pastes = on_paste(&mut buffer);

    buffer.process(b"\x1b[200~partial");
    buffer.clear();

    assert_eq!(["started", "completed"], **events.borrow());
    assert_eq!(
        bytes(&[]),
        *pastes.borrow(),
        "A discarded paste must not reach the paste callback"
    );

    buffer.clear();

    assert_eq!(
        ["started", "completed"],
        **events.borrow(),
        "Clearing outside a paste must not dispatch events"
    );
}

#[test]
fn testDataAfterPasteEndIsProcessed() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);
    let pastes = on_paste(&mut buffer);

    // Paste followed by a normal key
    buffer.process(b"\x1b[200~text\x1b[201~a");

    assert_eq!(bytes(&[b"text"]), *pastes.borrow());
    assert_eq!(bytes(&[b"a"]), *sequences.borrow());
}

#[test]
fn testUtf8MultiByte() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);

    // 2-byte: é (C3 A9), 3-byte: € (E2 82 AC), 4-byte: 🎉 (F0 9F 8E 89)
    buffer.process("é€🎉".as_bytes());

    assert_eq!(
        bytes(&["é".as_bytes(), "€".as_bytes(), "🎉".as_bytes()]),
        *sequences.borrow()
    );
}

#[test]
fn testIncompleteUtf8WaitsForMoreData() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);

    // Send 3-byte UTF-8 € (E2 82 AC) split: first byte arrives with a prefix
    // to avoid high-byte meta conversion (which triggers when strlen==1)
    buffer.process(b"a\xE2");
    // 'a' emitted immediately, \xE2 waits (need 2 more bytes)
    assert_eq!(
        bytes(&[b"a"]),
        *sequences.borrow(),
        "Only ASCII should emit, incomplete UTF-8 should wait"
    );

    // Send remaining bytes
    buffer.process(b"\x82\xAC");
    assert_eq!(bytes(&[b"a", "€".as_bytes()]), *sequences.borrow());
}

#[rstest]
#[case::last_byte_alone(seq![b"\xE2\x82", b"\xAC"], &["e282ac"])]
#[case::one_byte_per_read_after_the_first_one(
    seq![b"a\xF0", b"\x9F", b"\x8E", b"\x89"],
    &["61", "f09f8e89"]
)]
#[case::high_byte_meta_after_a_complete_character(seq![b"\xC3\xA9", b"\xE4"], &["c3a9", "1b64"])]
#[case::high_byte_meta_after_a_pending_escape(seq![b"\x1b", b"\xA0"], &["1b1b", "20"])]
fn testUtf8CharacterSplitAcrossReadsIsNotReadAsHighByteMeta(
    #[case] reads: &[&[u8]],
    #[case] expected_sequences: &[&str],
) {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);

    for read in reads {
        buffer.process(read);
    }

    assert_eq!(expected_sequences, hex(&sequences));
}

#[test]
fn testHighByteInAPasteIsPastedAsIs() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);
    let pastes = on_paste(&mut buffer);

    buffer.process(b"\x1b[200~ab\xC3");
    buffer.process(b"\xA9");
    buffer.process(b"\x1b[201~");

    assert!(sequences.borrow().is_empty());
    assert_eq!(bytes(&["abé".as_bytes()]), *pastes.borrow());
}

#[test]
fn testIncompleteCsiWaitsForTerminator() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);

    // Send CSI without terminator
    buffer.process(b"\x1b[1;5");
    assert!(hex(&sequences).is_empty(), "Incomplete CSI should wait");

    // Send terminator
    buffer.process(b"A");
    assert_eq!(["1b5b313b3541"], hex(&sequences)[..]);
}

#[test]
fn testUnterminatedPasteAbortsAtCap() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);
    let pastes = on_paste(&mut buffer);

    buffer.process(b"\x1b[200~");
    buffer.process(&vec![b'A'; 17 * 1024 * 1024]);

    assert!(sequences.borrow().is_empty());
    assert_eq!(bytes(&[b"[paste exceeded 16 MiB limit]"]), *pastes.borrow());

    // The terminal is still sending the paste, so what follows is pasted
    // content and not typing.
    buffer.process(b"rm -rf /tmp/x\r");

    assert!(
        sequences.borrow().is_empty(),
        "Content sent after the abort is dropped, not delivered as keys"
    );
    assert_eq!(
        bytes(&[b"[paste exceeded 16 MiB limit]"]),
        *pastes.borrow(),
        "The overflow notice is sent once"
    );
}

#[test]
fn testInputResumesOnceAnAbortedPasteEnds() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);
    let pastes = on_paste(&mut buffer);

    buffer.process(b"\x1b[200~");
    buffer.process(&vec![b'A'; 17 * 1024 * 1024]);
    buffer.process(b"tail\x1b");
    buffer.process(b"[201~");

    assert!(
        sequences.borrow().is_empty(),
        "The end marker is not delivered as a key"
    );
    assert_eq!(bytes(&[b"[paste exceeded 16 MiB limit]"]), *pastes.borrow());

    buffer.process(b"B");
    buffer.process(b"\x1b[200~next\x1b[201~");

    assert_eq!(bytes(&[b"B"]), *sequences.borrow());
    assert_eq!(
        bytes(&[b"[paste exceeded 16 MiB limit]", b"next"]),
        *pastes.borrow()
    );
}

#[test]
fn testFlushKeepsAHeldEndMarkerWhileAPasteIsOpen() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);
    let pastes = on_paste(&mut buffer);

    // A read can end on the ESC of the end marker. Emitting it as the
    // Escape key would leave the paste open with no way to close it.
    buffer.process(b"\x1b[200~AA\x1b");
    buffer.flush();
    buffer.process(b"[201~x");
    buffer.flush();

    assert_eq!(bytes(&[b"AA"]), *pastes.borrow());
    assert_eq!(bytes(&[b"x"]), *sequences.borrow());
}

#[test]
fn testUnterminatedPasteAbortsAtCapWhenEveryWriteEndsWithAPartialEndMarker() {
    let mut buffer = StdinBuffer::new();
    buffer.on_data(|_| {});
    let pastes = on_paste(&mut buffer);

    buffer.process(b"\x1b[200~");

    // A lone ESC is a one-byte prefix of "\x1b[201~", so it gets held back
    // for the next read instead of being appended to the content. The cap
    // has to be enforced on that path too, or a writer that ends every
    // chunk this way never reaches it and the buffer grows unbounded.
    let mut chunk = vec![b'A'; 1024 * 1024];
    chunk.push(0x1b);
    for _ in 0..24 {
        if !pastes.borrow().is_empty() {
            break;
        }
        buffer.process(&chunk);
    }

    assert_eq!(bytes(&[b"[paste exceeded 16 MiB limit]"]), *pastes.borrow());
}

#[test]
fn testUnterminatedOscAbortsAtCap() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);

    buffer.process(b"\x1b]0;");
    buffer.process(&vec![b'A'; 2 * 1024 * 1024]);

    assert!(sequences.borrow().is_empty());

    buffer.process(b"B");
    assert_eq!(
        bytes(&[b"B"]),
        *sequences.borrow(),
        "Buffer should accept new input after abort"
    );
}

#[test]
fn testMalformedSgrMouseSequenceDoesNotBlockLaterInput() {
    let mut buffer = StdinBuffer::new();
    let sequences = on_data(&mut buffer);

    // Four parameters instead of three: the terminator is already there, so
    // more data can never make this sequence valid.
    buffer.process(b"\x1b[<3;1;1;1M");
    buffer.process(b"ab");

    assert_eq!(bytes(&[b"\x1b[<3;1;1;1M", b"a", b"b"]), *sequences.borrow());
    assert_eq!(b"", buffer.get_buffer());
}

#[test]
fn testNestedPasteStartMarkerIsKeptAsPastedContent() {
    let mut buffer = StdinBuffer::new();
    let pastes = on_paste(&mut buffer);

    buffer.process(b"\x1b[200~AAA");
    buffer.process(b"\x1b[200~BBB\x1b[201~");

    assert_eq!(bytes(&[b"AAA\x1b[200~BBB"]), *pastes.borrow());
}

#[test]
fn testNestedPasteStartMarkerInASingleReadIsKeptAsPastedContent() {
    let mut buffer = StdinBuffer::new();
    let pastes = on_paste(&mut buffer);

    buffer.process(b"\x1b[200~AAA\x1b[200~BBB\x1b[201~");

    assert_eq!(bytes(&[b"AAA\x1b[200~BBB"]), *pastes.borrow());
}

#[rstest]
#[case::split_after_esc(b"\x1b[200~AABB\x1b", b"[201~")]
#[case::split_mid_marker(b"\x1b[200~AABB\x1b[2", b"01~")]
#[case::split_before_terminator(b"\x1b[200~AABB\x1b[201", b"~")]
fn testPasteEndMarkerSplitAcrossReadsStillClosesThePaste(
    #[case] first: &[u8],
    #[case] second: &[u8],
) {
    let mut buffer = StdinBuffer::new();
    let pastes = on_paste(&mut buffer);
    let sequences = on_data(&mut buffer);

    buffer.process(first);
    buffer.process(second);
    buffer.process(b"x");

    assert_eq!(bytes(&[b"AABB"]), *pastes.borrow());
    assert_eq!(
        bytes(&[b"x"]),
        *sequences.borrow(),
        "Buffer should accept new input after the paste"
    );
}

#[test]
fn testPasteContentThatLooksLikeAPartialEndMarkerIsKept() {
    let mut buffer = StdinBuffer::new();
    let pastes = on_paste(&mut buffer);

    buffer.process(b"\x1b[200~AA\x1b[2");
    buffer.process(b"XX\x1b[201~");

    assert_eq!(bytes(&[b"AA\x1b[2XX"]), *pastes.borrow());
}
