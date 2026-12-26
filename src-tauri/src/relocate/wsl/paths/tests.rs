use super::*;

const WAS: &str = "/workspace/shop-11111111";
const WILL_BE: &str = "/workspace/shop-22222222";

/// The paths of these tests as this system writes them.
fn path(text: &str) -> PathBuf {
    match cfg!(windows) {
        true => format!("C:{}", text.replace('/', "\\")).into(),
        false => text.into(),
    }
}

/// What WSL calls such a path.
fn seen(text: &str) -> String {
    match cfg!(windows) {
        true => format!("/mnt/c{text}"),
        false => text.into(),
    }
}

fn target(at: &str, target: impl Into<PathBuf>, kind: links::Kind) -> String {
    let origins = [path("/dev/shop"), path("/real/shop")];
    let folder = |path: &str| Entry {
        path: path.split('/').collect(),
        kind: crate::relocate::Kind::Folder,
    };
    let entries = ["packages", "packages/ui", "src"].map(folder);
    let names = Names {
        origins: &origins,
        was: WAS,
        will_be: WILL_BE,
        written: Written::new(&entries),
    };
    let link = Link {
        target: target.into(),
        kind,
    };
    names.link(Path::new(at), &link).unwrap()
}

#[test]
fn a_link_of_windows_into_the_project_holds_wherever_it_is_mounted() {
    let junction = |at: &str, to: PathBuf| target(at, to, links::Kind::Junction);
    let modules = "/dev/shop/node_modules";
    assert_eq!(
        junction("node_modules/a", path(&format!("{modules}/.pnpm/a@1/a"))),
        ".pnpm/a@1/a"
    );
    assert_eq!(
        junction("node_modules/.pnpm/a@1/b", path(&format!("{modules}/b"))),
        "../../b"
    );
    // By either of its names, and to itself.
    assert_eq!(junction("a/b", path("/real/shop/src")), "../src");
    assert_eq!(junction("a/b", path("/dev/shop")), "..");
    assert_eq!(junction("a", path("/dev/shop")), ".");
    let symbolic = links::Kind::Symbolic { folder: false };
    assert_eq!(
        target("a/b", Path::new("..").join("src"), symbolic),
        "../src"
    );
    assert_eq!(target("a", Path::new("..").join("shop"), symbolic), ".");
    // Out of it: where Linux finds the drives of Windows.
    assert_eq!(junction("a", path("/dev/shop2")), seen("/dev/shop2"));
    assert_eq!(target("a", "../../env", symbolic), seen("/env"));
}

#[test]
fn a_link_gets_the_case_its_target_is_written_in() {
    let junction = path("/Dev/Shop/Packages/UI/gone");
    let junction = |at: &str| target(at, junction.clone(), links::Kind::Junction);
    if cfg!(windows) {
        assert_eq!(junction("src/ui"), "../packages/ui/gone");
    }
    let symbolic = links::Kind::Symbolic { folder: true };
    let to = path("/dev/shop/Packages/ui");
    assert_eq!(target("src/ui", to, symbolic), "../packages/ui");
    let to: PathBuf = ["..", "Packages", "ui"].iter().collect();
    assert_eq!(target("src/ui", to, symbolic), "../packages/ui");
    let linux = links::Kind::Linux;
    assert_eq!(target("src/ui", "../Packages/ui", linux), "../packages/ui");
}

#[test]
fn a_link_of_linux_keeps_its_words_unless_it_names_the_old_folder() {
    let linux = |at: &str, to: &str| target(at, to, links::Kind::Linux);
    assert_eq!(
        linux("node_modules/.bin/tsc", "../ts/bin/tsc"),
        "../ts/bin/tsc"
    );
    assert_eq!(linux("a/b", &format!("{WAS}/src/x")), "../src/x");
    assert_eq!(linux("a/b", WAS), "..");
    assert_eq!(linux("a", &format!("{WAS}2/src")), format!("{WAS}2/src"));
    assert_eq!(
        linux(".venv/bin/python", "/usr/bin/python3"),
        "/usr/bin/python3"
    );
    assert_eq!(linux("a/b", &seen("/dev/shop/src")), "../src");
    assert_eq!(linux("a", &seen("/dev/other")), seen("/dev/other"));
}

#[test]
fn a_name_gets_the_characters_back_that_windows_forbids() {
    let named = |name: &str| super::name(Path::new(name)).unwrap();
    assert_eq!(
        named("a/b\u{f03a}c\u{f022}\u{f05c}/d\u{f02e}"),
        "a/b:c\"\\/d."
    );
    // One that would lead out of its folder is none.
    for name in ["a/\u{f02e}\u{f02e}/b", "\u{f02e}"] {
        assert_eq!(super::name(Path::new(name)), None);
    }
    // Private characters that stand for nothing stay, as does a slash.
    assert_eq!(
        named("\u{f041}\u{f02f}\u{f100}ü"),
        "\u{f041}\u{f02f}\u{f100}ü"
    );
}

#[test]
fn a_drive_has_its_place_in_wsl() {
    assert_eq!(on_drive("/mnt/c/dev/x"), Some(r"c:\dev/x".into()));
    assert_eq!(on_drive("/mnt/c"), Some(r"c:\".into()));
    for other in ["/mnt/wsl/x", "/mnt/", "/mnt/1/x", "/home/max"] {
        assert_eq!(on_drive(other), None, "{other}");
    }
    assert_eq!(mounted(Path::new(r"D:\dev\x")).unwrap(), "/mnt/d/dev/x");
    assert_eq!(mounted(Path::new(r"\\nas\x")).unwrap(), "//nas/x");
}
