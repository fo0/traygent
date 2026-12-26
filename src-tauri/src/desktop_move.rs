//! Moving a project onto a Dev Drive or into WSL (docs/SPEC.md → Dev Drive, WSL; ADR-0023,
//! ADR-0024): what would happen, doing it after the user agreed to the panel's question, and
//! stopping it.
use crate::desktop::{work, NativeState};
use crate::desktop_dev_drive::{blocking, log, DevDriveState, Moving};
use crate::desktop_ipc::{logged, logged_own, logged_sync};
use crate::desktop_updates::EXIT_GATE;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tauri::{ipc::Channel, AppHandle, Manager};
use traygent_core::detect::{host, Host, RealFs, SystemRunner};
use traygent_core::launch::docker::running;
use traygent_core::relocate::{self, drive::Drive, wsl::Wsl, Move, Moved, Progress};
use traygent_core::service::{self, Destination, Goal, Movable, MovePlan};
use traygent_core::{dev_drive, wsl, Snapshot};

/// How long Docker may take to list its containers.
const DOCKER_PATIENCE: Duration = Duration::from_secs(10);

/// A project and where the user wants it.
#[derive(Deserialize)]
pub struct MoveTarget {
    #[serde(flatten)]
    project: Movable,
    #[serde(flatten)]
    to: Destination,
}

/// A moved project: where it is now and the rows that follow it.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMoved {
    folder: String,
    snapshot: Snapshot,
    /// The project moved, but something of the old folder is left.
    #[serde(skip_serializing_if = "Option::is_none")]
    warning: Option<String>,
}

/// Whether the project has to move, from where and to where; changes nothing. For WSL it
/// starts the distribution, which has to say who lives there.
#[tauri::command]
pub async fn move_plan(app: AppHandle, target: MoveTarget) -> Result<MovePlan, String> {
    let plan = async {
        let MoveTarget { project, to } = target;
        let goal = blocking(move || to.goal(&Host::current())).await?;
        work(app, move |service| {
            service.move_plan(&project, &goal, &Host::current(), &RealFs)
        })
        .await
    };
    logged("move_plan", plan).await
}

/// Moves the project of a [`move_plan`] the user agreed to; none when they cancelled it.
/// Sessions cannot start in it meanwhile; an app update waits.
#[tauri::command]
pub async fn move_project(
    app: AppHandle,
    target: MoveTarget,
    on_progress: Channel<Progress>,
) -> Result<Option<ProjectMoved>, String> {
    let started = Instant::now();
    let mut facts = String::new();
    let action = match target.to {
        Destination::Drive(_) => "dev drive move",
        Destination::Distro(_) => "wsl move",
    };
    let moved = async {
        let state = app.state::<DevDriveState>();
        let _busy = state.begin()?;
        // The gate last, as for a new Dev Drive.
        let _moving = Moving::begin(&state);
        let _pass = EXIT_GATE.enter()?;
        run_move(&app, target, on_progress, &mut facts).await
    };
    let moved = logged_own("move_project", moved).await;
    log(action, moved.as_ref().map(|_| facts), started);
    moved
}

async fn run_move(
    app: &AppHandle,
    target: MoveTarget,
    on_progress: Channel<Progress>,
    facts: &mut String,
) -> Result<Option<ProjectMoved>, String> {
    let MoveTarget { project, to } = target;
    let goal = blocking(move || to.goal(&Host::current())).await?;
    let place = goal.clone();
    let (from, to) = work(app.clone(), move |service| {
        service.begin_move(&project, &place, &Host::current(), &RealFs)
    })
    .await?;
    let (paths, handle) = ([from.clone(), to.clone()], app.clone());
    // Without the service lock: the panel stays usable however long this takes.
    let copied = blocking(move || copy(&handle, &goal, &paths, &on_progress)).await;
    let moved = match copied {
        Ok(moved) => moved,
        Err(error) => {
            app.state::<NativeState>().lock().end_move();
            if relocate::cancelled(&error) {
                *facts = " cancelled".into();
                return Ok(None);
            }
            return Err(error);
        }
    };
    *facts = format!(" files={} bytes={}", moved.files, moved.bytes);
    // The rows follow before the old folder goes: whatever happens now, they name the project.
    let folder = to.clone();
    let snapshot = work(app.clone(), move |service| {
        Ok(service.finish_move(&from, &to))
    })
    .await?;
    let left = blocking(move || Ok(moved.clean_up().err())).await?;
    let warning = left.map(|left| {
        let left = left.display();
        traygent_core::tr!(
            en: "The project moved. Something of the old folder could not be deleted: “{left}”.",
            de: "Das Projekt ist verschoben. Vom alten Ordner ließ sich etwas nicht löschen: „{left}“."
        )
    });
    Ok(Some(ProjectMoved {
        folder,
        snapshot,
        warning,
    }))
}

