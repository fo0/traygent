use super::*;
use crate::models::{LaunchOptions, PermissionId, SessionMode};
use chrono::TimeZone;

fn at(minute: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 3, 9, minute, 0).unwrap()
}

fn request(folder: &str, agent: AgentId, env: EnvId) -> LaunchRequest {
    LaunchRequest {
        agent,
        env,
        folder: folder.into(),
        repo: None,
        options: LaunchOptions::default(),
        session: SessionMode::New,
        profile: None,
        keep_agent_model: false,
        docker_socket: false,
        ports: Vec::new(),
        cloud: None,
        dev_drive: None,
    }
}

#[test]
fn ids_are_stable_and_ignore_folder_case() {
    let id = recent_id("C:\\Code\\Demo", AgentId::Claude, EnvId::Local);
    assert_eq!(id.len(), 16);
    assert!(id.chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(
        id,
        recent_id("c:\\code\\DEMO", AgentId::Claude, EnvId::Local)
    );
    assert_ne!(
        id,
        recent_id("C:\\Code\\Demo", AgentId::Codex, EnvId::Local)
    );
    assert_ne!(
        id,
        recent_id("C:\\Code\\Demo", AgentId::Claude, EnvId::Docker)
    );
    // Pinned: ids survive releases, so a change here orphans every stored entry.
    assert_eq!(
        id,
        recent_id("C:\\CODE\\DEMO", AgentId::Claude, EnvId::Local)
    );
    assert_eq!(hex_prefix(&[0xab, 0x01], 3), "ab0");
}

#[test]
fn upsert_inserts_first_and_bumps_existing_entries() {
    let mut list = Vec::new();
    let first = upsert(
        &mut list,
        &request("C:\\a", AgentId::Claude, EnvId::Local),
        at(1),
    );
    assert_eq!(first.starts, 1);
    assert_eq!(first.last_started_at, "2026-11-03T09:01:00Z");
    upsert(
        &mut list,
        &request("C:\\b", AgentId::Claude, EnvId::Local),
        at(2),
    );
    let mut again = request("c:\\A", AgentId::Claude, EnvId::Local);
    again.options.permission = PermissionId::Bypass;
    let bumped = upsert(&mut list, &again, at(3));
    assert_eq!(bumped.starts, 2);
    assert_eq!(bumped.id, first.id);
    assert_eq!(bumped.folder, "c:\\A");
    assert_eq!(bumped.options.permission, PermissionId::Bypass);
    let folders: Vec<_> = list.iter().map(|r| r.folder.as_str()).collect();
    assert_eq!(folders, ["c:\\A", "C:\\b"]);
}

#[test]
fn upsert_keeps_at_most_twenty_newest_first() {
    let mut list = Vec::new();
    for minute in 0..25 {
        let folder = format!("C:\\f{minute}");
        upsert(
            &mut list,
            &request(&folder, AgentId::Codex, EnvId::Docker),
            at(minute),
        );
    }
    assert_eq!(list.len(), MAX_RECENTS);
    assert_eq!(list[0].folder, "C:\\f24");
    assert_eq!(list[19].folder, "C:\\f5");
}

#[test]
fn remove_and_restore_round_trip_in_time_order() {
    let mut list = Vec::new();
    for minute in 1..=3 {
        let folder = format!("C:\\f{minute}");
        upsert(
            &mut list,
            &request(&folder, AgentId::Claude, EnvId::Local),
            at(minute),
        );
    }
    let id = list[1].id.clone();
    let removed = remove(&mut list, &id).unwrap();
    assert_eq!(removed.folder, "C:\\f2");
    assert!(remove(&mut list, &id).is_none());
    restore(&mut list, removed.clone()).unwrap();
    let folders: Vec<_> = list.iter().map(|r| r.folder.as_str()).collect();
    assert_eq!(folders, ["C:\\f3", "C:\\f2", "C:\\f1"]);
    // Restoring twice keeps one entry.
    restore(&mut list, removed).unwrap();
    assert_eq!(list.len(), 3);
}

#[test]
fn restore_keeps_a_newer_restart_and_recomputes_the_id() {
    let mut list = Vec::new();
    let old = upsert(
        &mut list,
        &request("C:\\a", AgentId::Claude, EnvId::Local),
        at(1),
    );
    remove(&mut list, &old.id);
    let newer = upsert(
        &mut list,
        &request("C:\\a", AgentId::Claude, EnvId::Local),
        at(5),
    );
    // The newer start wins, and the undo says so instead of doing nothing.
    assert!(restore(&mut list, old.clone()).is_err());
    assert_eq!(list, vec![newer]);
    let mut forged = old;
    forged.id = "anything".into();
    let mut empty = Vec::new();
    restore(&mut empty, forged).unwrap();
    assert_eq!(
        empty[0].id,
        recent_id("C:\\a", AgentId::Claude, EnvId::Local)
    );
}

#[test]
fn restore_says_when_another_row_took_the_place() {
    let mut list = Vec::new();
    let removed = upsert(
        &mut list,
        &request("C:\\a", AgentId::Claude, EnvId::Local),
        at(1),
    );
    remove(&mut list, &removed.id);
    // Another row of the folder, switched to the removed row's agent since.
    let mut switched = upsert(
        &mut list,
        &request("C:\\a", AgentId::Codex, EnvId::Local),
        at(0),
    );
    switched.agent = AgentId::Claude;
    switched.id = removed.id.clone();
    list = vec![switched.clone()];
    assert_eq!(
        restore(&mut list, removed).unwrap_err(),
        "Dieser Workspace steht schon in „Workspaces“."
    );
    assert_eq!(list, vec![switched]);
}

#[test]
fn restore_into_a_full_list_keeps_the_restored_row() {
    let mut list = Vec::new();
    let start = |list: &mut Vec<_>, minute: u32| {
        let folder = format!("C:\\f{minute}");
        upsert(
            list,
            &request(&folder, AgentId::Claude, EnvId::Local),
            at(minute),
        )
    };
    let oldest = start(&mut list, 0);
    for minute in 1..20 {
        start(&mut list, minute);
    }
    remove(&mut list, &oldest.id);
    start(&mut list, 20);
    assert_eq!(list.len(), MAX_RECENTS);
    // The oldest of the others makes room, never the row the undo brings back.
    restore(&mut list, oldest.clone()).unwrap();
    assert_eq!(list.len(), MAX_RECENTS);
    assert_eq!(list[19], oldest);
    assert_eq!(list[18].folder, "C:\\f2");
}

#[test]
fn restore_replaces_the_same_start_edited_since() {
    let mut list = Vec::new();
    let mut original = upsert(
        &mut list,
        &request("C:\\a", AgentId::Claude, EnvId::Local),
        at(1),
    );
    original.options.model = "opus".into();
    original.options.extra_args = "--foo".into();
    // Switched away and back by hand since: the same start, on default options.
    restore(&mut list, original.clone()).unwrap();
    assert_eq!(list, vec![original.clone()]);
    restore(&mut list, original.clone()).unwrap();
    assert_eq!(list, vec![original]);
}

#[test]
fn restore_into_a_full_list_keeps_the_rows_of_the_same_folder() {
    let mut list = Vec::new();
    for minute in 2..21 {
        let folder = format!("C:\\f{minute}");
        upsert(
            &mut list,
            &request(&folder, AgentId::Claude, EnvId::Local),
            at(minute),
        );
    }
    let mut pair = Vec::new();
    for (folder, agent, minute) in [("C:\\a", AgentId::Codex, 0), ("C:\\A", AgentId::Claude, 1)] {
        upsert(&mut pair, &request(folder, agent, EnvId::Local), at(minute));
    }
    // An undone switch brings both rows of the folder back, the two oldest.
    for row in pair.clone() {
        restore(&mut list, row).unwrap();
    }
    assert_eq!(list.len(), MAX_RECENTS);
    assert_eq!(list[18..], pair[..]);
    assert_eq!(list[17].folder, "C:\\f3");
}

#[test]
fn restore_rejects_unreadable_entries() {
    let mut list = Vec::new();
    let mut recent = upsert(
        &mut list,
        &request("C:\\a", AgentId::Claude, EnvId::Local),
        at(1),
    );
    recent.last_started_at = "yesterday".into();
    assert!(restore(&mut Vec::new(), recent.clone()).is_err());
    recent.last_started_at = timestamp(at(2));
    recent.starts = 0;
    assert!(restore(&mut Vec::new(), recent).is_err());
}

#[test]
fn tidy_sorts_dedups_and_caps_loaded_lists() {
    let mut list = Vec::new();
    for minute in 0..22 {
        let folder = format!("C:\\f{minute}");
        upsert(
            &mut list,
            &request(&folder, AgentId::Claude, EnvId::Local),
            at(minute),
        );
    }
    let mut loaded: Vec<_> = list.iter().rev().cloned().collect();
    loaded.push(list[0].clone());
    let mut broken = list[1].clone();
    broken.last_started_at = "?".into();
    broken.id = "broken".into();
    loaded.push(broken);
    let tidy = tidy(loaded);
    assert_eq!(tidy.len(), 20);
    assert_eq!(tidy[0].folder, "C:\\f21");
    assert!(tidy.iter().all(|r| r.id != "broken"));
}

#[test]
fn upsert_stores_normalized_ports_and_replaces_them_on_the_next_start() {
    let mut list = Vec::new();
    let mut docker = request("C:\\a", AgentId::Claude, EnvId::Docker);
    docker.ports = vec![" 3000".into(), "".into(), "0.0.0.0:8080:80/udp".into()];
    let first = upsert(&mut list, &docker, at(1));
    assert_eq!(first.ports, ["127.0.0.1:3000:3000", "0.0.0.0:8080:80/udp"]);
    docker.ports = vec!["5173".into()];
    let second = upsert(&mut list, &docker, at(2));
    assert_eq!(second.ports, ["127.0.0.1:5173:5173"]);
    docker.ports.clear();
    assert!(upsert(&mut list, &docker, at(3)).ports.is_empty());
    // A local start never keeps ports; an invalid list (refused by the launch) is not stored.
    let mut local = request("C:\\b", AgentId::Claude, EnvId::Local);
    local.ports = vec!["3000".into()];
    assert!(upsert(&mut list, &local, at(4)).ports.is_empty());
    docker.ports = vec!["3000;calc".into()];
    assert!(upsert(&mut list, &docker, at(5)).ports.is_empty());
}

#[test]
fn the_docker_socket_is_stored_for_docker_only_and_replaced_by_each_start() {
    let mut list = Vec::new();
    let mut docker = request("C:\\a", AgentId::Opencode, EnvId::Docker);
    docker.docker_socket = true;
    let first = upsert(&mut list, &docker, at(1));
    assert!(first.docker_socket);
    docker.docker_socket = false;
    assert!(!upsert(&mut list, &docker, at(2)).docker_socket);
    let mut local = request("C:\\b", AgentId::Claude, EnvId::Local);
    local.docker_socket = true;
    assert!(!upsert(&mut list, &local, at(3)).docker_socket);
    // A tampered `state.json` never hands the socket to a non-Docker restart.
    let mut tampered = first.clone();
    tampered.env = EnvId::Local;
    assert!(!tidy(vec![tampered]).remove(0).docker_socket);
    assert!(tidy(vec![first]).remove(0).docker_socket);
}

#[test]
fn restore_and_tidy_keep_valid_ports() {
    let mut list = Vec::new();
    let mut docker = request("C:\\a", AgentId::Codex, EnvId::Docker);
    docker.ports = vec!["3000-3001".into()];
    let recent = upsert(&mut list, &docker, at(1));
    remove(&mut list, &recent.id);
    restore(&mut list, recent.clone()).unwrap();
    assert_eq!(list[0].ports, ["127.0.0.1:3000-3001:3000-3001"]);
    let mut tampered = recent;
    tampered.ports = vec!["--privileged".into()];
    assert!(tidy(vec![tampered]).remove(0).ports.is_empty());
}

#[test]
fn a_start_by_path_keeps_the_repository_of_the_same_folder() {
    let repo = RepoRef {
        owner: "fo0".into(),
        name: "traygent".into(),
    };
    let folder = "C:\\Users\\max\\Traygent\\fo0\\traygent";
    let mut list = Vec::new();
    let cloned = LaunchRequest {
        repo: Some(repo.clone()),
        ..request(folder, AgentId::Claude, EnvId::Local)
    };
    upsert(&mut list, &cloned, at(1));
    let by_path = request(&folder.to_lowercase(), AgentId::Claude, EnvId::Local);
    let again = upsert(&mut list, &by_path, at(2));
    assert_eq!((again.starts, again.repo.as_ref()), (2, Some(&repo)));
    let other = upsert(
        &mut list,
        &request("C:\\x", AgentId::Claude, EnvId::Local),
        at(3),
    );
    assert_eq!(other.repo, None);
}

#[test]
fn the_profile_follows_the_latest_start_and_the_id_ignores_it() {
    let mut list = Vec::new();
    let with = |profile: Option<&str>, env: EnvId| LaunchRequest {
        profile: profile.map(Into::into),
        ..request("C:\\a", AgentId::Claude, env)
    };
    let team = upsert(&mut list, &with(Some("team"), EnvId::Local), at(1));
    assert_eq!(team.profile.as_deref(), Some("team"));
    assert_eq!(team.id, recent_id("C:\\a", AgentId::Claude, EnvId::Local));
    let solo = upsert(&mut list, &with(Some("solo"), EnvId::Local), at(2));
    assert_eq!((solo.id.as_str(), solo.starts), (team.id.as_str(), 2));
    assert_eq!(solo.profile.as_deref(), Some("solo"));
    // Unlike the repository, the profile is replaced like the options: none is the default.
    let plain = upsert(&mut list, &with(None, EnvId::Local), at(3));
    assert_eq!(
        (plain.profile.as_deref(), plain.starts, list.len()),
        (None, 3, 1)
    );
    // Docker keeps the same selection; the default and a malformed id are stored as none.
    assert_eq!(
        upsert(&mut list, &with(Some("team"), EnvId::Docker), at(4))
            .profile
            .as_deref(),
        Some("team")
    );
    for id in ["default", "", "Team", "..\\x", "a b"] {
        assert_eq!(
            stored_profile(AgentId::Claude, EnvId::Local, Some(id)),
            None,
            "{id}"
        );
    }
    // #189: a Claude Code cloud row keeps its profile; no other agent has one there.
    for (agent, env, kept) in [
        (AgentId::Claude, EnvId::Wsl, None),
        (AgentId::Claude, EnvId::Cloud, Some("team")),
        (AgentId::Codex, EnvId::Cloud, None),
        (AgentId::Antigravity, EnvId::Cloud, None),
    ] {
        let stored = stored_profile(agent, env, Some("team"));
        assert_eq!(stored.as_deref(), kept, "{agent:?} {env:?}");
    }
    let mut tampered = team;
    tampered.profile = Some("..\\..\\evil".into());
    assert_eq!(tidy(vec![tampered]).remove(0).profile, None);
}

#[test]
fn a_start_never_changes_the_agent_model_mode_and_a_kept_start_keeps_model_and_effort() {
    let mut list = Vec::new();
    let mut composer = request("C:\\a", AgentId::Claude, EnvId::Local);
    composer.options.model = "opus".into();
    composer.options.effort = "high".into();
    let first = upsert(&mut list, &composer, at(1));
    assert!(
        !first.keep_agent_model,
        "a new entry lets Traygent set them"
    );
    // A request flag never sets the entry's mode: only „Bearbeiten …“ does.
    let mut row = composer.clone();
    row.keep_agent_model = true;
    row.options.model = "default".into();
    row.options.effort = "default".into();
    row.options.permission = PermissionId::Bypass;
    let kept = upsert(&mut list, &row, at(2));
    assert!(!kept.keep_agent_model);
    assert_eq!(
        (kept.options.model.as_str(), kept.options.effort.as_str()),
        ("opus", "high"),
        "a kept start overwrites neither"
    );
    assert_eq!(
        kept.options.permission,
        PermissionId::Bypass,
        "the rest follows"
    );
    list[0].keep_agent_model = true;
    let again = upsert(&mut list, &row, at(3));
    assert!(again.keep_agent_model, "the mode stays");
    assert_eq!(again.options.model, "opus");
    // A composer start of the same workspace keeps the mode but stores its options.
    let mut sonnet = composer;
    sonnet.options.model = "sonnet".into();
    let composed = upsert(&mut list, &sonnet, at(4));
    assert!(composed.keep_agent_model);
    assert_eq!(
        (composed.options.model.as_str(), composed.starts),
        ("sonnet", 4)
    );
}

#[test]
fn cloud_inputs_are_kept_for_cloud_rows_only() {
    let inputs = crate::models::CloudStart {
        prompt: "Fix the failing test".into(),
        environment: Some("env-demo-1".into()),
    };
    assert_eq!(
        stored_cloud(AgentId::Codex, EnvId::Cloud, Some(&inputs)),
        Some(inputs.clone())
    );
    // Every Cloud row has inputs, empty without any.
    let empty = crate::models::CloudStart {
        prompt: String::new(),
        environment: None,
    };
    for agent in [AgentId::Claude, AgentId::Codex, AgentId::Antigravity] {
        assert_eq!(stored_cloud(agent, EnvId::Cloud, None), Some(empty.clone()));
    }
    for env in [EnvId::Local, EnvId::Docker, EnvId::Wsl] {
        assert_eq!(stored_cloud(AgentId::Codex, env, Some(&inputs)), None);
    }
    // One row per (folder, agent, env): the cloud row sits beside the local one.
    let mut list = Vec::new();
    let mut cloud = request("C:\\a", AgentId::Codex, EnvId::Cloud);
    cloud.cloud = Some(inputs.clone());
    let plain = request("C:\\a", AgentId::Codex, EnvId::Local);
    let local = upsert(&mut list, &plain, at(1));
    let row = upsert(&mut list, &cloud, at(2));
    assert_ne!(row.id, local.id);
    assert_eq!((row.cloud, local.cloud), (Some(inputs), None));
    assert_eq!(list.len(), 2);
}

/// A row keeps only what its agent takes: the environment is Codex's, Antigravity has no
/// prompt; what is kept is trimmed.
#[test]
fn stored_cloud_inputs_follow_the_agent() {
    let inputs = crate::models::CloudStart {
        prompt: "  Fix the failing test ".into(),
        environment: Some(" env-demo-1 ".into()),
    };
    let stored = |agent| stored_cloud(agent, EnvId::Cloud, Some(&inputs)).unwrap();
    let kept = |prompt: &str, environment: Option<&str>| crate::models::CloudStart {
        prompt: prompt.into(),
        environment: environment.map(str::to_string),
    };
    assert_eq!(
        stored(AgentId::Codex),
        kept("Fix the failing test", Some("env-demo-1"))
    );
    assert_eq!(stored(AgentId::Claude), kept("Fix the failing test", None));
    assert_eq!(stored(AgentId::Antigravity), kept("", None));
    // A recorded start and a loaded list go through the same rule.
    let mut list = Vec::new();
    let mut request = request("C:\\a", AgentId::Claude, EnvId::Cloud);
    request.cloud = Some(inputs.clone());
    let row = upsert(&mut list, &request, at(1));
    assert_eq!(row.cloud, Some(kept("Fix the failing test", None)));
    let mut tampered = row.clone();
    tampered.agent = AgentId::Antigravity;
    tampered.id = recent_id(&tampered.folder, tampered.agent, tampered.env);
    tampered.cloud = Some(inputs.clone());
    assert_eq!(tidy(vec![tampered])[0].cloud, Some(kept("", None)));
    // A restart of the row with its stored inputs stores the same again.
    let mut again = request.clone();
    again.cloud = row.cloud.clone();
    let second = upsert(&mut list, &again, at(2));
    assert_eq!((second.cloud, second.starts), (row.cloud, 2));
    assert_eq!(list.len(), 1);
}

/// A tampered `state.json` carries neither an over-long prompt nor a malformed environment
/// id into a snapshot.
#[test]
fn stored_cloud_drops_an_over_long_prompt_and_a_malformed_environment_id() {
    let stored = |prompt: &str, environment: &str| {
        let inputs = crate::models::CloudStart {
            prompt: prompt.into(),
            environment: Some(environment.into()),
        };
        stored_cloud(AgentId::Codex, EnvId::Cloud, Some(&inputs)).unwrap()
    };
    let longest = "ä".repeat(2000);
    assert_eq!(stored(&longest, "env-1").prompt, longest);
    assert_eq!(stored(&"ä".repeat(2001), "env-1").prompt, "");
    assert_eq!(stored("x", "env-1").environment.as_deref(), Some("env-1"));
    for id in ["-x", "a b", "a;b", "ä", &"a".repeat(65)] {
        assert_eq!(stored("x", id).environment, None, "{id}");
        assert_eq!(stored("x", id).prompt, "x");
    }
    let mut row = upsert(
        &mut Vec::new(),
        &request("C:\\a", AgentId::Codex, EnvId::Cloud),
        at(1),
    );
    row.cloud = Some(crate::models::CloudStart {
        prompt: "x".repeat(2001),
        environment: Some("-x".into()),
    });
    let loaded = tidy(vec![row]).remove(0).cloud.unwrap();
    assert_eq!((loaded.prompt.as_str(), loaded.environment), ("", None));
}

/// A resumed cloud session sends no prompt, environment or model: the row keeps those of the
/// start that created it; a new session replaces them; without a row it stores what was sent.
#[test]
fn a_cloud_resume_keeps_the_rows_prompt_environment_and_model() {
    let created = crate::models::CloudStart {
        prompt: "Fix the failing test".into(),
        environment: Some("env-demo-1".into()),
    };
    let start = |session, prompt: &str, model: &str| {
        let mut request = request("C:\\a", AgentId::Codex, EnvId::Cloud);
        request.session = session;
        request.options.model = model.into();
        request.cloud = Some(crate::models::CloudStart {
            prompt: prompt.into(),
            environment: None,
        });
        request
    };
    let sent = |row: &RecentSession| (row.cloud.clone().unwrap(), row.options.model.clone());
    let mut first = start(SessionMode::New, "", "gpt-5.5");
    first.cloud = Some(created.clone());
    let mut list = Vec::new();
    first.repo = Some(crate::models::RepoRef {
        owner: "fo0".into(),
        name: "traygent".into(),
    });
    upsert(&mut list, &first, at(1));
    list[0].keep_agent_model = true;
    for (minute, session) in [(2, SessionMode::Continue), (3, SessionMode::Resume)] {
        let row = upsert(&mut list, &start(session, "", "default"), at(minute));
        assert_eq!(row.last_started_at, timestamp(at(minute)));
        assert_eq!(row.repo, first.repo);
        assert!(row.keep_agent_model);
        assert_eq!(
            sent(&row),
            (created.clone(), "gpt-5.5".into()),
            "{session:?}"
        );
    }
    let row = upsert(
        &mut list,
        &start(SessionMode::New, "Next", "default"),
        at(4),
    );
    assert_eq!(
        (sent(&row).0.prompt.as_str(), sent(&row).0.environment),
        ("Next", None)
    );
    assert_eq!((row.options.model.as_str(), row.starts), ("default", 4));
    // No row yet: what was sent.
    let row = upsert(
        &mut Vec::new(),
        &start(SessionMode::Continue, "", "default"),
        at(5),
    );
    assert_eq!(
        sent(&row),
        (crate::models::CloudStart::default(), "default".into())
    );
}
