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
    assert!(
        plan.start.flags.ends_with("--add-dir <v> --verbose"),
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
