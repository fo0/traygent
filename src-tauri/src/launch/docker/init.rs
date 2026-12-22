//! The container init scripts: per agent, the CLI install into its volume and the call; with
//! the host socket, the Docker CLI block first. Their `[traygent]` lines are rendered in the
//! app language when the plan is built (ADR-0019) and hold neither `"` nor an apostrophe; the
//! bundled scripts under `/opt/traygent` read the same language from [`LANG_VAR`].
use super::antigravity;
use crate::detect::NO_BACKGROUND_UPDATE;
use crate::i18n::{self, Text};
use crate::models::AgentId;

/// The variable the bundled scripts (`install-gh.sh`, `prepare-node`, `node-hook`) take their
/// language from: `en` or `de`.
pub const LANG_VAR: &str = "TRAYGENT_LANG";

/// `DOCKER_CLI_FALLBACK_VERSION` of the starter: used when the listing gives no version.
pub const DOCKER_CLI_FALLBACK: &str = "27.5.1";
/// The engine's own architecture: the probe would refuse a foreign build on every start.
const DOCKER_STATIC: &str = "https://download.docker.com/linux/static/stable/$(uname -m)/";
/// The host socket's path inside the container, and on the engine's side of the mount.
pub const DOCKER_SOCK: &str = "/var/run/docker.sock";

const CLAUDE_INSTALLING: Text = Text::new(
    "[traygent] Installing Claude Code into the volume claude-code-tools ...",
    "[traygent] Installiere Claude Code ins Volume claude-code-tools ...",
);
const CLAUDE_FAILED: Text = Text::new(
    "ERROR: Claude Code installation failed",
    "FEHLER: Claude Code Installation fehlgeschlagen",
);
const OPENCODE_INSTALLING: Text = Text::new(
    "[traygent] Installing OpenCode V2 into the volume traygent-opencode-bin ...",
    "[traygent] Installiere OpenCode V2 ins Volume traygent-opencode-bin ...",
);
const OPENCODE_FAILED: Text = Text::new(
    "ERROR: OpenCode installation failed",
    "FEHLER: OpenCode Installation fehlgeschlagen",
);
const CODEX_ID_FILE: Text = Text::new(
    "[traygent] installation_id must be a regular file without links.",
    "[traygent] installation_id muss eine reguläre Datei ohne Verknüpfungen sein.",
);
const CODEX_ID_OWNER: Text = Text::new(
    "[traygent] The file permissions for the Codex installation ID could not be prepared.",
    "[traygent] Die Dateirechte für die Codex-Installations-ID konnten nicht vorbereitet werden.",
);
const CODEX_INSTALLING: Text = Text::new(
    "[traygent] Installing or repairing Codex CLI in the volume traygent-codex-tools ...",
    "[traygent] Installiere oder repariere Codex CLI im Volume traygent-codex-tools ...",
);
const CODEX_FAILED: Text = Text::new(
    "ERROR: Codex CLI could not be started after the installation",
    "FEHLER: Codex CLI konnte nach der Installation nicht gestartet werden",
);
const DOCKER_INSTALLING: Text = Text::new(
    "[traygent] Installing Docker CLI ...",
    "[traygent] Installiere Docker CLI ...",
);
/// Ends `[traygent] Docker CLI $DVER …`.
const DOCKER_INSTALLED_TAIL: Text = Text::new("installed", "installiert");
const DOCKER_INSTALL_FAILED: Text = Text::new(
    "[traygent] WARNING: Docker CLI could not be installed - docker is missing in the container",
    "[traygent] WARNUNG: Docker CLI konnte nicht installiert werden - docker fehlt im Container",
);
const NO_SOCKET: Text = Text::new(
    "[traygent] No Docker socket in the container - is Docker running on the host?",
    "[traygent] Kein Docker-Socket im Container - laeuft Docker auf dem Host?",
);
const NODE_FAILED: Text = Text::new(
    "[traygent] Linux Node could not be prepared. Check the message above.",
    "[traygent] Linux-Node konnte nicht vorbereitet werden. Bitte die Meldung oben prüfen.",
);

