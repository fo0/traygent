//! `networkFolders` (#23): the folders on another machine the user agreed to start in.
use super::*;

#[test]
fn only_normalized_folders_on_another_machine_are_read() {
    let dir = TempDir::new("network-folders");
    let folders = json!([
        "//nas/share//app/",
        r"C:\Code",
        r"\\wsl.localhost\Ubuntu\home",
        r"\\?\UNC\nas\share",
        42
    ]);
    dir.write(&json!({"version": 1, "networkFolders": folders}).to_string());
    let state = load(&dir.0).state;
    assert_eq!(state.network_folders, [r"\\nas\share\app"]);
    // A file without one has none, and saving it writes none.
    dir.write(r#"{"version":1,"networkFolders":"x"}"#);
    let state = load(&dir.0).state;
    assert!(state.network_folders.is_empty());
    save(&dir.0, &state).unwrap();
    let text = std::fs::read_to_string(path(&dir.0)).unwrap();
    assert!(!text.contains("networkFolders"));
}
