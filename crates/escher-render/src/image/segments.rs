use std::io::{self, BufRead, Read, Seek, SeekFrom};

use super::Stream;
use crate::error::Error;

pub(super) const LARGEST_SCANS: usize = 100;

const SCAN: u8 = 0xda;
const END: u8 = 0xd9;
const EXIF: &[u8] = b"Exif\0\0";
const BLOCK_BYTES: usize = 1 << 13;
const REWIND_BYTES: usize = 1 << 6;

pub(super) struct Segments<'reader> {
    pub(super) stream: Stream<'reader>,
    pub(super) refusal: Option<Error>,
    bytes: Vec<u8>,
    next: usize,
    position: u64,
    rest: usize,
    scans: usize,
    exif: bool,
    ended: bool,
}

impl<'reader> Segments<'reader> {
    pub(super) fn new(stream: Stream<'reader>) -> Self {
        Self {
            stream,
            refusal: None,
            bytes: Vec::new(),
            next: 0,
            position: 0,
            rest: 2,
            scans: 0,
            exif: false,
            ended: false,
        }
    }

    fn refill(&mut self) -> io::Result<()> {
        while self.bytes.len() < BLOCK_BYTES && !self.ended {
            if self.rest > 0 {
                self.pass(self.rest.min(BLOCK_BYTES))?;
                continue;
            }
            let buffer = self.stream.fill_buf()?;
            let marker = buffer.iter().position(|&byte| byte == 0xff);
            let plain = marker.unwrap_or(buffer.len());
            self.ended = buffer.is_empty();
            self.bytes.extend(buffer.iter().take(plain));
            self.stream.consume(plain);
            if marker.is_some() {
                self.marker()?;
            }
        }
        Ok(())
    }

    fn marker(&mut self) -> io::Result<()> {
        let in_header = self.scans == 0;
        let marker = loop {
            match self.stream.fill_buf()?.first() {
                Some(&byte) => {
                    self.stream.consume(1);
                    if byte != 0xff && !(in_header && byte == 0) {
                        break byte;
                    }
                }
                None => return Ok(()),
            }
        };
        match marker {
            0 | 0xd0..=0xd7 if !in_header => self.bytes.extend([0xff, marker]),
            END => {
                self.bytes.extend([0xff, END]);
                self.ended = true;
            }
            0xc3 | 0xc5..=0xcb | 0xcd..=0xcf | 0xde if in_header => {
                self.refuse(Error::unsupported_jpeg());
            }
            SCAN if self.scans == LARGEST_SCANS => self.refuse(Error::many_scans(LARGEST_SCANS)),
            0xc0..=0xc2 if in_header => {
                let start = self.bytes.len();
                self.segment(marker)?;
                self.pass(self.rest)?;
                if self.bytes.get(start + 4..).is_some_and(unsupported) {
                    self.refuse(Error::unsupported_jpeg());
                }
            }
            _ => {
                self.scans += usize::from(marker == SCAN);
                self.segment(marker)?;
            }
        }
        Ok(())
    }

    fn segment(&mut self, marker: u8) -> io::Result<()> {
        let start = self.bytes.len();
        self.bytes.extend([0xff, marker]);
        self.pass(2)?;
        let Some(&[high, low]) = self.bytes.get(start + 2..) else {
            return Ok(());
        };
        self.rest = usize::from(u16::from_be_bytes([high, low])).saturating_sub(2);
        let needed = match marker {
            0xe1 => {
                self.pass(self.rest.min(EXIF.len()))?;
                let first = !self.exif;
                self.exif |= self.bytes.ends_with(EXIF);
                first && self.exif
            }
            0xe2..=0xed | 0xef | 0xfe => false,
            _ => true,
        };
        if !needed {
            self.bytes.truncate(start);
            let rest = u64::try_from(self.rest).unwrap_or(u64::MAX);
            io::copy(&mut self.stream.by_ref().take(rest), &mut io::sink())?;
            self.rest = 0;
        }
        Ok(())
    }

    fn pass(&mut self, count: usize) -> io::Result<()> {
        let most = u64::try_from(count).unwrap_or(u64::MAX);
        let passed = self
            .stream
            .by_ref()
            .take(most)
            .read_to_end(&mut self.bytes)?;
        self.rest = self.rest.saturating_sub(passed);
        self.ended |= passed < count;
        Ok(())
    }

    fn refuse(&mut self, refusal: Error) {
        self.refusal = Some(refusal);
        self.ended = true;
    }
}

