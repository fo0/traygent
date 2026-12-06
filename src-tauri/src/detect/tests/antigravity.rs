//! Antigravity CLI detection (#143): `agy.exe` only, never the desktop app's launchers.
use super::*;

const AGY: &str = r"C:\Users\max\AppData\Local\agy\bin\agy.exe";
const DESKTOP: &str = r"C:\Users\max\AppData\Local\Programs\Antigravity";

#[test]
fn antigravity_candidates_are_the_path_then_the_installer_dir() {
    let mut host = windows_host();
    host.path_dirs.push(r"D:\bin".into());
    let list = host::agent_candidates(AgentId::Antigravity, &host);
    assert!(list.iter().all(|candidate| !candidate.shim));
    let list = paths(list);
    assert_eq!(
        list,
        [
            r"C:\Windows\system32\agy.exe".to_string(),
            format!(r"{NPM}\agy.exe"),
            r"D:\bin\agy.exe".into(),
            AGY.into(),
        ]
    );
    let other = Host {
        windows: false,
        path_dirs: vec!["/usr/bin".into()],
        user_profile: Some("/home/max".into()),
        ..Host::default()
    };
    let list = paths(host::agent_candidates(AgentId::Antigravity, &other));
    assert_eq!(list, ["/usr/bin/agy", "/home/max/.local/bin/agy"]);
}

/// The desktop app's `agy` / `antigravity` launchers are shims (or live in its own folder)
/// and open the IDE: never a candidate, so a missing CLI shows the install hint.
#[test]
fn antigravity_never_picks_the_desktop_app_or_a_shim() {
    let mut host = windows_host();
    host.path_dirs.insert(0, format!(r"{DESKTOP}\bin"));
    host.path_dirs.insert(
        0,
        r"C:\Users\max\AppData\Local\PROGRAMS\antigravity\resources\app\bin".into(),
    );
    let list = paths(host::agent_candidates(AgentId::Antigravity, &host));
    assert!(
        list.iter()
            .all(|path| !path.to_lowercase().contains(r"\programs\antigravity\")),
        "{list:?}"
    );
    assert!(
        list.iter().all(|path| path.ends_with(r"\agy.exe")),
        "{list:?}"
    );
    for shim in [
        "agy.cmd",
        "agy.ps1",
        "agy.bat",
        "antigravity.cmd",
        "antigravity.exe",
    ] {
        assert!(list.iter().all(|path| !path.ends_with(shim)), "{shim}");
    }
    let desktop = [
        format!(r"{DESKTOP}\bin\agy.exe"),
        format!(r"{DESKTOP}\bin\agy.cmd"),
        format!(r"{DESKTOP}\bin\antigravity.cmd"),
        format!(r"{NPM}\agy.cmd"),
    ];
    let files: Vec<&str> = desktop.iter().map(String::as_str).collect();
    let (status, cli) = probe_local(
        AgentId::Antigravity,
        &host,
        &FakeFs::with(&files),
        &FakeRunner::default(),
    );
    assert_eq!((status.state, cli), (ProbeState::Missing, None));
}

#[test]
fn a_ready_antigravity_reports_version_and_path() {
    let fs = FakeFs::with(&[AGY]);
    let runner = FakeRunner::default().reply(&format!("{AGY} --version"), "1.5.22\n");
    let (status, cli) = probe_local(AgentId::Antigravity, &windows_host(), &fs, &runner);
    assert_eq!(status.state, ProbeState::Ready);
    assert_eq!(status.version.as_deref(), Some("1.5.22"));
    assert_eq!(status.path.as_deref(), Some(AGY));
    assert_eq!(status.detail, None);
    assert!(!cli.unwrap().shim);
}

#[test]
fn detect_collects_live_antigravity_models_when_available() {
    let fs = FakeFs::with(&[AGY]);
    let runner = FakeRunner::default()
        .reply(&format!("{AGY} --version"), "1.5.25\n")
        .reply(
            &format!("{AGY} models"),
            "gemini-4-neon-high\tGemini 4 Neon (High)\ngemini-pro-orchestrator-neon\tOrchestrator (Neon)\n",
        );
    let images = PerAgent::from_fn(|_| "node:22-trixie".to_string());
    let now = chrono::DateTime::parse_from_rfc3339("2026-12-06T20:00:00Z")
        .unwrap()
        .to_utc();
    let found = detect(&windows_host(), &fs, &runner, &images, now);
    let models = found.antigravity_models.unwrap();
    assert_eq!(models.len(), 2);
    assert_eq!(models[0].id, "gemini-4-neon");
    assert_eq!(
        models[0].efforts.as_deref(),
        Some(&["high".to_string()][..])
    );
    assert_eq!(models[1].id, "gemini-pro-orchestrator-neon");
    assert_eq!(models[1].efforts.as_deref(), Some(&[][..]));
}