/// Up to the switch-over; the old folder still exists, under another name.
fn copy(
    app: &AppHandle,
    goal: &Goal,
    [from, to]: &[String; 2],
    on_progress: &Channel<Progress>,
) -> Result<Moved, String> {
    let host = Host::current();
    let docker = host::first(&RealFs, host::docker_candidates(&host));
    let runner = SystemRunner {
        timeout: DOCKER_PATIENCE,
        max_output: 1 << 20,
        ..SystemRunner::default()
    };
    let nonce = service::nonce();
    let state = app.state::<DevDriveState>();
    let job = Move {
        from: Path::new(from),
        nonce: &nonce,
        kept: &|| running::keeps(from, docker.as_deref()?, &runner),
        cancel: &state.cancel,
        progress: &|progress| {
            let _ = on_progress.send(progress);
        },
    };
    match goal {
        Goal::Drive(letter) => {
            let place = Drive::new(Path::new(to), dev_drive::free(*letter), &nonce);
            relocate::run(&job, &place)
        }
        Goal::Wsl { distro, home } => {
            let distro = wsl::find(distro)?;
            let place = Wsl::new(&host, &distro, home, [from, to], &nonce);
            relocate::run(&job, &place.ok_or(crate::desktop::FAILED)?)
        }
    }
}

