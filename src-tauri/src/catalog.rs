//! The static agent catalog (docs/AGENT_RECIPES.md §1–§5): labels, choices, install commands.
use crate::i18n::Text;
use crate::models::{
    AgentCatalogEntry, AgentId, Choice, EnvId, InstallInfo, PermissionChoice, PermissionId,
    SessionMode,
};

/// A catalog text in the current language; the catalog is built anew for every snapshot.
fn tx(en: &'static str, de: &'static str) -> &'static str {
    Text::new(en, de).get()
}

const STANDARD: Text = Text::new("Default", "Standard");
const MODEL_DEFAULT_EFFORT: Text = Text::new(
    "Without --effort: the model default",
    "Ohne --effort: Standard des Modells",
);
const SKIPS_ALL_PROMPTS: Text = Text::new("Skips every prompt", "Überspringt alle Rückfragen");

/// Codex 0.170.0 models (`codex debug models --bundled`, visibility `list`, by priority).
const CODEX_MODELS: [&str; 11] = [
    "gpt-6.2-sol",
    "gpt-6.2-astra",
    "gpt-6.1-terra",
    "gpt-6.1-sol",
    "gpt-6-astra",
    "gpt-6-sol",
    "gpt-6-luna",
    "gpt-5.6-sol",
    "gpt-5.6-terra",
    "gpt-5.6-luna",
    "gpt-5.5",
];

pub fn catalog() -> Vec<AgentCatalogEntry> {
    catalog_with(None)
}

pub fn catalog_with(antigravity_models: Option<&[Choice]>) -> Vec<AgentCatalogEntry> {
    AgentId::ALL
        .into_iter()
        .map(|agent| match agent {
            AgentId::Antigravity => antigravity_with(antigravity_models),
            _ => entry(agent),
        })
        .collect()
}

pub fn entry(agent: AgentId) -> AgentCatalogEntry {
    match agent {
        AgentId::Claude => claude(),
        AgentId::Opencode => opencode(),
        AgentId::Codex => codex(),
        AgentId::Antigravity => antigravity(),
    }
}

fn choice(id: &str, label: &str, hint: Option<&str>) -> Choice {
    Choice {
        id: id.into(),
        label: label.into(),
        hint: hint.map(Into::into),
        efforts: None,
    }
}

fn choice_with_efforts(id: &str, label: &str, hint: Option<&str>, efforts: &[&str]) -> Choice {
    Choice {
        id: id.into(),
        label: label.into(),
        hint: hint.map(Into::into),
        efforts: Some(efforts.iter().map(|s| (*s).into()).collect()),
    }
}

/// `default` plus the five levels every agent understands.
fn efforts(default_hint: &str) -> Vec<Choice> {
    vec![
        choice("default", STANDARD.get(), Some(default_hint)),
        choice("low", tx("Low", "Niedrig"), None),
        choice("medium", tx("Medium", "Mittel"), None),
        choice("high", tx("High", "Hoch"), None),
        choice("xhigh", tx("Very high", "Sehr hoch"), None),
        choice("max", tx("Maximum", "Maximal"), None),
    ]
}

/// Ask · Auto · bypass; the bypass choice carries the agent's own name for it.
fn permissions(bypass_label: &str, [ask, auto, bypass]: [&str; 3]) -> Vec<PermissionChoice> {
    let permission = |id, label: &str, hint: &str, danger| PermissionChoice {
        id,
        label: label.into(),
        hint: hint.into(),
        danger,
    };
    vec![
        permission(PermissionId::Ask, tx("Ask", "Nachfragen"), ask, false),
        permission(PermissionId::Auto, "Auto", auto, false),
        permission(PermissionId::Bypass, bypass_label, bypass, true),
    ]
}

