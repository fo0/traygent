//! The Antigravity CLI (`agy`) in Docker: the CLI and its own sign-in live in named volumes,
//! never the host's `~/.gemini` (the host sign-in sits in the Windows Credential Manager, and
//! host settings carry Windows commands). UNVERIFIED end to end (docs/AGENT_RECIPES.md §4).

pub const TOOLS: &str = "traygent-antigravity-tools";
pub const CONFIG: &str = "traygent-antigravity-config";
/// Any non-empty value makes `agy` print a sign-in URL and take the pasted code instead of a
/// browser and localhost callback the host cannot reach. Fixed and not secret.
pub const SSH_CONNECTION: &str = "SSH_CONNECTION=traygent 0 localhost 0";

/// The vendor installer into the tools volume, probed as the session user.
pub const INIT: &[&str] = &[
    "mkdir -p /home/node/.local/bin /home/node/.gemini",
    "chown -R node:node /home/node/.local /home/node/.gemini 2>/dev/null",
    "as_agy() { runuser -u node -- /home/node/.local/bin/agy \"$@\"; }",
    "if ! as_agy --version >/dev/null 2>&1; then",
    "  echo '[traygent] Installiere die Antigravity CLI ins Volume traygent-antigravity-tools ...'",
    "  runuser -u node -- env PATH=\"$agent_path\" bash -c 'curl -fsSL https://antigravity.google/cli/install.sh | bash' || exit 1",
    "  as_agy --version >/dev/null 2>&1 || { echo 'FEHLER: Antigravity CLI Installation fehlgeschlagen'; exit 1; }",
    "fi",
    "exec runuser -u node -- env PATH=\"$agent_path\" /home/node/.local/bin/agy \"$@\"",
];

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
