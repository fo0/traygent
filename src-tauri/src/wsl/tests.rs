use super::*;

fn entry(name: &str, version: u32, state: u32) -> Entry {
    Entry {
        name: name.into(),
        version,
        state,
        base: r"\\?\D:\wsl\one".into(),
        ..Entry::default()
    }
}

#[test]
fn only_installed_distributions_of_the_user_are_offered_the_default_first() {
    let mut debian = entry("Debian", 2, 1);
    debian.base = r"\\server\share".into();
    let mut ubuntu = entry("Ubuntu", 2, 1);
    ubuntu.default = true;
    let found = listed(vec![
        entry("docker-desktop", 2, 1),
        entry("docker-desktop-data", 2, 1),
        entry("podman-machine-default", 2, 1),
        entry("rancher-desktop", 2, 1),
        entry("Old", 1, 1),
        entry("Half", 2, 3),
        debian,
        ubuntu,
        entry("arch", 2, 1),
    ]);
    let names: Vec<&str> = found.iter().map(|distro| distro.name.as_str()).collect();
    assert_eq!(names, ["Ubuntu", "arch", "Debian"]);
    assert_eq!((found[0].drive, found[2].drive), (Some('D'), None));
}

#[test]
fn a_distribution_says_who_lives_there_and_whether_docker_reaches_it() {
    let home = |docker| Home {
        user: "max".into(),
        folder: "/home/max".into(),
        docker,
    };
    assert_eq!(user("max\n/home/max\ndocker\n"), Some(home(true)));
    assert_eq!(user("max\n/home/max/\n"), Some(home(false)));
    // Nobody but root: no user of its own.
    assert_eq!(user("docker\n"), None);
    assert_eq!(user(""), None);
}

#[cfg(unix)]
#[test]
fn the_question_for_the_user_is_understood_by_sh() {
    let ask = |uid: u32| {
        let script = question(uid);
        let stop = AtomicBool::new(false);
        let answer = Shell::here().run(&script, START_PATIENCE, &stop).unwrap();
        String::from_utf8(answer).unwrap()
    };
    assert!(ask(0).starts_with("root\n/root\n"));
    assert_eq!(user(&ask(4_000_000_000)), None);
}

#[test]
fn a_folder_in_a_distribution_has_a_path_on_both_sides() {
    let folder = r"\\wsl.localhost\Ubuntu\home\max\my shop";
    assert_eq!(windows_path("Ubuntu", "/home/max/my shop"), folder);
    assert_eq!(linux_path(folder).unwrap(), "/home/max/my shop");
    assert_eq!(linux_path(r"\\wsl$\Ubuntu\srv").unwrap(), "/srv");
    assert_eq!(linux_path(r"\\server\share\srv"), None);
    assert_eq!(linux_path(r"C:\srv"), None);
}
