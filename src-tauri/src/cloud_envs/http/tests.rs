use super::*;
use crate::models::AgentProfile;
use crate::testing::{windows_host, TempDir};

const TOKEN: &str = "synthetic-codex-token";
const ACCOUNT: &str = "synthetic-account";

/// A ChatGPT file sign-in with synthetic values, read through the quota read's `login`.
fn login(dir: &TempDir, account: Option<&str>) -> Result<Login, &'static str> {
    let path = dir.0.join("auth.json");
    let auth = serde_json::json!({
        "auth_mode": "chatgpt",
        "tokens": {"access_token": TOKEN, "account_id": account, "refresh_token": "unused"}
    });
    std::fs::write(&path, auth.to_string()).unwrap();
    quota::login(AgentId::Codex, &path)
}

#[test]
fn the_request_goes_to_the_pinned_host_with_the_sign_in_and_traygents_user_agent() {
    let dir = TempDir::new("cloud-envs-request");
    let login = login(&dir, Some(ACCOUNT)).unwrap();
    let client = quota::client().unwrap();
    let budget = Duration::from_secs(7);
    let req = request(&client, &login, Scope::User, None, budget).unwrap();
    assert_eq!(req.method(), reqwest::Method::GET);
    assert_eq!(
        req.url().as_str(),
        "https://codex-cloud-backend.chatgpt.com/v2/environment-configs?scope=user&limit=100&omitDraft=true"
    );
    assert_eq!(req.timeout(), Some(&budget));
    assert_eq!(req.headers()["authorization"], format!("Bearer {TOKEN}"));
    assert!(req.headers()["authorization"].is_sensitive());
    assert_eq!(req.headers()["chatgpt-account-id"], ACCOUNT);
    assert!(req.headers()["chatgpt-account-id"].is_sensitive());
    assert_eq!(req.headers()["x-openai-product-sku"], "codex");
    // The client's own `Traygent/<version>` stays the only User-Agent.
    assert!(!req.headers().contains_key("user-agent"));
    assert_eq!(req.headers().len(), 3);

    let req = request(&client, &login, Scope::Workspace, Some("a b"), budget).unwrap();
    assert_eq!(
        req.url().query(),
        Some("scope=workspace&limit=100&omitDraft=true&cursor=a%20b")
    );
}

#[test]
fn a_cursor_is_a_query_value_and_never_changes_host_path_or_other_parameters() {
    let dir = TempDir::new("cloud-envs-cursor");
    let login = login(&dir, Some(ACCOUNT)).unwrap();
    let client = quota::client().unwrap();
    for cursor in [
        "&scope=other&limit=1",
        "#fragment",
        "?x=1",
        "/../../v1/other",
        "@evil.example/",
        "https://evil.example/v2/environment-configs",
        "a=b+c%41 ü\r\n\0",
    ] {
        let req = request(
            &client,
            &login,
            Scope::User,
            Some(cursor),
            Duration::from_secs(1),
        )
        .unwrap();
        let url = req.url();
        assert_eq!(url.host_str(), Some(HOST), "{cursor}");
        assert_eq!(url.path(), PATH, "{cursor}");
        assert_eq!(url.fragment(), None, "{cursor}");
        let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
        let expected = [
            ("scope", "user"),
            ("limit", "100"),
            ("omitDraft", "true"),
            ("cursor", cursor),
        ]
        .map(|(name, value)| (name.to_string(), value.to_string()));
        // `query_pairs` reads `+` as a space; the encoder never emits a bare `+`.
        assert_eq!(pairs, expected, "{cursor}");
    }
    assert_eq!(query_value("Az09-._~"), "Az09-._~");
    assert_eq!(
        query_value("a+b&c=d/e?f#g%h ü"),
        "a%2Bb%26c%3Dd%2Fe%3Ff%23g%25h%20%C3%BC"
    );
    assert_eq!(
        page_url(Scope::User, Some("")),
        format!("{ENDPOINT}?scope=user&limit=100&omitDraft=true&cursor=")
    );
}

#[test]
fn the_endpoint_constant_is_the_pinned_https_host_and_path() {
    assert_eq!(ENDPOINT, format!("https://{HOST}{PATH}"));
}