fn claude() -> AgentCatalogEntry {
    AgentCatalogEntry {
        id: AgentId::Claude,
        label: AgentId::Claude.label().into(),
        models: vec![
            choice(
                "default",
                STANDARD.get(),
                Some(tx(
                    "Without --model: the account default",
                    "Ohne --model: Standard des Kontos",
                )),
            ),
            choice(
                "fable",
                "Fable 5.2",
                Some(tx(
                    "For the hardest, longest tasks",
                    "Für die schwersten, längsten Aufgaben",
                )),
            ),
            choice("opus", "Opus 5.5", None),
            choice("sonnet", "Sonnet 5.5", None),
            choice(
                "haiku",
                "Haiku 5.5",
                Some(tx("Fast and low-cost", "Schnell und günstig")),
            ),
            choice(
                "opusplan",
                "Opus Plan",
                Some(tx(
                    "Opus while planning, Sonnet otherwise",
                    "Opus beim Planen, sonst Sonnet",
                )),
            ),
        ],
        free_model: true,
        efforts: efforts(MODEL_DEFAULT_EFFORT.get()),
        // Claude Code calls this mode `bypassPermissions`.
        permissions: permissions(
            "Bypass",
            [
                tx(
                    "Asks before changes and commands",
                    "Fragt vor Änderungen und Befehlen",
                ),
                tx(
                    "Auto mode: safe steps without asking",
                    "Auto-Modus: sichere Schritte ohne Rückfrage",
                ),
                SKIPS_ALL_PROMPTS.get(),
            ],
        ),
        sessions: vec![SessionMode::New, SessionMode::Continue, SessionMode::Resume],
        environments: vec![EnvId::Local, EnvId::Docker, EnvId::Cloud],
        install: InstallInfo {
            command: "irm https://claude.ai/install.ps1 | iex".into(),
            docs_url: "https://code.claude.com/docs/en/setup".into(),
            update: Some("claude update".into()),
            requires: Some(tx("Git for Windows recommended", "Git for Windows empfohlen").into()),
        },
        profiles: crate::profiles::recipe(AgentId::Claude).is_some(),
    }
}

fn opencode() -> AgentCatalogEntry {
    AgentCatalogEntry {
        id: AgentId::Opencode,
        label: AgentId::Opencode.label().into(),
        models: vec![choice(
            "default",
            STANDARD.get(),
            Some(tx(
                "From the OpenCode configuration; your own model as provider/model (opencode models)",
                "Aus der OpenCode-Konfiguration; eigenes Modell als provider/model (opencode models)",
            )),
        )],
        free_model: true,
        efforts: efforts(tx(
            "Only with a chosen model (model variant)",
            "Nur mit gewähltem Modell (Modell-Variante)",
        )),
        permissions: permissions(
            "YOLO",
            [
                tx(
                    "Rules from the OpenCode configuration",
                    "Regeln aus der OpenCode-Konfiguration",
                ),
                tx(
                    "Approves everything not explicitly denied",
                    "Genehmigt alles, was nicht ausdrücklich verboten ist",
                ),
                tx(
                    "Allows every action without asking",
                    "Erlaubt jede Aktion ohne Rückfrage",
                ),
            ],
        ),
        sessions: vec![SessionMode::New, SessionMode::Continue],
        environments: vec![EnvId::Local, EnvId::Docker],
        install: InstallInfo {
            command: "npm install -g @opencode/cli@latest".into(),
            docs_url: "https://opencode.ai/v2/docs/".into(),
            update: Some("opencode upgrade".into()),
            requires: Some("Node.js + npm".into()),
        },
        profiles: crate::profiles::recipe(AgentId::Opencode).is_some(),
    }
}

