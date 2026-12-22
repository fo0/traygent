//! Agent profiles (#33, #41): the `sync_profiles`, `profile_login` and
//! `cancel_profile_login` commands, the profile step of a detection, the background sync
//! thread and the status watch after a visible sign-in. Names and arguments are the contract
//! with `src/lib/ipc.ts` (docs/SPEC.md → IPC contract).
use crate::desktop::{work, NativeState, FAILED};
use crate::desktop_agents::SNAPSHOT_EVENT;
use crate::desktop_updates::EXIT_GATE;
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager};
use traygent_core::app_log::{self, Level};
use traygent_core::detect::{Host, RealFs};
use traygent_core::profiles::watch::{self, Watch, WatchHost};
use traygent_core::profiles::{login, system_linker, SyncOutcome, SyncPlan};
use traygent_core::service::{SignIn, PROFILE_SYNC_TICK};
use traygent_core::{AgentId, Snapshot};

/// The profile step of a detection: every profile's status is read anew, and the first
/// detection after the app started also syncs the profiles. The file system work runs
/// without the service lock; a panic in it only keeps the previous statuses.
pub(crate) fn read_or_sync(state: &NativeState) {
    // Without a pass Traygent exits for its own update: read only, the sync stays due.
    let pass = EXIT_GATE.enter().ok();
    let (plan, sync) = {
        let mut service = state.lock();
        let sync = pass.is_some() && service.take_startup_profile_sync();
        (service.profile_plan(), sync)
    };
    let _pass = pass.filter(|_| sync);
    let outcome = std::panic::catch_unwind(|| if sync { run(&plan) } else { plan.read() });
    if let Ok(outcome) = outcome {
        state.lock().apply_profiles(outcome);
    }
}

/// Starts the background sync thread (#37): once a minute it asks the service whether a
/// sync is due ([`PROFILE_SYNC_INTERVAL`](traygent_core::service::PROFILE_SYNC_INTERVAL)
/// after the last one) and runs it like the others: the plan under the lock, the file
/// system work without it, then the commit and a snapshot event for an open panel.
pub(crate) fn start_schedule(app: &AppHandle) {
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("traygent-profile-sync".into())
        .spawn(move || schedule(&app));
    if let Err(error) = spawned {
        eprintln!("Traygent: {error}");
    }
}

fn schedule(app: &AppHandle) {
    let started = Instant::now();
    loop {
        std::thread::sleep(PROFILE_SYNC_TICK);
        let state = app.state::<NativeState>();
        let (_pass, plan) = {
            let service = state.lock();
            // Another sync in flight would leave this plan stale behind it, then repeat its
            // work: skip the tick; that sync's commit restarts the interval.
            if !service.profile_sync_due(started, Instant::now())
                || traygent_core::profiles::sync::busy()
            {
                continue;
            }
            // Traygent exits for its own update: skip; its next start syncs.
            let Ok(pass) = EXIT_GATE.enter() else {
                continue;
            };
            (pass, service.profile_plan())
        };
        let outcome = std::panic::catch_unwind(|| run(&plan));
        let mut service = state.lock();
        // Silent: what could not be done shows only in each profile's `syncError`. A panic
        // keeps the previous statuses and still waits the full interval.
        match outcome {
            Ok(outcome) => {
                service.apply_profiles(outcome);
            }
            Err(_) => service.skip_profile_sync(Instant::now()),
        }
        let snapshot = service.snapshot();
        drop(service);
        if let Err(error) = app.emit(SNAPSHOT_EVENT, &snapshot) {
            eprintln!("Traygent: {error}");
        }
    }
}

/// Syncs a plan's profiles with the system linker, stamped with the current time.
fn run(plan: &SyncPlan) -> SyncOutcome {
    let linker = system_linker(&Host::current());
    plan.run(linker.as_ref(), chrono::Utc::now())
}

/// Runs a profile plan on a blocking worker thread without the service lock: a sync (the
/// hidden linker call, a first adoption of large directories) or only the status read.
/// Sync runs still take turns among themselves.
pub(crate) async fn run_plan(plan: SyncPlan, sync: bool) -> Result<SyncOutcome, String> {
    tauri::async_runtime::spawn_blocking(move || if sync { run(&plan) } else { plan.read() })
        .await
        .map_err(|_| FAILED.to_string())
}

/// Syncs every profile of every agent now and returns the snapshot with their statuses.
#[tauri::command]
pub async fn sync_profiles(app: AppHandle) -> Result<Snapshot, String> {
    let synced = async move {
        let _pass = EXIT_GATE.enter()?;
        let plan = work(app.clone(), |service| Ok(service.profile_plan())).await?;
        let outcome = run_plan(plan, true).await?;
        work(app, move |service| {
            service.apply_profiles(outcome);
            Ok(service.snapshot())
        })
        .await
    };
    crate::desktop_ipc::logged("sync_profiles", synced).await
}

