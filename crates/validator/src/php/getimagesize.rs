//! PHP's `getimagesize()` for the image types `ImageValidator` meets most:
//! GIF, JPEG, PNG, BMP and WebP. Written from PHP's answers on recorded
//! inputs (`scripts/record.sh validator-getimagesize`), not from php-src.
//!
//! As PHP's:
//!
//! - the type comes from the first bytes only (`GIF`, `\xFF\xD8\xFF`, the
//!   8-byte PNG signature, `BM`, `RIFF` with `WEBP` at offset 8);
//! - a GIF needs 11 bytes, a PNG 25, a BMP and a WebP 30; a shorter file
//!   has no size (`false`);
//! - a PNG's chunk type is not checked, and its width and height are
//!   unsigned 32-bit numbers;
//! - a JPEG's markers are read in order (bytes up to the next `0xFF` and
//!   `0xFF` fill bytes skipped); `SOS` or `EOI` before a start-of-frame
//!   marker, a segment length below 2, or the end of the file before one is
//!   no size. The start-of-frame segment's own length is not used, and its
//!   height and width read as 0 where the file ends;
//! - a BMP's width is unsigned and its height the absolute value; a
//!   12-byte core header has 16-bit sizes; other header sizes than 13 to
//!   64, 108 and 124 have no size;
//! - a WebP's `VP8 ` and `VP8L` sizes are 14-bit, `VP8X` sizes 24-bit plus
//!   one; another first chunk has no size.
//!
//! The other types PHP reads (SWF, PSD, TIFF, JPEG 2000, IFF, ICO, WBMP,
//! XBM, AVIF, HEIF) are refused with an `Unsupported` error rather than
//! answered `false`: a file that starts like one of them is not given a
//! wrong answer.
//!
//! Upstream: none

use std::io::{self, Read};

use php2rs_compatibility_tools::value::Thrown;

use crate::exception::Error;

/// PHP's `IMAGETYPE_*` constants of the types read here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageType {
    /// `IMAGETYPE_GIF`.
    Gif,
    /// `IMAGETYPE_JPEG`.
    Jpeg,
    /// `IMAGETYPE_PNG`.
    Png,
    /// `IMAGETYPE_BMP`.
    Bmp,
    /// `IMAGETYPE_WEBP`.
    Webp,
}

impl ImageType {
    /// The constant's value (`getimagesize()[2]`).
    pub const fn value(self) -> i64 {
        match self {
            Self::Gif => 1,
            Self::Jpeg => 2,
            Self::Png => 3,
            Self::Bmp => 6,
            Self::Webp => 18,
        }
    }
}

/// `getimagesize()`'s width (`[0]`), height (`[1]`) and type (`[2]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageSize {
    /// `[0]`.
    pub width: i64,
    /// `[1]`.
    pub height: i64,
    /// `[2]`.
    pub image_type: ImageType,
}

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// `@getimagesize($path)` on the file's bytes, read as needed: `None` for
/// `false`. An I/O error other than the end of the file is returned.
///
/// # Errors
///
/// `Unsupported` for a file of a type this port does not read; an I/O
/// error as `RuntimeException`.
pub fn getimagesize(reader: impl Read) -> Result<Option<ImageSize>, Error> {
    let mut reader = Bytes::new(reader);
    let head = reader.take_up_to(12).map_err(|e| io_error(&e))?;

    if head.starts_with(b"GIF") {
        return gif(&head, &mut reader).map_err(|e| io_error(&e));
    }
    if head.starts_with(b"\xFF\xD8\xFF") {
        return jpeg(&head, &mut reader).map_err(|e| io_error(&e));
    }
    if head.starts_with(PNG_SIGNATURE) {
        return png(&head, &mut reader).map_err(|e| io_error(&e));
    }
    if head.starts_with(b"BM") {
        return bmp(&head, &mut reader).map_err(|e| io_error(&e));
    }
    if head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP") {
        return webp(&head, &mut reader).map_err(|e| io_error(&e));
    }
    if other_type(&head, &mut reader).map_err(|e| io_error(&e))? {
        return Err(Error::php(Thrown::new(
            "Unsupported",
            "getimagesize(): only GIF, JPEG, PNG, BMP and WebP images are ported",
            0,
        )));
    }
    Ok(None)
}