/// A bash function `name` that tells whether `cli` runs, without ever costing a good install:
/// only a call that ended without a line of output counts as broken (an empty executable even
/// exits with 0). One killed after 30 seconds, e.g. on a slow disk, counts as running: 137 from
/// GNU's `timeout`, 124 from the Rust coreutils of newer Ubuntu images. Run as the session user.
/// `read` takes the first line and waits for nothing else, so a process the CLI leaves behind
/// can hold up neither the start nor, with 9 closed, the lock.
fn probe(name: &str, env: &str, cli: &str) -> String {
    format!("{name}() {{ read v < <(exec <>/dev/null 2>&0 9>&-; {env}runuser -u node -- timeout -s 9 30 {cli} --version; echo x$?); [[ $v != x* || $v = x@(124|137) ]]; }}")
}

/// Installs a CLI into the tools volume `$cli` lies in, unless it already runs there: a vendor
/// installer that was cut off leaves an executable but broken file. The lock keeps parallel
/// first starts from removing each other's file; the broken one goes first because a vendor
/// installer may leave an existing file alone.
pub(super) fn install_unless_it_runs(
    volume: &str,
    cli: &str,
    installing: Text,
    installer: &str,
    failed: Text,
) -> Vec<String> {
    let (no_update, yes) = NO_BACKGROUND_UPDATE;
    vec![
        format!("cli={volume}/bin/{cli}"),
        probe("runs", &format!("{no_update}={yes} "), "$cli"),
        "runs || (".into(),
        format!("  echo '{installing}'"),
        "  flock -x 9 || exit 1".into(),
        "  runs && exit".into(),
        "  rm -f $cli".into(),
        format!(
            "  runuser -u node -- env PATH=\"$agent_path\" bash -c '{installer}' 9>&- || exit 1"
        ),
        format!("  runs || {{ echo '{failed}'; exit 1; }}"),
        format!(") 9<{volume} || exit 1"),
    ]
}

/// Only the Linux tools volume needs ownership changes. Host files retain their permissions.
/// `-x` is enough here: the vendor installer moves the finished binary into place and links
/// `bin/claude` last, so a cut-off install leaves no launcher.
fn claude() -> Vec<String> {
    vec![
        "mkdir -p /home/node/.local/bin /home/node/.local/share".into(),
        "chown -R node:node /home/node/.local 2>/dev/null".into(),
        "if [ ! -x /home/node/.local/bin/claude ]; then".into(),
        format!("  echo '{CLAUDE_INSTALLING}'"),
        "  runuser -u node -- env PATH=\"$agent_path\" bash -c 'curl -fsSL https://claude.ai/install.sh | bash' || exit 1".into(),
        format!("  [ -x /home/node/.local/bin/claude ] || {{ echo '{CLAUDE_FAILED}'; exit 1; }}"),
        "fi".into(),
        "exec runuser -u node -- env PATH=\"$agent_path\" /home/node/.local/bin/claude \"$@\"".into(),
    ]
}

/// OpenCode V2's official installer into a volume (UNVERIFIED end to end); loopback joins
/// NO_PROXY because the CLI talks to its own local server (ADR-0005).
fn opencode() -> Vec<String> {
    let mut lines = vec![
        "mkdir -p /home/node/.opencode /home/node/.local/share /home/node/.config/opencode".into(),
        "chown -R node:node /home/node/.opencode /home/node/.local /home/node/.config 2>/dev/null"
            .into(),
    ];
    lines.extend(install_unless_it_runs(
        "/home/node/.opencode",
        "opencode",
        OPENCODE_INSTALLING,
        "curl -fsSL https://opencode.ai/v2/install | bash -s -- --no-modify-path",
        OPENCODE_FAILED,
    ));
    lines.extend([
        "export NO_PROXY=\"${NO_PROXY:+$NO_PROXY,}localhost,127.0.0.1,::1\"; export no_proxy=\"$NO_PROXY\"".into(),
        "exec runuser -u node -- env PATH=\"$agent_path\" /home/node/.opencode/bin/opencode --standalone \"$@\"".into(),
    ]);
    lines
}