fn codex() -> AgentCatalogEntry {
    let mut models = vec![choice(
        "default",
        STANDARD.get(),
        Some(tx(
            "Without -m: the default of account and configuration",
            "Ohne -m: Standard aus Konto und Konfiguration",
        )),
    )];
    models.extend(CODEX_MODELS.iter().map(|slug| choice(slug, slug, None)));
    AgentCatalogEntry {
        id: AgentId::Codex,
        label: AgentId::Codex.label().into(),
        models,
        free_model: true,
        efforts: efforts(tx(
            "Without model_reasoning_effort: the model default",
            "Ohne model_reasoning_effort: Standard des Modells",
        )),
        // Codex's `--yolo` alias.
        permissions: permissions(
            "YOLO",
            [
                tx(
                    "Read-only locally, changes after asking; in Docker Codex asks only when needed",
                    "Lokal nur lesen, Änderungen nach Rückfrage; in Docker fragt Codex nur bei Bedarf",
                ),
                tx(
                    "Automatic review, writes in the working folder",
                    "Automatische Prüfung, schreibt im Arbeitsordner",
                ),
                tx(
                    "No prompts and no sandbox",
                    "Ohne Rückfragen und ohne Sandbox",
                ),
            ],
        ),
        sessions: vec![SessionMode::New, SessionMode::Continue, SessionMode::Resume],
        environments: vec![EnvId::Local, EnvId::Docker, EnvId::Cloud],
        install: InstallInfo {
            command: "irm https://chatgpt.com/codex/install.ps1 | iex".into(),
            docs_url: "https://github.com/openai/codex".into(),
            update: Some("codex update".into()),
            requires: Some(tx("Windows 10 1809+ with winget", "Windows 10 1809+ mit winget").into()),
        },
        profiles: crate::profiles::recipe(AgentId::Codex).is_some(),
    }
}

fn antigravity() -> AgentCatalogEntry {
    antigravity_with(None)
}

const ANTIGRAVITY_EFFORTS: [(&str, &str); 5] = [
    ("low", "(Low)"),
    ("medium", "(Medium)"),
    ("high", "(High)"),
    ("xhigh", "(XHigh)"),
    ("max", "(Max)"),
];

/// Parses `agy models` stdout (`<slug>\t<Display Name>`) into grouped base choices with
/// per-model supported reasoning effort levels. Variant suffixes `-<effort>` / `(<Effort>)`
/// collapse onto their base slug while preserving first-seen order; models without variants
/// keep `efforts: Some(vec![])` (fixed reasoning budget, e.g. Orchestrator).
pub fn parse_antigravity_models(stdout: &str) -> Vec<Choice> {
    let mut order: Vec<String> = Vec::new();
    let mut labels: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let mut efforts_by_slug: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();
    for line in stdout.lines() {
        let Some((slug_raw, label_raw)) = line.trim().split_once('\t') else {
            continue;
        };
        let slug = slug_raw.trim();
        let label = label_raw.trim();
        if slug.is_empty() || label.is_empty() || !crate::settings::is_slug(slug) {
            continue;
        }
        let mut matched = None;
        let slug_lower = slug.to_ascii_lowercase();
        let label_lower = label.to_ascii_lowercase();
        for (effort, suffix) in ANTIGRAVITY_EFFORTS {
            let slug_suffix = format!("-{effort}");
            let label_suffix = format!(" {}", suffix.to_ascii_lowercase());
            if slug_lower.ends_with(&slug_suffix) && label_lower.ends_with(&label_suffix) {
                let base_slug = &slug[..slug.len() - slug_suffix.len()];
                let base_label = label[..label.len() - label_suffix.len()].trim_end();
                if !base_slug.is_empty()
                    && !base_label.is_empty()
                    && crate::settings::is_slug(base_slug)
                {
                    matched = Some((base_slug.to_string(), base_label.to_string(), effort));
                }
                break;
            }
        }
        match matched {
            Some((base_slug, base_label, effort)) => {
                if !labels.contains_key(&base_slug) {
                    order.push(base_slug.clone());
                    labels.insert(base_slug.clone(), base_label);
                }
                let list = efforts_by_slug.entry(base_slug).or_default();
                if !list.iter().any(|existing| existing == effort) {
                    list.push(effort.to_string());
                }
            }
            None => {
                let key = slug.to_string();
                if !labels.contains_key(&key) {
                    order.push(key.clone());
                    labels.insert(key.clone(), label.to_string());
                }
                efforts_by_slug.entry(key).or_default();
            }
        }
    }
    order
        .into_iter()
        .map(|id| {
            let label = labels.remove(&id).unwrap_or_else(|| id.clone());
            let raw = efforts_by_slug.remove(&id).unwrap_or_default();
            let ordered: Vec<String> = ANTIGRAVITY_EFFORTS
                .iter()
                .map(|(effort, _)| *effort)
                .filter(|effort| raw.iter().any(|item| item == effort))
                .map(str::to_string)
                .collect();
            Choice {
                id,
                label,
                hint: None,
                efforts: Some(ordered),
            }
        })
        .collect()
}

