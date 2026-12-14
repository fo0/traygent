//! The `origin` read of a cloud start (ADR-0018): which starts read, what is refused before
//! Git runs, and that a named repository must be the folder's own.
use super::*;

const GIT: &str = r"C:\Program Files\Git\cmd\git.exe";

/// Git answering the one config read with `origin`; counts its calls.
struct FakeGit(&'static str, std::sync::Mutex<usize>);

impl crate::detect::Runner for FakeGit {
    fn run(
        &self,
        _: &str,
        _: &[&str],
    ) -> Result<crate::detect::RunOutput, crate::detect::RunError> {
        *self.1.lock().unwrap() += 1;
        Ok(crate::detect::RunOutput {
            success: true,
            stdout: self.0.into(),
        })
    }
}

#[test]
fn a_plain_folder_gets_its_repository_from_the_origin_read() {
    let dir = TempDir::new("service-cloud-origin");
    let mut service = Service::open(&dir.0);
    let host = windows_host();
    let fs = FakeFs::with(&[CLAUDE_EXE, GIT]).dir(r"C:\Code\demo");
    let request = cloud_request(AgentId::Claude, r"C:\Code\demo\");
    let read = service
        .cloud_origin_read(&request, &host, &fs)
        .unwrap()
        .expect("a plain folder under Cloud is read");
    assert_eq!(
        (read.git.as_str(), read.folder.as_str()),
        (GIT, r"C:\Code\demo")
    );
    let git = FakeGit("git@github.com:fo0/traygent.git\n", Default::default());
    let started = LaunchRequest {
        repo: Some(read.run(&git).unwrap()),
        ..request.clone()
    };
    let prepared = service.prepare_launch(&started, &host, &fs, "abc").unwrap();
    assert_eq!(
        prepared.request.folder, r"C:\Code\demo",
        "the folder itself, no clone"
    );
    assert!(fs.created().is_empty());
    // The row keeps the validated repository and the inputs; ▶ sends both back.
    let recent = service.record_launch(&prepared.request, Utc::now());
    assert_eq!(recent.repo, Some(repo()));
    assert_eq!(recent.cloud, Some(inputs("Fix the failing test", None)));
    let restart = LaunchRequest {
        repo: recent.repo.clone(),
        cloud: recent.cloud.clone(),
        ..cloud_request(AgentId::Claude, &recent.folder)
    };
    // ▶ reads the folder again; its `origin` must still name the row's repository.
    let again = service.cloud_origin_read(&restart, &host, &fs).unwrap();
    assert_eq!(
        again.as_ref().map(|read| &read.expected),
        Some(&recent.repo)
    );
    assert_eq!(again.unwrap().run(&git), Ok(repo()));
    let again = service.prepare_launch(&restart, &host, &fs, "abc").unwrap();
    assert_eq!(again.plan, prepared.plan);
    let second = service.record_launch(&again.request, Utc::now());
    assert_eq!((second.id, second.starts), (recent.id, 2));
    // A stored row whose prompt broke on disk does not start.
    let mut tampered = restart.clone();
    tampered.cloud = Some(inputs("-rf", None));
    assert_eq!(
        service
            .prepare_launch(&tampered, &host, &fs, "abc")
            .map(drop),
        Err("Der Prompt darf nicht mit „-“ beginnen.".into())
    );
}

#[test]
fn the_origin_read_is_refused_before_git_wherever_git_cannot_help() {
    let service = Service::read_only(crate::store::NO_APP_DATA);
    let host = windows_host();
    let fs = FakeFs::with(&[GIT])
        .dir(r"C:\Code\demo")
        .dir(r"\\nas\share\demo");
    let read = |request: &LaunchRequest| service.cloud_origin_read(request, &host, &fs);
    let plain = |agent| cloud_request(agent, r"C:\Code\demo");
    // No read for another environment, a pair the launch refuses or a repository whose
    // folder is still to be cloned.
    assert_eq!(
        read(&request(AgentId::Claude, EnvId::Local, r"C:\Code\demo")),
        Ok(None)
    );
    assert_eq!(read(&plain(AgentId::Opencode)), Ok(None));
    let mut form = plain(AgentId::Claude);
    form.repo = Some(repo());
    form.folder = String::new();
    assert_eq!(read(&form), Ok(None));
    assert_eq!(
        read(&cloud_request(AgentId::Claude, r"\\nas\share\demo")),
        Err("Cloud braucht einen lokalen Ordner.".into())
    );
    assert_eq!(
        read(&cloud_request(AgentId::Claude, r"C:\Code\gone")),
        Err("Ordner nicht gefunden.".into())
    );
    assert_eq!(
        read(&cloud_request(AgentId::Claude, "demo")),
        Err("Bitte einen absoluten Ordnerpfad wählen.".into())
    );
    let mut empty = plain(AgentId::Claude);
    empty.cloud = None;
    assert_eq!(read(&empty), Err("Prompt fehlt".into()));
    let mut id = plain(AgentId::Codex);
    id.cloud = Some(inputs("", Some("-x")));
    assert_eq!(
        read(&id),
        Err("Die ID des Cloud-Environments ist ungültig.".into())
    );
    let no_git = FakeFs::default().dir(r"C:\Code\demo");
    assert_eq!(
        service.cloud_origin_read(&plain(AgentId::Claude), &host, &no_git),
        Err("Git ist nicht installiert.".into())
    );
    // A folder that is no GitHub clone is refused by the read itself, in one call.
    let git = FakeGit("../elsewhere\n", Default::default());
    let read = read(&plain(AgentId::Claude)).unwrap().unwrap();
    assert_eq!(
        read.run(&git),
        Err("Cloud braucht ein GitHub-Repository.".into())
    );
    assert_eq!(*git.1.lock().unwrap(), 1);
}

const CLONE: &str = r"C:\Users\max\Traygent\fo0\traygent";

/// A cloud start that names `repo()` for `folder`.
fn named(folder: &str) -> LaunchRequest {
    LaunchRequest {
        repo: Some(repo()),
        ..cloud_request(AgentId::Claude, folder)
    }
}

#[test]
fn a_named_repository_must_be_the_existing_folders_origin() {
    let service = Service::read_only(crate::store::NO_APP_DATA);
    let host = windows_host();
    let fs = FakeFs::with(&[CLAUDE_EXE, GIT]).dir(r"C:\Code\demo");
    let read = service
        .cloud_origin_read(&named(r"C:\Code\demo"), &host, &fs)
        .unwrap()
        .expect("an existing folder is read even with a repository");
    assert_eq!(
        (read.folder.as_str(), read.expected.clone()),
        (r"C:\Code\demo", Some(repo()))
    );
    // The same repository passes, GitHub's case-insensitive names included; the request's
    // own spelling is kept.
    for origin in [
        "https://github.com/fo0/traygent.git\n",
        "git@github.com:FO0/TrayGent.git\n",
    ] {
        let git = FakeGit(origin, Default::default());
        assert_eq!(read.run(&git), Ok(repo()), "{origin}");
        assert_eq!(*git.1.lock().unwrap(), 1);
    }
    // Another repository is refused naming the expected one, never the folder's origin; no
    // readable one keeps the read's own refusal.
    for origin in [
        "https://github.com/someone/traygent.git\n",
        "https://github.com/fo0/other.git\n",
    ] {
        let git = FakeGit(origin, Default::default());
        assert_eq!(
            read.run(&git),
            Err("Der Ordner gehört nicht zu fo0/traygent.".into()),
            "{origin}"
        );
    }
    let git = FakeGit("../elsewhere\n", Default::default());
    assert_eq!(
        read.run(&git),
        Err("Cloud braucht ein GitHub-Repository.".into())
    );
    // The repository form's clone folder is read once it exists.
    let cloned = FakeFs::with(&[CLAUDE_EXE, GIT]).dir(CLONE);
    let read = service
        .cloud_origin_read(&named(""), &host, &cloned)
        .unwrap()
        .expect("an existing clone folder is read");
    assert_eq!(read.folder, CLONE);
    let git = FakeGit("git@github.com:someone/else.git\n", Default::default());
    assert_eq!(
        read.run(&git),
        Err("Der Ordner gehört nicht zu fo0/traygent.".into())
    );
    // A network folder is refused before Git runs, as without a repository.
    assert_eq!(
        service.cloud_origin_read(&named(r"\\nas\share\demo"), &host, &fs),
        Err("Cloud braucht einen lokalen Ordner.".into())
    );
}

#[test]
fn a_named_repository_without_its_folder_is_cloned_without_a_read() {
    let service = Service::read_only(crate::store::NO_APP_DATA);
    let host = windows_host();
    let fs = FakeFs::with(&[CLAUDE_EXE, GIT]);
    for folder in [r"C:\Code\gone", ""] {
        assert_eq!(
            service.cloud_origin_read(&named(folder), &host, &fs),
            Ok(None),
            "{folder}"
        );
    }
    let prepared = service
        .prepare_launch(&named(r"C:\Code\gone"), &host, &fs, "abc")
        .unwrap();
    assert_eq!(prepared.request.folder, CLONE, "the clone path");
    assert_eq!(fs.created(), [r"C:\Users\max\Traygent"]);
}

#[test]
fn a_stored_row_whose_folders_origin_changed_does_not_start() {
    let dir = TempDir::new("service-cloud-origin-changed");
    let mut service = Service::open(&dir.0);
    let host = windows_host();
    let fs = FakeFs::with(&[CLAUDE_EXE, GIT]).dir(r"C:\Code\demo");
    let prepared = service
        .prepare_launch(&named(r"C:\Code\demo"), &host, &fs, "abc")
        .unwrap();
    let row = service.record_launch(&prepared.request, Utc::now());
    // ▶ sends the row's folder, repository and inputs back.
    let play = LaunchRequest {
        repo: row.repo.clone(),
        cloud: row.cloud.clone(),
        ..cloud_request(AgentId::Claude, &row.folder)
    };
    let read = service
        .cloud_origin_read(&play, &host, &fs)
        .unwrap()
        .expect("▶ reads the folder");
    let moved = FakeGit("https://github.com/someone/else.git\n", Default::default());
    assert_eq!(
        read.run(&moved),
        Err("Der Ordner gehört nicht zu fo0/traygent.".into())
    );
    let failed = FakeGit("", Default::default());
    assert_eq!(
        read.run(&failed),
        Err("Cloud braucht ein GitHub-Repository.".into())
    );
}