/// The first bytes of the other types PHP reads.
fn other_type<R: Read>(head: &[u8], reader: &mut Bytes<R>) -> io::Result<bool> {
    const SIGNATURES: &[&[u8]] = &[
        b"FWS",
        b"CWS",
        b"ZWS",
        b"8BPS",
        b"II*\0",
        b"MM\0*",
        b"\xFF\x4F\xFF\x51",
        b"\0\0\0\x0cjP  ",
        b"FORM",
        // ICO (`\0\0\1\0`) and WBMP (type 0, fixed header 0)
        b"\0\0",
    ];
    if SIGNATURES
        .iter()
        .any(|signature| head.starts_with(signature))
        || head.get(4..8) == Some(b"ftyp")
    {
        return Ok(true);
    }
    // XBM: a text of `#define` lines
    let mut text = head.to_vec();
    text.extend(reader.take_up_to(4096)?);
    Ok(text.windows(7).any(|w| w == b"#define"))
}

fn gif<R: Read>(head: &[u8], reader: &mut Bytes<R>) -> io::Result<Option<ImageSize>> {
    let mut bytes = head.to_vec();
    bytes.extend(reader.take_up_to(11_usize.saturating_sub(head.len()))?);
    if bytes.len() < 11 {
        return Ok(None);
    }
    Ok(Some(ImageSize {
        width: i64::from(u16::from_le_bytes([bytes[6], bytes[7]])),
        height: i64::from(u16::from_le_bytes([bytes[8], bytes[9]])),
        image_type: ImageType::Gif,
    }))
}

fn png<R: Read>(head: &[u8], reader: &mut Bytes<R>) -> io::Result<Option<ImageSize>> {
    let mut bytes = head.to_vec();
    bytes.extend(reader.take_up_to(25 - head.len())?);
    if bytes.len() < 25 {
        return Ok(None);
    }
    Ok(Some(ImageSize {
        width: i64::from(u32::from_be_bytes([
            bytes[16], bytes[17], bytes[18], bytes[19],
        ])),
        height: i64::from(u32::from_be_bytes([
            bytes[20], bytes[21], bytes[22], bytes[23],
        ])),
        image_type: ImageType::Png,
    }))
}

fn bmp<R: Read>(head: &[u8], reader: &mut Bytes<R>) -> io::Result<Option<ImageSize>> {
    let mut bytes = head.to_vec();
    bytes.extend(reader.take_up_to(30 - head.len())?);
    if bytes.len() < 30 {
        return Ok(None);
    }
    let le32 = |at: usize| [bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]];
    let header_size = u32::from_le_bytes(le32(14));
    let (width, height) = match header_size {
        12 => (
            i64::from(u16::from_le_bytes([bytes[18], bytes[19]])),
            i64::from(u16::from_le_bytes([bytes[20], bytes[21]])),
        ),
        13..=64 | 108 | 124 => (
            i64::from(u32::from_le_bytes(le32(18))),
            i64::from(i32::from_le_bytes(le32(22))).abs(),
        ),
        _ => return Ok(None),
    };
    Ok(Some(ImageSize {
        width,
        height,
        image_type: ImageType::Bmp,
    }))
}

fn webp<R: Read>(head: &[u8], reader: &mut Bytes<R>) -> io::Result<Option<ImageSize>> {
    let mut bytes = head.to_vec();
    bytes.extend(reader.take_up_to(30 - head.len())?);
    if bytes.len() < 30 {
        return Ok(None);
    }
    let le16 = |at: usize| i64::from(u16::from_le_bytes([bytes[at], bytes[at + 1]]));
    let le24 = |at: usize| {
        i64::from(u32::from_le_bytes([
            bytes[at],
            bytes[at + 1],
            bytes[at + 2],
            0,
        ]))
    };
    let (width, height) = match &bytes[12..16] {
        b"VP8 " => (le16(26) & 0x3fff, le16(28) & 0x3fff),
        b"VP8L" => {
            let bits = u32::from_le_bytes([bytes[21], bytes[22], bytes[23], bytes[24]]);
            (
                i64::from(bits & 0x3fff) + 1,
                i64::from((bits >> 14) & 0x3fff) + 1,
            )
        }
        b"VP8X" => (le24(24) + 1, le24(27) + 1),
        _ => return Ok(None),
    };
    Ok(Some(ImageSize {
        width,
        height,
        image_type: ImageType::Webp,
    }))
}

