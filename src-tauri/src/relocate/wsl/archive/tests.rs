use super::*;
use crate::testing::TempDir;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

fn tar(args: &[&str], stream: &[u8]) -> String {
    let mut tar = Command::new("tar")
        .args(args)
        .env("TZ", "UTC")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = tar.stdin.take().unwrap();
    let _ = input.write_all(stream);
    drop(input);
    let ran = tar.wait_with_output().unwrap();
    assert!(ran.status.success(), "{ran:?}");
    assert!(ran.stderr.is_empty(), "{ran:?}");
    String::from_utf8(ran.stdout).unwrap()
}

#[test]
fn tar_reads_names_and_targets_of_any_length() {
    let dir = TempDir::new("archive");
    let place = dir.0.to_str().unwrap().trim_start_matches('/').to_string();
    let modified = UNIX_EPOCH + Duration::from_millis(1_700_000_000_900);
    let mut stream = Vec::new();
    let mut archive = Archive::new(&mut stream);
    // Around the length of the field, in bytes.
    let names: Vec<String> = [1, 99, 100, 101, 512, 600]
        .iter()
        .map(|length| {
            let deep = "ü/".repeat(length / 3) + &"x".repeat(length % 3 + 1);
            format!("{place}/{length}/{deep}")
        })
        .collect();
    for name in &names {
        let (folder, _) = name.rsplit_once('/').unwrap();
        archive.folder(folder).unwrap();
        archive
            .file(name, 0o755, modified, 3, &b"abcdef"[..])
            .unwrap();
        archive.link(&format!("{name}-link"), name).unwrap();
    }
    let sized = |size: usize| format!("{place}/size-{size}");
    for size in [0, 511, 512, 513, 100_000] {
        let content = vec![b'z'; size];
        archive
            .file(&sized(size), 0o444, modified, size as u64, &content[..])
            .unwrap();
    }
    archive.finish().unwrap();
    assert_eq!(stream.len() % BLOCK, 0);
    tar(&["-x", "-f", "-", "-C", "/"], &stream);
    for name in &names {
        let file = format!("/{name}");
        assert_eq!(std::fs::read(&file).unwrap(), b"abc");
        let written = std::fs::metadata(&file).unwrap().modified().unwrap();
        assert_eq!(seconds(written), 1_700_000_000);
        let link = std::fs::read_link(format!("{file}-link")).unwrap();
        assert_eq!(link.to_str().unwrap(), name);
    }
    for size in [0, 511, 512, 513, 100_000] {
        let meta = std::fs::metadata(format!("/{}", sized(size))).unwrap();
        assert_eq!(meta.len(), size as u64);
        assert!(meta.permissions().readonly());
    }
}

#[test]
fn a_file_of_more_than_eight_gigabytes_keeps_its_size() {
    let mut stream = Vec::new();
    let mut archive = Archive::new(&mut stream);
    let size = (8 << 30) + 5;
    let time = UNIX_EPOCH + Duration::from_secs(60);
    // The header alone: `tar` lists it before it misses the content.
    archive.entry(FILE, "large", "", 0o644, size, time).unwrap();
    let mut tar = Command::new("tar")
        .args(["-t", "-v", "-f", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    tar.stdin.take().unwrap().write_all(&stream).unwrap();
    let listed = tar.wait_with_output().unwrap().stdout;
    let listed = String::from_utf8(listed).unwrap();
    assert!(listed.contains(" 8589934597 "), "{listed}");
}

#[test]
fn a_file_that_shrank_is_an_error() {
    let mut archive = Archive::new(io::sink());
    let error = archive
        .file("a", 0o644, UNIX_EPOCH, 5, &b"abc"[..])
        .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
}

/// Else `tar` reads the content of the next file as entries, whose paths lead anywhere.
#[test]
fn nothing_follows_an_entry_that_broke_off() {
    let mut stream = Vec::new();
    let mut archive = Archive::new(&mut stream);
    let now = SystemTime::now();
    let short = archive.file("a", 0o644, now, 1024, &b"short"[..]);
    assert_eq!(short.unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
    assert!(archive.file("b", 0o644, now, 1, &b"x"[..]).is_err());
    assert!(archive.folder("c").is_err());
    assert!(archive.link("d", "a").is_err());
    assert!(archive.finish().is_err());
    assert_eq!(stream.len(), BLOCK + "short".len());
}