fn antigravity_with(live_models: Option<&[Choice]>) -> AgentCatalogEntry {
    let mut models = vec![choice(
        "default",
        STANDARD.get(),
        Some(tx(
            "Without --model: the default of account and settings; your own model as a slug (agy models)",
            "Ohne --model: Standard aus Konto und Einstellungen; eigenes Modell als Slug (agy models)",
        )),
    )];
    if let Some(live) = live_models.filter(|list| !list.is_empty()) {
        models.extend(live.iter().cloned());
    } else {
        models.extend([
            choice_with_efforts(
                "gemini-4-neon",
                "Gemini 4 Neon",
                None,
                &["low", "medium", "high", "xhigh"],
            ),
            choice_with_efforts(
                "gemini-4-carbon",
                "Gemini 4 Carbon",
                None,
                &["low", "medium", "high"],
            ),
            choice_with_efforts(
                "gemini-4-hydrogen",
                "Gemini 4 Hydrogen",
                None,
                &["low", "medium", "high", "xhigh"],
            ),
            choice_with_efforts(
                "gemini-pro-orchestrator-neon",
                "Orchestrator (Neon)",
                None,
                &[],
            ),
            choice_with_efforts(
                "gemini-pro-orchestrator",
                "Orchestrator (Carbon)",
                None,
                &[],
            ),
            choice_with_efforts(
                "gemini-pro-orchestrator-argon",
                "Orchestrator (Argon)",
                None,
                &[],
            ),
            choice_with_efforts(
                "claude-opus-5-5",
                "Claude Opus 5.5",
                None,
                &["low", "medium", "high"],
            ),
            choice_with_efforts(
                "claude-sonnet-5-5",
                "Claude Sonnet 5.5",
                None,
                &["low", "medium", "high"],
            ),
        ]);
    }
    AgentCatalogEntry {
        id: AgentId::Antigravity,
        label: AgentId::Antigravity.label().into(),
        // Model slugs depend on the account (`agy models`); display names do not work.
        models,
        free_model: true,
        efforts: efforts(MODEL_DEFAULT_EFFORT.get()),
        // Ask = no flag, Auto = `--mode accept-edits`, Bypass = `--dangerously-skip-permissions`.
        permissions: permissions(
            "Bypass",
            [
                tx(
                    "Default mode: asks before changes and commands",
                    "Standardmodus: fragt vor Änderungen und Befehlen",
                ),
                tx(
                    "Accepts file changes without asking, asks before commands",
                    "Übernimmt Dateiänderungen ohne Rückfrage, fragt vor Befehlen",
                ),
                SKIPS_ALL_PROMPTS.get(),
            ],
        ),
        // The resume picker is the TUI's `/resume` only; no CLI flag opens it.
        sessions: vec![SessionMode::New, SessionMode::Continue],
        environments: vec![EnvId::Local, EnvId::Docker, EnvId::Cloud],
        install: InstallInfo {
            command: "irm https://antigravity.google/cli/install.ps1 | iex".into(),
            docs_url: "https://antigravity.google/docs/cli/overview".into(),
            update: Some("agy update".into()),
            requires: Some(
                tx(
                    "Google AI plan (Free, Plus, Pro, Ultra), no Workspace account",
                    "Google-AI-Abo (Free, Plus, Pro, Ultra), kein Workspace-Konto",
                )
                .into(),
            ),
        },
        profiles: crate::profiles::recipe(AgentId::Antigravity).is_some(),
    }
}

#[cfg(test)]
mod tests;
