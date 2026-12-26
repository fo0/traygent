use super::*;

const PLACE_C: &str = r"C:\Users\max\DevDrives";

fn volumes() -> [Volume; 2] {
    let volume = |letter, dev_drive, free_gb| Volume {
        letter,
        dev_drive,
        label: String::new(),
        free: free_gb * GB,
        size: 1000 * GB,
    };
    [volume('C', false, 120), volume('E', true, 900)]
}

/// C and E in use.
const USED: u32 = 0b1_0100;

fn request(letter: char, size_gb: u64, location: &str) -> NewDevDrive {
    NewDevDrive {
        letter,
        size_gb,
        location: location.into(),
    }
}

fn checked(request: NewDevDrive, existing: &[&str]) -> Result<Job, String> {
    check(&request, &volumes(), USED, |file| existing.contains(&file))
}

#[test]
fn a_checked_request_names_its_file_and_never_an_existing_one() {
    let job = checked(request('V', 50, PLACE_C), &[]).unwrap();
    assert_eq!(job.file, r"C:\Users\max\DevDrives\DevDrive-V.vhdx");
    let first = job.file.as_str();
    let next = checked(request('V', 50, PLACE_C), &[first]).unwrap();
    assert_eq!(next.file, r"C:\Users\max\DevDrives\DevDrive-V-2.vhdx");
    assert_eq!(
        checked(request('V', 50, r"C:\"), &[]).unwrap().file,
        r"C:\DevDrive-V.vhdx"
    );
}

#[test]
fn a_request_this_pc_cannot_hold_is_refused_before_windows_asks() {
    let refused =
        |letter, size, location: &str| checked(request(letter, size, location), &[]).unwrap_err();
    assert_eq!(refused('E', 50, PLACE_C), LETTER_TAKEN.get());
    assert_eq!(refused('C', 50, PLACE_C), LETTER_TAKEN.get());
    assert_eq!(refused('v', 50, PLACE_C), LETTER_TAKEN.get());
    assert_eq!(refused('V', 49, PLACE_C), TOO_SMALL.get());
    assert_eq!(refused('V', 121, PLACE_C), "Auf C: sind nur 120 GB frei.");
    // On a Dev Drive, on a drive that is not built in, on the network.
    assert_eq!(refused('V', 50, r"E:\Traygent"), PLACE.get());
    assert_eq!(refused('V', 50, r"F:\stick"), PLACE.get());
    assert_eq!(refused('V', 50, r"\\server\share"), PLACE.get());
}

fn read(line: &str) -> Option<Job> {
    let args = line.strip_prefix(CLI_ARG)?.trim();
    let mut parts: Vec<OsString> = args.splitn(3, ' ').map(OsString::from).collect();
    if let Some(file) = parts.get_mut(2) {
        *file = file.to_str()?.trim_matches('"').into();
    }
    parse(&parts)
}

#[test]
fn the_elevated_side_reads_what_the_app_wrote_and_nothing_else() {
    let job = checked(request('V', 64, r"C:\Users\Max M\Dev Drives"), &[]).unwrap();
    let line = command_line(&job);
    assert_eq!(
        line,
        r#"--create-dev-drive V 64 "C:\Users\Max M\Dev Drives\DevDrive-V.vhdx""#
    );
    assert_eq!(read(&line), Some(job));
    for wrong in [
        r"--create-dev-drive V 64",
        r"--create-dev-drive C 64 C:\a.vhdx",
        r"--create-dev-drive VV 64 C:\a.vhdx",
        r"--create-dev-drive V 10 C:\a.vhdx",
        r"--create-dev-drive V 99999999 C:\a.vhdx",
        r"--create-dev-drive V 64 a.vhdx",
        r"--create-dev-drive V 64 C:\Windows\..\a.vhdx",
        r"--create-dev-drive V 64 \\server\share\a.vhdx",
        r"--create-dev-drive V 64 C:\Windows\notepad.exe",
    ] {
        assert_eq!(read(wrong), None, "{wrong}");
    }
}

#[test]
fn only_its_own_command_line_is_handled() {
    assert_eq!(handle([OsString::from("--autostart")]), None);
    assert_eq!(handle([]), None);
    assert_eq!(
        handle([OsString::from(CLI_ARG)]),
        Some(Failure::Arguments as i32)
    );
}

#[test]
fn every_exit_code_has_a_message() {
    for failure in Failure::ALL {
        assert_eq!(message(failure as i32), failure.text());
    }
    assert_eq!(message(1), FAILED);
    assert_eq!(message(-1), FAILED);
}

#[test]
fn the_script_only_touches_the_disk_just_created() {
    let job = Job {
        letter: 'V',
        size_gb: 50,
        file: r"C:\x.vhdx".into(),
    };
    let script = partition_script(7, &job);
    assert!(script.contains("Get-Disk -Number 7;"));
    assert!(script.contains("-ne 'RAW' -or $disk.Size -ne 53687091200"));
    assert!(script.contains("Set-Partition -NewDriveLetter V;"));
    // No double quote (docs/adr/0003) and nothing of the user's path.
    assert!(!script.contains('"') && !script.contains("vhdx"));
}