/// An npm shim can survive a missing native package. Probe the binary as the session user
/// and serialize repairs across containers sharing the tools volume.
///
/// On the Docker Desktop bind, files the Windows CLI created appear as root-owned mode 0777.
/// The TUI enforces 0644 on `installation_id` with `fchmod`, which only the owner may call
/// (EPERM, #55). Only that file goes to node; its value stays shared with the host CLI.
fn codex() -> Vec<String> {
    vec![
        "chown node:node /home/node/.codex/tmp || exit 1".into(),
        "codex_id=/home/node/.codex/installation_id".into(),
        "if [ -e \"$codex_id\" ] || [ -L \"$codex_id\" ]; then".into(),
        format!("  [ -f \"$codex_id\" ] && [ ! -L \"$codex_id\" ] && [ \"$(stat -c %h \"$codex_id\")\" = 1 ] || {{ echo '{CODEX_ID_FILE}' >&2; exit 1; }}"),
        "  if [ \"$(stat -c %u \"$codex_id\")\" != \"$(id -u node)\" ]; then".into(),
        format!("    chown -h node:node \"$codex_id\" || {{ echo '{CODEX_ID_OWNER}' >&2; exit 1; }}"),
        "  fi".into(),
        "fi".into(),
        "mkdir -p /home/node/.local/bin \"$CODEX_SQLITE_HOME\" || exit 1".into(),
        "chown -R node:node /home/node/.local 2>/dev/null".into(),
        "as_codex() { runuser -u node -- /home/node/.local/bin/codex \"$@\"; }".into(),
        "(".into(),
        "  flock -x 9 || exit 1".into(),
        "  if ! as_codex --version >/dev/null 2>&1; then".into(),
        format!("    echo '{CODEX_INSTALLING}'"),
        "    runuser -u node -- env NPM_CONFIG_PREFIX=/home/node/.local npm install -g --include=optional @openai/codex@latest || exit 1".into(),
        format!("    as_codex --version || {{ echo '{CODEX_FAILED}'; exit 1; }}"),
        "  fi".into(),
        ") 9</home/node/.local || exit 1".into(),
        "codex_login() { as_codex -c \"sqlite_home=$CODEX_SQLITE_HOME\" login \"$@\"; }".into(),
        "if ! codex_login status >/dev/null 2>&1; then".into(),
        "  if [ -n \"$OPENAI_API_KEY\" ]; then printenv OPENAI_API_KEY | codex_login --with-api-key".into(),
        "  else codex_login --device-auth; fi || exit 1".into(),
        "fi".into(),
        "codex_cli=(/home/node/.local/bin/codex)".into(),
        "if [[ $(readlink -f /home/node/.local/bin/codex) == *.js ]]; then codex_cli=(\"$(command -v node)\" /home/node/.local/bin/codex); fi".into(),
        "exec runuser -u node -- env PATH=\"$agent_path\" \"${codex_cli[@]}\" -c \"sqlite_home=$CODEX_SQLITE_HOME\" \"$@\"".into(),
    ]
}

