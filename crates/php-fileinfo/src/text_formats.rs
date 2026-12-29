//! The two tests that libmagic makes on a text before its rules: JSON and
//! CSV. PHP's answers to the vectors of `tests/data/fileinfo_text.tsv` show
//! what they accept, which is not what a JSON or a CSV parser accepts.
//!
//! Upstream: none

/// The deepest array or object that is still JSON, counted from 0.
const JSON_MAX_LEVEL: usize = 250;
/// How many lines of a CSV file are tested.
const CSV_LINES: usize = 10;

/// The type of a file that is JSON, NDJSON or CSV.
pub(super) fn guess(bytes: &[u8]) -> Option<&'static str> {
    json(bytes).or_else(|| csv(bytes))
}

/// The type of a text that is CSV.
pub(super) fn csv(bytes: &[u8]) -> Option<&'static str> {
    (is_text(bytes) && is_csv(bytes)).then_some("text/csv")
}

/// Whether libmagic reads the bytes as a text: no control character other
/// than those of a text file.
pub(super) fn is_text(bytes: &[u8]) -> bool {
    bytes
        .iter()
        .all(|b| matches!(b, 0x07..=0x0D | 0x1B | 0x20..=0x7F | 0x80..))
}

/// One array or object, or two of the same kind that follow each other (the
/// rest of the file is then not read).
fn json(bytes: &[u8]) -> Option<&'static str> {
    let mut json = Json { bytes, at: 0 };
    let first = json.document()?;
    json.white_space();
    if json.at == bytes.len() {
        return Some("application/json");
    }
    (json.document()? == first).then_some("application/x-ndjson")
}

struct Json<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Json<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn take(&mut self, byte: u8) -> Option<()> {
        (self.peek()? == byte).then(|| self.at += 1)
    }

    fn skip(&mut self, accepted: impl Fn(u8) -> bool) -> usize {
        let start = self.at;
        while self.peek().is_some_and(&accepted) {
            self.at += 1;
        }
        self.at - start
    }

    fn white_space(&mut self) {
        self.skip(|b| matches!(b, b' ' | b'\n' | b'\r' | b'\t'));
    }

    /// An array or an object: its first byte.
    fn document(&mut self) -> Option<u8> {
        self.white_space();
        let first = self.peek()?;
        matches!(first, b'[' | b'{').then_some(())?;
        self.value(0)?;
        Some(first)
    }

    fn value(&mut self, level: usize) -> Option<()> {
        (level <= JSON_MAX_LEVEL).then_some(())?;
        self.white_space();
        match self.peek()? {
            b'"' => self.string(),
            b'[' => self.list(b']', |json| json.value(level + 1)),
            b'{' => self.list(b'}', |json| {
                json.string()?;
                json.white_space();
                json.take(b':')?;
                json.value(level + 1)
            }),
            b't' => self.word(b"true"),
            b'f' => self.word(b"false"),
            b'n' => self.word(b"null"),
            _ => self.number(),
        }
    }

    /// The items of an array or an object. A comma can follow the last one.
    fn list(&mut self, end: u8, item: impl Fn(&mut Self) -> Option<()>) -> Option<()> {
        self.at += 1;
        loop {
            self.white_space();
            if self.take(end).is_some() {
                return Some(());
            }
            item(self)?;
            self.white_space();
            if self.take(b',').is_none() {
                return self.take(end);
            }
        }
    }

    fn word(&mut self, word: &[u8]) -> Option<()> {
        self.bytes[self.at..]
            .starts_with(word)
            .then(|| self.at += word.len())
    }

    /// A string can hold each byte, also a line break.
    fn string(&mut self) -> Option<()> {
        self.take(b'"')?;
        loop {
            let byte = self.peek()?;
            self.at += 1;
            match byte {
                0 => return None,
                b'"' => return Some(()),
                b'\\' => {
                    let escaped = self.peek()?;
                    self.at += 1;
                    match escaped {
                        b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => {}
                        b'u' => {
                            for _ in 0..4 {
                                self.peek()?.is_ascii_hexdigit().then(|| self.at += 1)?;
                            }
                        }
                        _ => return None,
                    }
                }
                _ => {}
            }
        }
    }

    /// `01`, `1.` and `.5` are numbers here.
    fn number(&mut self) -> Option<()> {
        let _ = self.take(b'-');
        let mut digits = self.skip(|b| b.is_ascii_digit());
        if self.take(b'.').is_some() {
            digits += self.skip(|b| b.is_ascii_digit());
        }
        (digits > 0).then_some(())?;
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.at += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.at += 1;
            }
            (self.skip(|b| b.is_ascii_digit()) > 0).then_some(())?;
        }
        Some(())
    }
}

/// Two lines or more, each with the same number of fields, two or more.
fn is_csv(bytes: &[u8]) -> bool {
    let (mut fields, mut lines, mut expected) = (1, 0, None);
    let mut rest = bytes.iter().copied();
    while let Some(byte) = rest.next() {
        match byte {
            b'"' => skip_quoted(&mut rest),
            b',' => fields += 1,
            b'\n' => {
                if fields < 2 || expected.is_some_and(|n| n != fields) {
                    return false;
                }
                expected = Some(fields);
                lines += 1;
                fields = 1;
                if lines == CSV_LINES {
                    return true;
                }
            }
            _ => {}
        }
    }
    lines >= 2
}

/// Reads up to the end of a quoted part, where `""` is a quote. Without an
/// end, the part goes to the end of the file.
fn skip_quoted(rest: &mut (impl Iterator<Item = u8> + Clone)) {
    while let Some(byte) = rest.next() {
        if byte == b'"' {
            let mut next = rest.clone();
            if next.next() != Some(b'"') {
                return;
            }
            *rest = next;
        }
    }
}