/// Whether a JPEG marker starts a frame (`SOF0` to `SOF15`, without
/// `DHT`, `JPG` and `DAC`).
const fn is_start_of_frame(marker: u8) -> bool {
    matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc)
}

fn jpeg<R: Read>(head: &[u8], reader: &mut Bytes<R>) -> io::Result<Option<ImageSize>> {
    // the bytes after `\xFF\xD8`, the first marker's `0xFF` included
    reader.unread(&head[2..]);
    loop {
        // the next marker: bytes up to a 0xFF, then 0xFF fill bytes
        loop {
            match reader.byte()? {
                None => return Ok(None),
                Some(0xff) => break,
                Some(_) => {}
            }
        }
        let marker = loop {
            match reader.byte()? {
                None => return Ok(None),
                Some(0xff) => {}
                Some(marker) => break marker,
            }
        };

        if is_start_of_frame(marker) {
            // length (2), precision (1), height (2), width (2)
            let _length = reader.read2()?;
            let _precision = reader.byte()?;
            let height = reader.read2()?;
            let width = reader.read2()?;
            return Ok(Some(ImageSize {
                width: i64::from(width),
                height: i64::from(height),
                image_type: ImageType::Jpeg,
            }));
        }
        if matches!(marker, 0xd9 | 0xda) {
            return Ok(None);
        }

        let length = reader.read2()?;
        if length < 2 || !reader.skip(u64::from(length) - 2)? {
            return Ok(None);
        }
    }
}

/// A reader of single bytes, with bytes put back in front.
struct Bytes<R> {
    reader: R,
    pending: Vec<u8>,
}

impl<R: Read> Bytes<R> {
    const fn new(reader: R) -> Self {
        Self {
            reader,
            pending: Vec::new(),
        }
    }

    /// Puts `bytes` back in front of the rest.
    fn unread(&mut self, bytes: &[u8]) {
        let mut front = bytes.to_vec();
        front.append(&mut self.pending);
        self.pending = front;
    }

    /// Up to `count` bytes, fewer at the end of the file.
    fn take_up_to(&mut self, count: usize) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::with_capacity(count);
        while bytes.len() < count {
            match self.byte()? {
                Some(byte) => bytes.push(byte),
                None => break,
            }
        }
        Ok(bytes)
    }

    /// The next byte, or `None` at the end of the file.
    fn byte(&mut self) -> io::Result<Option<u8>> {
        if !self.pending.is_empty() {
            return Ok(Some(self.pending.remove(0)));
        }
        let mut byte = [0_u8];
        loop {
            match self.reader.read(&mut byte) {
                Ok(0) => return Ok(None),
                Ok(_) => return Ok(Some(byte[0])),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
    }

    /// A big-endian 16-bit number; 0 when the file ends before it.
    fn read2(&mut self) -> io::Result<u16> {
        let bytes = self.take_up_to(2)?;
        Ok(match bytes.as_slice() {
            [high, low] => u16::from_be_bytes([*high, *low]),
            _ => 0,
        })
    }

    /// Skips `count` bytes: `false` when the file ends first.
    fn skip(&mut self, count: u64) -> io::Result<bool> {
        let from_pending = usize::try_from(count)
            .unwrap_or(usize::MAX)
            .min(self.pending.len());
        self.pending.drain(..from_pending);
        let rest = count - u64::try_from(from_pending).unwrap_or(count);
        let skipped = io::copy(&mut (&mut self.reader).take(rest), &mut io::sink())?;
        Ok(skipped == rest)
    }
}

/// An I/O error as `RuntimeException`.
fn io_error(error: &io::Error) -> Error {
    Error::new(crate::exception::Class::Runtime, error.to_string())
}