/// Prepended (as root) when the host Docker socket is passed through (#46): the starter's
/// `INSTALL_DOCKER_LATEST_SH` (static CLI into the agent's `/home/node/.local` volume, so it
/// persists; a failure only warns, and curl's limits end a dropped or stalled download) and
/// `DOCKER_SOCK_INIT` (node joins the socket's group, a non-zero GID only; `chmod a+rw` when
/// node still cannot use it). The CLI is unpacked beside its place and renamed, under a lock,
/// so a cut-off download leaves no `docker`; one that does not run is replaced, never just
/// removed. The agent's own part then hands the whole volume to node.
fn socket() -> Vec<String> {
    let bin = "/home/node/.local/bin";
    let sock = DOCKER_SOCK;
    vec![
        format!("mkdir -p {bin}"),
        probe("has_docker", "", &format!("{bin}/docker")),
        format!("url={DOCKER_STATIC}"),
        "has_docker || (".into(),
        format!("  echo '{DOCKER_INSTALLING}'"),
        format!("  if cd {bin} && flock -x 9 && ! has_docker; then"),
        "    DVER=$(curl -4 -fsSL --connect-timeout 10 --max-time 30 $url 2>/dev/null | grep -oE 'docker-[0-9]+\\.[0-9]+\\.[0-9]+\\.tgz' | sed 's/docker-//;s/\\.tgz//' | sort -V | tail -1)".into(),
        format!("    [ -n \"$DVER\" ] || DVER={DOCKER_CLI_FALLBACK}"),
        "    if curl -4 -fsSL --connect-timeout 10 --speed-limit 1024 --speed-time 30 \"${url}docker-$DVER.tgz\" | tar xzO docker/docker >.docker && chmod 755 .docker && mv -f .docker docker; then".into(),
        format!("      echo \"[traygent] Docker CLI $DVER {DOCKER_INSTALLED_TAIL}\""),
        format!("    else rm -f .docker; echo '{DOCKER_INSTALL_FAILED}'; fi"),
        "  fi".into(),
        format!(") 9<{bin}"),
        format!("if [ -S {sock} ]; then"),
        format!("  DSG=$(ls -n {sock} | awk '{{print $4}}')"),
        "  case \"x$DSG\" in x|x0) ;; *)".into(),
        // groupadd refuses a GID that has a group already.
        "    groupadd -g \"$DSG\" hostdocker &>/dev/null".into(),
        "    DGN=$(getent group \"$DSG\" | cut -d: -f1)".into(),
        "    [ -z \"$DGN\" ] || usermod -aG \"$DGN\" node &>/dev/null;;".into(),
        "  esac".into(),
        format!("  runuser -u node -- sh -c 'test -r {sock} && test -w {sock}' || chmod a+rw {sock} 2>/dev/null"),
        format!("else echo '{NO_SOCKET}'; fi"),
    ]
}

/// The init script for the agent, LF line endings whatever the checkout uses; with
/// `socket` the Docker socket block ([`socket`]) runs first. The agent's own part opens with
/// the app language for the bundled scripts ([`LANG_VAR`]).
pub fn init_script(agent: AgentId, socket: bool) -> String {
    let lines = match agent {
        AgentId::Claude => claude(),
        AgentId::Opencode => opencode(),
        AgentId::Codex => codex(),
        AgentId::Antigravity => antigravity::init(),
    };
    let mut all = if socket { self::socket() } else { Vec::new() };
    all.push(format!("export {LANG_VAR}={}", i18n::current().id()));
    all.push(". /opt/traygent/install-gh.sh || exit 1".into());
    // Only the session user loads or executes tools from its writable cache.
    all.push("agent_path=/home/node/.local/bin:$PATH".into());
    all.push("if [ \"${TRAYGENT_MANAGE_NODE:-0}\" = 1 ]; then".into());
    all.push("  chown -h node:node /home/node/.local || exit 1".into());
    all.push(format!("  node_bin=$(runuser -u node -- /opt/traygent/prepare-node) || {{ echo '{NODE_FAILED}' >&2; exit 1; }}"));
    all.push("  agent_path=${node_bin:+$node_bin:}$agent_path".into());
    all.push("fi".into());
    all.extend(lines);
    // The indentation above is for the reader; the encoded start has a size limit.
    let all: Vec<&str> = all.iter().map(|line| line.trim_start()).collect();
    let mut script = all.join("\n");
    script.push('\n');
    script
}