#[test]
fn a_sign_in_without_an_account_id_sends_none_and_an_unusable_one_is_refused() {
    let dir = TempDir::new("cloud-envs-no-account");
    let client = quota::client().unwrap();
    let no_account = login(&dir, None).unwrap();
    let req = request(
        &client,
        &no_account,
        Scope::User,
        None,
        Duration::from_secs(1),
    )
    .unwrap();
    assert!(!req.headers().contains_key("chatgpt-account-id"));
    // An account id that is no header value: refused by `check_account`, which `read` runs
    // once before the first request without building the bearer header, as by the shared
    // `authorize`.
    let broken = login(&dir, Some("line\nbreak")).unwrap();
    assert_eq!(quota::check_account(&broken), Err(UNREADABLE_SIGN_IN.get()));
    assert_eq!(
        quota::authorize(client.get(ENDPOINT), &broken).err(),
        Some(UNREADABLE_SIGN_IN.get())
    );
    assert_eq!(quota::check_account(&no_account), Ok(()));
    assert_eq!(
        quota::check_account(&login(&dir, Some(ACCOUNT)).unwrap()),
        Ok(())
    );
    assert!(request(&client, &broken, Scope::User, None, Duration::from_secs(1)).is_err());
}

#[test]
fn the_sign_in_rules_of_the_quota_read_apply() {
    let dir = TempDir::new("cloud-envs-sign-in");
    let path = dir.0.join("auth.json");
    // No file: not signed in.
    assert_eq!(
        quota::login(AgentId::Codex, &path).err(),
        Some("Bitte in Codex mit einem ChatGPT-Konto anmelden.")
    );
    // An API-key sign-in is no ChatGPT sign-in, even with a leftover tokens section.
    let api = r#"{"auth_mode":"apikey","OPENAI_API_KEY":"k","tokens":{"access_token":"t"}}"#;
    std::fs::write(&path, api).unwrap();
    assert_eq!(
        quota::login(AgentId::Codex, &path).err(),
        Some("Bitte in Codex mit einem ChatGPT-Konto anmelden.")
    );
    // A token that is not header-safe.
    let unsafe_token = r#"{"auth_mode":"chatgpt","tokens":{"access_token":"a b"}}"#;
    std::fs::write(&path, unsafe_token).unwrap();
    assert!(quota::login(AgentId::Codex, &path).is_err());
    // Not readable as JSON.
    std::fs::write(&path, "{").unwrap();
    assert_eq!(
        quota::login(AgentId::Codex, &path).err(),
        Some(UNREADABLE_SIGN_IN.get())
    );
    // A keyring store in `config.toml`: `auth.json` is not the CLI's sign-in.
    assert!(login(&dir, Some(ACCOUNT)).is_ok());
    std::fs::write(
        dir.0.join("config.toml"),
        "cli_auth_credentials_store = \"keyring\"\n",
    )
    .unwrap();
    assert!(login(&dir, Some(ACCOUNT)).is_err());
    // This read words that refusal itself: no quota read is named.
    let refusal = sign_in(&path).err();
    assert_eq!(refusal, Some(OTHER_STORE.get()));
    assert!(!refusal.unwrap().contains("Kontingent"));
    crate::i18n::testing::english(|| {
        let refusal = sign_in(&path).err().unwrap();
        assert_eq!(refusal, OTHER_STORE.get());
        assert!(!refusal.contains("quota"));
    });
}

#[test]
fn the_sign_in_file_is_the_standard_one_of_the_host_codex_home() {
    // `quota_source` reads this variable itself; with it set the read is refused.
    let env_login = std::env::var_os("CODEX_ACCESS_TOKEN").is_some_and(|value| !value.is_empty());
    let mut settings = AppSettings::default();
    // Cloud listed and a named Codex profile saved: neither changes the source.
    settings.environments.push(EnvId::Cloud);
    settings.profiles.codex.push(AgentProfile {
        id: "team".into(),
        label: "Team".into(),
        icon: None,
    });
    let mut host = windows_host();
    let file = sign_in_file(&settings, &host);
    if env_login {
        assert!(file.is_err());
        return;
    }
    assert_eq!(file, Ok(PathBuf::from(r"C:\Users\max\.codex\auth.json")));
    host.codex_home = Some(r"D:\My Codex".into());
    assert_eq!(
        sign_in_file(&settings, &host),
        Ok(PathBuf::from(r"D:\My Codex\auth.json"))
    );
    // A network path is refused before any file is touched.
    host.codex_home = Some(r"\\server\share\codex".into());
    assert!(sign_in_file(&settings, &host).is_err());
}