/// Signs the agent's profile in; only ever on an explicit click (#41). Hidden (log level
/// „Info“): resolves when the sign-in ended, with the statuses read anew after exit code 0,
/// or rejects with the reason in the app language; only it can be cancelled. Visible (log
/// level „Debug“, #109): no ticket and no cancel; resolves once the terminal opened and
/// leaves a status watch behind. Start and outcome are logged with agent, profile, mode and duration —
/// never the CLI's output.
#[tauri::command]
pub async fn profile_login(
    app: AppHandle,
    agent: AgentId,
    profile: String,
) -> Result<Snapshot, String> {
    let who = format!(
        "agent={} profile={}",
        agent.id(),
        traygent_core::profiles::log_id(&profile)
    );
    // Read under a short lock, never behind blocking work.
    let visible = app.state::<NativeState>().lock().settings().log_level == Level::Debug;
    let mode = if visible { "visible" } else { "hidden" };
    app_log::info(&format!("sign-in start: {who} {mode}"));
    let started = Instant::now();
    let signing = sign_in(app, agent, profile, visible);
    let result = crate::desktop_ipc::logged_own("profile_login", signing).await;
    let took = started.elapsed().as_secs();
    let end = match &result {
        Ok((_, true)) => format!("signed in after {took}s"),
        Ok((_, false)) => "visible terminal opened".to_string(),
        // In either language: a save may switch it while the sign-in runs.
        Err(error) if login::LOGIN_CANCELLED.matches(error) => format!("cancelled after {took}s"),
        Err(error) if login::LOGIN_TIMEOUT.matches(error) => format!("timed out after {took}s"),
        Err(error) => format!("failed after {took}s reason={error}"),
    };
    app_log::info(&format!("sign-in: {who} {end}"));
    result.map(|(snapshot, _)| snapshot)
}

/// The sign-in itself; `true` beside the snapshot when it ran hidden and signed in.
async fn sign_in(
    app: AppHandle,
    agent: AgentId,
    profile: String,
    visible: bool,
) -> Result<(Snapshot, bool), String> {
    let _pass = EXIT_GATE.enter()?;
    let key = (agent, profile.clone());
    // A hidden sign-in is registered before any work, so a cancel can never miss it; it also
    // refuses a second one of the profile while it runs and ends with the worker, also on a
    // panic.
    let early = if visible {
        None
    } else {
        Some(login::begin(key.clone())?)
    };
    let watcher = app.clone();
    let late = key.clone();
    let id = profile.clone();
    let hidden = work(app.clone(), move |service| {
        match service.prepare_sign_in(agent, &id, &Host::current(), &RealFs)? {
            SignIn::Visible { plan, fallback } => {
                // „Debug“ was chosen meanwhile: a visible sign-in keeps no ticket.
                drop(early);
                crate::desktop_agents::start(&plan, fallback.as_ref())?;
                let before = service.profile_facts(agent, &id);
                start_watch(&watcher, watch::start(key, before, Instant::now()));
                Ok(None)
            }
            SignIn::Hidden(plan) => {
                // „Info“ was chosen meanwhile: register now.
                let ticket = match early {
                    Some(ticket) => ticket,
                    None => login::begin(late)?,
                };
                Ok(Some((plan, ticket)))
            }
        }
    })
    .await?;
    let Some((plan, ticket)) = hidden else {
        return work(app, |service| Ok((service.snapshot(), false))).await;
    };
    tauri::async_runtime::spawn_blocking(move || {
        login::sign_in(&login::ProcessLoginRunner, &plan, &ticket)
    })
    .await
    .map_err(|_| FAILED.to_string())??;
    let plan = work(app.clone(), move |service| {
        Ok(service.profile_plan().only(agent))
    })
    .await?;
    let outcome = run_plan(plan, false).await?;
    work(app, move |service| {
        let snapshot = service.finish_sign_in(agent, &profile, outcome)?;
        Ok((snapshot, true))
    })
    .await
}

/// Ends the running hidden sign-in of the profile; false when none is registered. Its
/// `profile_login` then rejects with „Anmeldung abgebrochen.“
#[tauri::command]
pub fn cancel_profile_login(agent: AgentId, profile: String) -> bool {
    let cancel = || Ok::<_, String>(login::cancel(&(agent, profile)));
    crate::desktop_ipc::logged_sync("cancel_profile_login", cancel).unwrap_or(false)
}

/// The watch's thread; a watch that cannot start just does not run.
fn start_watch(app: &AppHandle, watch: Watch) {
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("traygent-profile-watch".into())
        .spawn(move || watch::run(watch, &Shell(app)));
    if let Err(error) = spawned {
        eprintln!("Traygent: {error}");
    }
}

/// The real side of a watch: the service lock only for the plan and the commit.
struct Shell(AppHandle);

impl WatchHost for Shell {
    fn sleep(&self, duration: std::time::Duration) {
        std::thread::sleep(duration);
    }
    fn now(&self) -> Instant {
        Instant::now()
    }
    fn plan(&self, agent: AgentId) -> SyncPlan {
        self.0
            .state::<NativeState>()
            .lock()
            .profile_plan()
            .only(agent)
    }
    fn commit(&self, outcome: SyncOutcome) {
        let state = self.0.state::<NativeState>();
        let mut service = state.lock();
        service.apply_profiles(outcome);
        let snapshot = service.snapshot();
        drop(service);
        if let Err(error) = self.0.emit(SNAPSHOT_EVENT, &snapshot) {
            eprintln!("Traygent: {error}");
        }
    }
}