/// Stops a move while it still copies; the project then stays where it is.
#[tauri::command]
pub fn cancel_move(state: tauri::State<'_, DevDriveState>) -> Result<(), String> {
    logged_sync("cancel_move", || {
        state.cancel.store(true, Ordering::SeqCst);
        Ok(())
    })
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::io::Write;
    use std::process::{Command, Stdio};
    use std::sync::atomic::AtomicBool;

    fn succeeds(command: &mut Command) -> String {
        let ran = command.output().unwrap();
        assert!(ran.status.success(), "{command:?} {ran:?}");
        String::from_utf8(ran.stdout).unwrap()
    }

    /// Runs `script` in the distribution as `user`.
    fn sh(distro: &str, user: &str, script: &str) -> String {
        let mut sh = Command::new("wsl.exe")
            .args(["-d", distro, "-u", user, "--cd", "/", "--exec", "sh", "-se"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = sh.stdin.take().unwrap();
        input.write_all(script.as_bytes()).unwrap();
        drop(input);
        let ran = sh.wait_with_output().unwrap();
        assert!(ran.status.success(), "{script}\n{ran:?}");
        String::from_utf8(ran.stdout).unwrap()
    }

    /// Needs a WSL 2 distribution with Git, a user 1000 and Windows' drives: run by hand or by
    /// the Windows CI job (`-- --ignored`). It leaves nothing behind but the folder
    /// `~/Traygent`.
    #[test]
    #[ignore = "writes into the default WSL distribution of this PC"]
    fn a_project_moves_into_a_real_distribution() {
        let host = Host::current();
        let name = wsl::distros().first().expect("a distribution").name.clone();
        let goal = Destination::Distro(name.clone()).goal(&host).unwrap();
        let Goal::Wsl { distro, home } = goal else {
            unreachable!();
        };
        let nonce = service::nonce();
        let dir = std::env::temp_dir().join(format!("traygent-wsl-{nonce}"));
        let project = format!("shop {nonce}");
        let from = dir.join(&project);
        let from_text = from.to_str().unwrap();
        std::fs::create_dir_all(from.join(r"node_modules\.pnpm\ts\bin")).unwrap();
        std::fs::write(from.join("a.txt"), "a\r\n").unwrap();
        std::fs::write(from.join("run.sh"), "#!/bin/sh\necho ran\n").unwrap();
        std::fs::write(from.join(".gitignore"), "node_modules\ntrees\n").unwrap();
        std::fs::write(from.join(r"node_modules\.pnpm\ts\bin\tsc"), "x").unwrap();
        let git = |args: &[&str]| {
            let who = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
            let own = ["-c", "core.autocrlf=false", "-C", from_text];
            succeeds(Command::new("git").args(who).args(own).args(args))
        };
        git(&["init", "-q"]);
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "a"]);
        git(&["worktree", "add", "-q", "trees/one"]);
        let junction = [
            "/c",
            "mklink",
            "/J",
            r"node_modules\ts",
            r"node_modules\.pnpm\ts",
        ];
        succeeds(Command::new("cmd").args(junction).current_dir(&from));
        // What a container leaves on a Windows drive: links and names only Linux writes.
        let drive = from_text[..1].to_ascii_lowercase();
        let seen = format!("/mnt/{drive}{}", from_text[2..].replace('\\', "/"));
        sh(
            &distro,
            "root",
            &format!(
                "cd '{seen}'\nmkdir node_modules/.bin\ncd node_modules/.bin\n\
                 ln -s ../ts/bin/tsc tsc\nln -s /usr/bin/env env\n\
                 ln -s '{seen}/a.txt' full\ntouch 'a:b'\n"
            ),
        );
        let folder = format!("{}/Traygent/{project}", home.folder);
        let to = format!(r"\\wsl.localhost\{distro}{}", folder.replace('/', "\\"));
        let moved = |nonce: &str| {
            let distro = wsl::find(&distro).unwrap();
            assert!(distro.drive.is_some());
            let place = Wsl::new(&host, &distro, &home, [from_text, &to], nonce).unwrap();
            let job = Move {
                from: &from,
                nonce,
                kept: &|| None,
                cancel: &AtomicBool::new(false),
                progress: &|_| {},
            };
            relocate::run(&job, &place)
        };
        let held = std::fs::File::open(from.join("a.txt")).unwrap();
        assert!(moved("aaaaaa").is_err());
        assert!(from.exists() && !Path::new(&to).exists());
        drop(held);
        moved("bbbbbb").unwrap().clean_up().unwrap();
        std::fs::remove_dir(&dir).unwrap();

        let there = |script: &str| sh(&distro, &home.user, &format!("cd '{folder}'\n{script}\n"));
        assert_eq!(there("stat -c '%a %U' a.txt run.sh"), {
            let user = &home.user;
            format!("644 {user}\n755 {user}\n")
        });
        assert_eq!(there("./run.sh"), "ran\n");
        assert_eq!(there("od -An -c a.txt | tr -d ' '"), "a\\r\\n\n");
        assert_eq!(there("readlink node_modules/ts"), ".pnpm/ts\n");
        assert_eq!(there("cat node_modules/.bin/tsc"), "x");
        assert_eq!(there("readlink node_modules/.bin/env"), "/usr/bin/env\n");
        assert_eq!(there("readlink node_modules/.bin/full"), "../../a.txt\n");
        there("test -e 'node_modules/.bin/a:b'");
        // The way back holds where a container mounts the project, the way there everywhere.
        for tree in [".", "trees/one"] {
            let status = "git -c core.autocrlf=false status --porcelain";
            assert_eq!(there(&format!("cd '{tree}'\n{status}")), "", "{tree}");
        }
        let workspace = traygent_core::launch::docker::workspace(&to);
        let back = there("cat .git/worktrees/one/gitdir");
        assert_eq!(back, format!("{workspace}/trees/one/.git\n"));
        let rest = there("ls -A ..");
        assert!(!rest.contains("traygent-move"), "{rest}");
        there("cd /; rm -rf \"$OLDPWD\"");
        assert!(!Path::new(&to).exists());
    }

    #[test]
    #[ignore = "throwaway"]
    fn a_drive_that_fills_up() {
        let host = Host::current();
        let goal = Destination::Distro("small".into()).goal(&host).unwrap();
        let Goal::Wsl { distro, home } = goal else {
            unreachable!();
        };
        let nonce = service::nonce();
        let from = std::env::temp_dir().join(format!("full-{nonce}"));
        std::fs::create_dir_all(&from).unwrap();
        let content = |seed: u64| -> Vec<u8> {
            let mut x = seed * 2 + 1;
            (0..1 << 19)
                .flat_map(|_| {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    x.to_le_bytes()
                })
                .collect()
        };
        for n in 0..300 {
            std::fs::write(from.join(format!("{n}.bin")), content(n)).unwrap();
        }
        let to = format!(r"\\wsl.localhost\{distro}\home\{}\Traygent\full", home.user);
        let found = wsl::find(&distro).unwrap();
        assert_eq!(found.drive, Some('X'));
        println!("free on X: {}", dev_drive::free('X'));
        let from_text = from.to_str().unwrap();
        let place = Wsl::new(&host, &found, &home, [from_text, &to], &nonce).unwrap();
        let filled = AtomicBool::new(false);
        let last = std::sync::Mutex::new(None);
        let started = Instant::now();
        let job = Move {
            from: &from,
            nonce: &nonce,
            kept: &|| None,
            cancel: &AtomicBool::new(false),
            progress: &|progress: Progress| {
                if last.lock().unwrap().replace(progress.phase) != Some(progress.phase) {
                    println!("{:?} {:?}", started.elapsed(), progress);
                }
                if progress.copied > 100 << 20 && !filled.swap(true, Ordering::SeqCst) {
                    for part in 0..50 {
                        let free = dev_drive::free('X');
                        if free < 1 << 20 {
                            break;
                        }
                        let file = std::fs::File::create(format!(r"X:\fill{part}")).unwrap();
                        let _ = file.set_len(free - (free >> 4).min(1 << 19));
                    }
                    println!("filled, free on X: {}", dev_drive::free('X'));
                }
            },
        };
        let moved = relocate::run(&job, &place);
        println!(
            "{:?} free {} {moved:?}",
            started.elapsed(),
            dev_drive::free('X')
        );
        assert!(filled.load(Ordering::SeqCst));
        assert!(moved.is_err());
        for n in 0..300 {
            let file = from.join(format!("{n}.bin"));
            assert!(std::fs::read(file).unwrap() == content(n), "{n}");
        }
    }
}
