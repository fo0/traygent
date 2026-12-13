//! The start facts a built plan carries for the log (#193): clone, shim and the argv's flags,
//! never a value; every other plan carries none.
use super::*;
use crate::app_log::lines::StartFacts;
use crate::models::RepoRef;

#[test]
fn a_start_plan_carries_its_clone_shim_and_flag_shape() {
    let mut req = request(AgentId::Claude, EnvId::Local, r"C:\Users\max\secret");
    req.options.model = "sonnet".into();
    req.options.extra_args = r"--add-dir C:\Users\max\other --verbose".into();
    let plan = plan(
        &req,
        &AppSettings::default(),
        &resolved(Some((CLAUDE, true))),
    )
    .unwrap();
    assert!(plan.start.shim);
    assert!(!plan.start.clone);
    assert!(
        plan.start.flags.contains(" --model <v> "),
        "{}",
        plan.start.flags
    );
    // The user's extra arguments are masked whole, flags included.
    assert!(
        plan.start.flags.ends_with(" --model <v> <v> <v> <v>"),
        "{}",
        plan.start.flags
    );
    assert!(
        !plan.start.flags.contains("add-dir"),
        "{}",
        plan.start.flags
    );
    assert!(
        !plan.start.flags.contains("verbose"),
        "{}",
        plan.start.flags
    );
    assert!(!plan.start.flags.contains("max"), "{}", plan.start.flags);
    assert!(!plan.start.flags.contains("sonnet"), "{}", plan.start.flags);

    let repo = LaunchRequest {
        repo: Some(RepoRef {
            owner: "fo0".into(),
            name: "traygent".into(),
        }),
        ..request(
            AgentId::Claude,
            EnvId::Local,
            r"C:\Users\max\Traygent\fo0\traygent",
        )
    };
    let resolved = Resolved {
        git: Some(r"C:\Program Files\Git\cmd\git.exe".into()),
        ..resolved(Some((CLAUDE, false)))
    };
    let plan = clone_plan(
        &repo,
        &AppSettings::default(),
        &resolved,
        r"C:\Users\max\Traygent",
    )
    .unwrap();
    assert!(plan.start.clone);
    assert!(!plan.start.shim);
}

#[test]
fn an_install_plan_carries_no_start_facts() {
    let plan = install_plan(
        AgentId::Claude,
        &AppSettings::default(),
        &resolved(None),
        r"C:\Users\max",
    )
    .unwrap();
    assert_eq!(plan.start, StartFacts::default());
}

/// `OWN_FLAGS` is exactly the set of flags the argv builders emit: every combination of
/// agent, environment, permission, session, model and effort, local and cloud.
#[test]
fn the_logged_own_flags_are_exactly_what_the_argv_builders_emit() {
    use crate::app_log::lines::OWN_FLAGS;
    use crate::models::CloudStart;
    use std::collections::BTreeSet;
    let mut emitted = BTreeSet::new();
    let picks = [("default", "default"), ("some-model", "high")];
    for agent in AgentId::ALL {
        for permission in [PermissionId::Ask, PermissionId::Auto, PermissionId::Bypass] {
            for session in [SessionMode::New, SessionMode::Continue, SessionMode::Resume] {
                for (model, effort) in picks {
                    let options = LaunchOptions {
                        model: model.into(),
                        effort: effort.into(),
                        permission,
                        ..LaunchOptions::default()
                    };
                    let mut argvs = Vec::new();
                    for env in [EnvId::Local, EnvId::Docker] {
                        argvs.push(agents::args(agent, env, &options, session, Vec::new()));
                    }
                    let cloud = CloudStart {
                        prompt: "fixture prompt".into(),
                        environment: Some("env-1".into()),
                    };
                    if let Ok(argv) =
                        crate::launch::cloud::argv(agent, &options, session, Some(&cloud))
                    {
                        argvs.push(argv.args);
                    }
                    for arg in argvs.into_iter().flatten() {
                        if arg.starts_with('-') {
                            emitted.insert(arg);
                        }
                    }
                }
            }
        }
    }
    let own: BTreeSet<String> = OWN_FLAGS.iter().map(|flag| flag.to_string()).collect();
    assert_eq!(emitted, own);
}