fn unsupported(frame: &[u8]) -> bool {
    let Some((&[.., channels], layout)) = frame.split_first_chunk::<6>() else {
        return false;
    };
    let (layout, _) = layout.as_chunks::<3>();
    let factors = layout
        .iter()
        .map(|[_, factors, _]| (factors >> 4, factors & 15));
    let largest = factors.clone().map(|(_, rows)| rows).max();
    matches!(channels, 2 | 5..)
        || factors
            .into_iter()
            .any(|(columns, rows)| columns == 3 || rows > 1 && Some(rows) < largest)
}

impl Read for Segments<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.fill_buf()?.read(buffer)?;
        self.consume(count);
        Ok(count)
    }
}

impl BufRead for Segments<'_> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.next == self.bytes.len() {
            self.bytes
                .drain(..self.bytes.len().saturating_sub(REWIND_BYTES));
            self.next = self.bytes.len();
            self.ended |= self.refill().is_err();
        }
        Ok(self.bytes.get(self.next..).unwrap_or_default())
    }

    fn consume(&mut self, amount: usize) {
        self.next += amount;
        self.position += u64::try_from(amount).unwrap_or(u64::MAX);
    }
}

impl Seek for Segments<'_> {
    fn seek(&mut self, target: SeekFrom) -> io::Result<u64> {
        let offset = match target {
            SeekFrom::Current(offset) => Some(offset),
            SeekFrom::Start(target) => target.checked_signed_diff(self.position),
            SeekFrom::End(_) => None,
        };
        let moved = offset.and_then(|offset| {
            let next = self
                .next
                .checked_add_signed(isize::try_from(offset).ok()?)?;
            let position = self.position.checked_add_signed(offset)?;
            (next <= self.bytes.len()).then_some((next, position))
        });
        (self.next, self.position) = moved.ok_or(io::ErrorKind::Unsupported)?;
        Ok(self.position)
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufReader, Read, Seek, SeekFrom};

    use super::{BLOCK_BYTES, REWIND_BYTES, Segments, Stream};

    fn segments(mut file: &[u8], check: impl FnOnce(&mut Segments<'_>)) {
        check(&mut Segments::new(Stream {
            reader: BufReader::new(&mut file),
            failure: None,
        }));
    }

    fn passed(file: &[u8]) -> Vec<u8> {
        let mut passed = Vec::new();
        segments(file, |segments| {
            segments
                .read_to_end(&mut passed)
                .expect("the segments are read");
        });
        passed
    }

    #[test]
    fn only_the_needed_segments_pass() {
        let kept = [
            b"\xff\xd8\xff\xe0\0\x04JF".as_slice(),
            b"\xff\xe1\0\x0aExif\0\0ab",
            b"\xff\xee\0\x04\xff\xe2",
            b"\xff\xda\0\x04\xff\xe2entropy\xff\0\xe2\xff\xd0data",
            b"\xff\xc4\0\x03\xff",
            b"\xff\xda\0\x02more\xff\xd9",
        ];
        let dropped = b"\xff\xe1\0\x07Exif\0\xff\xe2\0\x05\xff\xd9\xff\xff\xff\xfe\0\x02";
        assert_eq!(passed(&kept.concat()), kept.concat());
        assert_eq!(passed(&kept.join(dropped.as_slice())), kept.concat());
        let longer = [&kept.concat(), dropped.as_slice()].concat();
        assert_eq!(passed(&longer), kept.concat());
    }

    #[test]
    fn fill_before_a_marker_of_the_header_does_not_hide_a_dropped_segment() {
        let file = b"\xff\xd8\xff\0\xff\0\0\xe2\0\x05abc\xff\xdb\0\x02";
        assert_eq!(passed(file), b"\xff\xd8\xff\xdb\0\x02");
    }

    #[test]
    fn seek_returns_to_the_bytes_just_read() {
        let entropy: Vec<u8> = (0..u8::MAX).cycle().take(3 * BLOCK_BYTES).collect();
        let file = [b"\xff\xd8\xff\xda\0\x02".as_slice(), &entropy].concat();
        segments(&file, |segments| {
            let mut read = vec![0; BLOCK_BYTES + REWIND_BYTES];
            segments.read_exact(&mut read).expect("the bytes are read");
            let at = segments.stream_position().expect("the position is known");
            assert_eq!(at, u64::try_from(read.len()).expect("the length is small"));
            let mut again = [0; 6];
            let start = at - 6;
            for back in [SeekFrom::Current(-6), SeekFrom::Start(start)] {
                assert_eq!(segments.seek(back).ok(), Some(start));
                segments.read_exact(&mut again).expect("the bytes are read");
                assert!(read.ends_with(&again));
            }
            assert!(segments.seek(SeekFrom::Current(-i64::MAX)).is_err());
            assert!(segments.seek(SeekFrom::End(0)).is_err());
            assert_eq!(segments.stream_position().ok(), Some(at));
        });
    }
}
