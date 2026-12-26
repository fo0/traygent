//! The project as a tar stream, which `tar` in the distribution unpacks: one pass through
//! `wsl.exe` instead of a round trip for each file, about seventy times faster than a copy
//! through `\\wsl.localhost`. In GNU's format: names of any length, files of any size.
use std::io::{self, Read, Write};
use std::time::{SystemTime, UNIX_EPOCH};

const BLOCK: usize = 512;
const FILE: u8 = b'0';
const LINK: u8 = b'2';
const FOLDER: u8 = b'5';
/// The next entry's name or link target, when its field is too short.
const LONG_NAME: u8 = b'L';
const LONG_TARGET: u8 = b'K';
/// `name` and `linkname`.
const NAME: std::ops::Range<usize> = 0..100;
const TARGET: std::ops::Range<usize> = 157..257;

pub(super) struct Archive<W> {
    out: W,
    /// An entry was begun and is not complete: `tar` would take whatever followed for its
    /// content, and the content of the next file for entries.
    open: bool,
}

impl<W: Write> Archive<W> {
    pub(super) fn new(out: W) -> Self {
        Self { out, open: false }
    }

    pub(super) fn folder(&mut self, path: &str) -> io::Result<()> {
        self.entry(FOLDER, path, "", 0o755, 0, SystemTime::now())?;
        self.close()
    }

    pub(super) fn link(&mut self, path: &str, target: &str) -> io::Result<()> {
        self.entry(LINK, path, target, 0o777, 0, SystemTime::now())?;
        self.close()
    }

    /// Exactly `size` bytes of `content`; fewer are an error, more are left. After an error
    /// nothing can follow.
    pub(super) fn file(
        &mut self,
        path: &str,
        mode: u32,
        modified: SystemTime,
        size: u64,
        content: impl Read,
    ) -> io::Result<()> {
        self.entry(FILE, path, "", mode, size, modified)?;
        if io::copy(&mut content.take(size), &mut self.out)? != size {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.pad(size)?;
        self.close()
    }

    /// Two empty blocks: without them `tar` could take a cut stream for a whole one.
    pub(super) fn finish(mut self) -> io::Result<()> {
        self.begin()?;
        self.out.write_all(&[0; 2 * BLOCK])?;
        self.out.flush()
    }

    fn begin(&mut self) -> io::Result<()> {
        match std::mem::replace(&mut self.open, true) {
            true => Err(io::ErrorKind::Other.into()),
            false => Ok(()),
        }
    }

    fn close(&mut self) -> io::Result<()> {
        self.open = false;
        Ok(())
    }

    fn entry(
        &mut self,
        kind: u8,
        path: &str,
        target: &str,
        mode: u32,
        size: u64,
        modified: SystemTime,
    ) -> io::Result<()> {
        self.begin()?;
        for (kind, text) in [(LONG_TARGET, target), (LONG_NAME, path)] {
            if text.len() > NAME.len() {
                let size = text.len() as u64 + 1;
                self.header(kind, "././@LongLink", "", 0, size, 0)?;
                self.out.write_all(text.as_bytes())?;
                self.out.write_all(&[0])?;
                self.pad(size)?;
            }
        }
        self.header(kind, path, target, mode, size, seconds(modified))
    }

    fn header(
        &mut self,
        kind: u8,
        path: &str,
        target: &str,
        mode: u32,
        size: u64,
        modified: u64,
    ) -> io::Result<()> {
        let mut block = [0; BLOCK];
        text(&mut block[NAME], path);
        number(&mut block[100..108], u64::from(mode));
        // Whoever unpacks it owns it.
        number(&mut block[108..116], 0);
        number(&mut block[116..124], 0);
        number(&mut block[124..136], size);
        number(&mut block[136..148], modified);
        block[156] = kind;
        text(&mut block[TARGET], target);
        block[257..265].copy_from_slice(b"ustar  \0");
        // The sum counts its own field as blanks.
        block[148..156].fill(b' ');
        let sum: u32 = block.iter().map(|byte| u32::from(*byte)).sum();
        block[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
        self.out.write_all(&block)
    }

    /// Every entry fills whole blocks.
    fn pad(&mut self, size: u64) -> io::Result<()> {
        let used = (size % BLOCK as u64) as usize;
        self.out.write_all(&[0; BLOCK][..(BLOCK - used) % BLOCK])
    }
}

/// Whole seconds, all the format holds; nothing before 1970.
pub(super) fn seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

fn text(field: &mut [u8], text: &str) {
    let length = text.len().min(field.len());
    field[..length].copy_from_slice(&text.as_bytes()[..length]);
}

/// Octal digits, or binary behind a mark for what has too many of them.
fn number(field: &mut [u8], value: u64) {
    let digits = field.len() - 1;
    let octal = format!("{value:0digits$o}");
    if octal.len() == digits {
        field[..digits].copy_from_slice(octal.as_bytes());
        return;
    }
    let bytes = value.to_be_bytes();
    let start = field.len() - bytes.len();
    field[start..].copy_from_slice(&bytes);
    field[0] = 0x80;
}

#[cfg(all(test, unix))]
mod tests;
