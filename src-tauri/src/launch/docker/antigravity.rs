//! The Antigravity CLI (`agy`) in Docker: the CLI and its own sign-in live in named volumes,
//! with selective read-only host overlays for `GEMINI.md` and `config/skills` (the host sign-in
//! sits in the Windows Credential Manager, and host settings/MCP configs carry Windows commands).
//! UNVERIFIED end to end (docs/AGENT_RECIPES.md §4).
use crate::i18n::Text;
use crate::launch::quote::ps_literal;

pub const TOOLS: &str = "traygent-antigravity-tools";
pub const CONFIG: &str = "traygent-antigravity-config";
/// Any non-empty value makes `agy` print a sign-in URL and take the pasted code instead of a
/// browser and localhost callback the host cannot reach. Fixed and not secret.
pub const SSH_CONNECTION: &str = "SSH_CONNECTION=traygent 0 localhost 0";

/// The vendor installer into the tools volume, login check, automatic workspace trust, and launch
/// as the session user. `chown -R` ignores non-zero exits caused by read-only host overlay mounts.
pub fn init() -> Vec<String> {
    let trust = TRUST
        .replace("{FORMAT}", FORMAT_UNEXPECTED.get())
        .replace("{UNREADABLE}", UNREADABLE.get());
    vec![
        "mkdir -p /home/node/.local/bin /home/node/.gemini/antigravity-cli /home/node/.gemini/config".into(),
        "chown -R node:node /home/node/.local /home/node/.gemini 2>/dev/null || true".into(),
        "as_agy() { runuser -u node -- /home/node/.local/bin/agy \"$@\"; }".into(),
        "if ! as_agy --version >/dev/null 2>&1; then".into(),
        format!("  echo '{INSTALLING}'"),
        "  runuser -u node -- env PATH=\"$agent_path\" bash -c 'curl -fsSL https://antigravity.google/cli/install.sh | bash' || exit 1".into(),
        format!("  as_agy --version >/dev/null 2>&1 || {{ echo '{FAILED}'; exit 1; }}"),
        "fi".into(),
        "if ! as_agy login --status >/dev/null 2>&1; then as_agy login --no-browser || exit 1; fi".into(),
        trust,
        "exec runuser -u node -- env PATH=\"$agent_path\" /home/node/.local/bin/agy \"$@\"".into(),
    ]
}

const INSTALLING: Text = Text::new(
    "[traygent] Installing the Antigravity CLI into the volume traygent-antigravity-tools ...",
    "[traygent] Installiere die Antigravity CLI ins Volume traygent-antigravity-tools ...",
);
const FAILED: Text = Text::new(
    "ERROR: Antigravity CLI installation failed",
    "FEHLER: Antigravity CLI Installation fehlgeschlagen",
);
const FORMAT_UNEXPECTED: Text = Text::new(
    "[traygent] WARNING: settings.json has an unexpected format - trustedWorkspaces skipped",
    "[traygent] WARNUNG: settings.json hat unerwartetes Format - trustedWorkspaces uebersprungen",
);
const UNREADABLE: Text = Text::new(
    "[traygent] WARNING: settings.json not readable - trustedWorkspaces skipped:",
    "[traygent] WARNUNG: settings.json nicht lesbar - trustedWorkspaces uebersprungen:",
);
/// Adds the folder to `trustedWorkspaces` atomically; `{FORMAT}` and `{UNREADABLE}` are its
/// two warnings.
const TRUST: &str = "runuser -u node -- node -e 'const fs=require(\"fs\"),p=\"/home/node/.gemini/antigravity-cli/settings.json\",cwd=process.cwd();let d={};try{if(fs.existsSync(p)){const raw=fs.readFileSync(p,\"utf8\").trim();if(raw){const v=JSON.parse(raw);if(v&&typeof v===\"object\"&&!Array.isArray(v))d=v;else{console.error(\"{FORMAT}\");process.exit(0);}}}}catch(e){console.error(\"{UNREADABLE}\",e.message);process.exit(0);}const list=Array.isArray(d.trustedWorkspaces)?d.trustedWorkspaces:[];if(!list.includes(cwd)){d.trustedWorkspaces=[...list,cwd];const tmp=p+\".\"+process.pid+\".tmp\";fs.writeFileSync(tmp,JSON.stringify(d,null,2)+\"\\n\");fs.renameSync(tmp,p);}' || true";

/// PowerShell 5.1 snippet that builds `$tgAgyMounts` for selective read-only overlays from the
/// host `%USERPROFILE%\.gemini` directory (`GEMINI.md` file and `config\skills` directory),
/// skipping missing entries and reparse points. Never mounts the whole `.gemini` dir,
/// `mcp_config.json`, or SQLite files.
pub fn host_mounts(host_gemini: &str) -> String {
    let base = host_gemini.trim_end_matches(['\\', '/']);
    let config_dir = format!(r"{base}\config");
    let gemini_md = format!(r"{base}\GEMINI.md");
    let skills_dir = format!(r"{base}\config\skills");
    format!(
        "$tgAgyMounts=@(); \
         $tgAgyBase=Get-Item -Force -LiteralPath {} -ErrorAction SilentlyContinue; \
         if ($tgAgyBase -and $tgAgyBase.PSIsContainer -and -not ($tgAgyBase.Attributes -band [IO.FileAttributes]::ReparsePoint)) {{ \
           $tgAgyFile=Get-Item -Force -LiteralPath {} -ErrorAction SilentlyContinue; \
           if ($tgAgyFile -and -not $tgAgyFile.PSIsContainer -and -not ($tgAgyFile.Attributes -band [IO.FileAttributes]::ReparsePoint)) {{ $tgAgyMounts+=@('-v',{}) }}; \
           $tgAgyCfg=Get-Item -Force -LiteralPath {} -ErrorAction SilentlyContinue; \
           if ($tgAgyCfg -and $tgAgyCfg.PSIsContainer -and -not ($tgAgyCfg.Attributes -band [IO.FileAttributes]::ReparsePoint)) {{ \
             $tgAgySkills=Get-Item -Force -LiteralPath {} -ErrorAction SilentlyContinue; \
             if ($tgAgySkills -and $tgAgySkills.PSIsContainer -and -not ($tgAgySkills.Attributes -band [IO.FileAttributes]::ReparsePoint)) {{ $tgAgyMounts+=@('-v',{}) }} \
           }} \
         }}",
        ps_literal(base),
        ps_literal(&gemini_md),
        ps_literal(&format!("{gemini_md}:/home/node/.gemini/GEMINI.md:ro")),
        ps_literal(&config_dir),
        ps_literal(&skills_dir),
        ps_literal(&format!("{skills_dir}:/home/node/.gemini/config/skills:ro")),
    )
}

/// The volumes and the agent's own environment.
pub fn args(container_path: &str) -> Vec<String> {
    [
        "-v",
        &format!("{TOOLS}:/home/node/.local"),
        "-v",
        &format!("{CONFIG}:/home/node/.gemini"),
        "-e",
        "HOME=/home/node",
        "-e",
        container_path,
        "-e",
        SSH_CONNECTION,
    ]
    .iter()
    .map(|part| part.to_string())
    .collect()
}
