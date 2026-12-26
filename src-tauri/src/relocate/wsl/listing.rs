//! What `find` tells of a folder in the distribution.
use std::collections::HashMap;

/// For `-printf`: kind, size, time and path of an entry, then the target of a link.
pub(super) const FORMAT: &str = r"%y %s %T@ %P\0%l\0";

/// One entry of the copy, as `find` lists it.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Listed {
    Folder,
    File { size: u64, modified: u64 },
    Link(String),
}

/// Everything listed in [`FORMAT`], by its path; none for something that is neither a folder, a
/// file nor a link.
pub(super) fn read(printed: &[u8]) -> Option<HashMap<String, Listed>> {
    let text = std::str::from_utf8(printed).ok()?;
    let mut fields = text.split_terminator('\0');
    let mut found = HashMap::new();
    while let Some(entry) = fields.next() {
        let target = fields.next()?;
        let mut words = entry.splitn(4, ' ');
        let (kind, size, modified) = (words.next()?, words.next()?, words.next()?);
        let listed = match kind {
            "d" => Listed::Folder,
            "f" => Listed::File {
                size: size.parse().ok()?,
                modified: modified.split('.').next()?.parse().ok()?,
            },
            "l" => Listed::Link(target.into()),
            _ => return None,
        };
        found.insert(words.next()?.into(), listed);
    }
    Some(found)
}
