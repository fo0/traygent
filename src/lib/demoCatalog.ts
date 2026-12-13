/*
 * The browser preview's agent catalog. Values follow docs/AGENT_RECIPES.md §5;
 * Codex's models and the Antigravity entry match src-tauri/src/catalog.rs
 * (fixture.test.ts compares them).
 */
import type { AgentCatalogEntry, Choice, PermissionChoice } from './types';

/** `default` (with the catalog's hint) plus the five levels. */
const efforts = (hint: string): Choice[] => [
  { id: 'default', label: 'Standard', hint },
  { id: 'low', label: 'Niedrig' },
  { id: 'medium', label: 'Mittel' },
  { id: 'high', label: 'Hoch' },
  { id: 'xhigh', label: 'Sehr hoch' },
  { id: 'max', label: 'Maximal' },
];

/** The generic hints; an entry that mirrors Rust passes its own. */
const HINTS: [ask: string, auto: string, bypass: string] = [
  'Fragt vor Änderungen und Befehlen',
  'Erlaubt sichere Schritte selbst',
  'Überspringt jede Rückfrage',
];

/** The bypass label follows each CLI: „Bypass“ (Claude Code) or „YOLO“. */
const permissions = (
  bypass: string,
  [ask, auto, skip] = HINTS,
): PermissionChoice[] => [
  { id: 'ask', label: 'Nachfragen', hint: ask, danger: false },
  { id: 'auto', label: 'Auto', hint: auto, danger: false },
  { id: 'bypass', label: bypass, hint: skip, danger: true },
];

const models = (
  hint: string,
  ...ids: [id: string, label: string, hint?: string][]
): Choice[] => [
  { id: 'default', label: 'Standard', hint },
  ...ids.map(([id, label, hint]) =>
    hint ? { id, label, hint } : { id, label },
  ),
];

export const DEMO_CATALOG: AgentCatalogEntry[] = [
  {
    id: 'claude',
    label: 'Claude Code',
    models: models(
      'Ohne --model: Standard des Kontos',
      ['fable', 'Fable', 'Für die schwersten, längsten Aufgaben'],
      ['opus', 'Opus'],
      ['sonnet', 'Sonnet'],
      ['haiku', 'Haiku', 'Schnell und günstig'],
      ['opusplan', 'Opus Plan', 'Opus beim Planen, sonst Sonnet'],
    ),
    freeModel: true,
    efforts: efforts('Ohne --effort: Standard des Modells'),
    permissions: permissions('Bypass'),
    sessions: ['new', 'continue', 'resume'],
    environments: ['local', 'docker', 'cloud'],
    install: {
      command: 'irm https://claude.ai/install.ps1 | iex',
      docsUrl: 'https://code.claude.com/docs/en/setup',
      update: 'claude update',
      requires: 'Git for Windows empfohlen',
    },
    profiles: true,
  },
  {
    id: 'opencode',
    label: 'OpenCode',
    models: models(
      'Aus der OpenCode-Konfiguration; eigenes Modell als provider/model (opencode models)',
    ),
    freeModel: true,
    efforts: efforts('Nur mit gewähltem Modell (Modell-Variante)'),
    permissions: permissions('YOLO'),
    sessions: ['new', 'continue'],
    environments: ['local', 'docker'],
    install: {
      command: 'npm install -g @opencode/cli@latest',
      docsUrl: 'https://opencode.ai/v2/docs/',
      update: 'opencode upgrade',
      requires: 'Node.js und npm',
    },
    profiles: false,
  },
  {
    id: 'codex',
    label: 'Codex',
    models: models(
      'Ohne -m: Standard aus Konto und Konfiguration',
      ['gpt-6.2-sol', 'gpt-6.2-sol'],
      ['gpt-6.2-astra', 'gpt-6.2-astra'],
      ['gpt-6.1-terra', 'gpt-6.1-terra'],
      ['gpt-6.1-sol', 'gpt-6.1-sol'],
      ['gpt-6-astra', 'gpt-6-astra'],
      ['gpt-6-sol', 'gpt-6-sol'],
      ['gpt-6-luna', 'gpt-6-luna'],
      ['gpt-5.6-sol', 'gpt-5.6-sol'],
      ['gpt-5.6-terra', 'gpt-5.6-terra'],
      ['gpt-5.6-luna', 'gpt-5.6-luna'],
      ['gpt-5.5', 'gpt-5.5'],
    ),
    freeModel: true,
    efforts: efforts('Ohne model_reasoning_effort: Standard des Modells'),
    permissions: permissions('YOLO'),
    sessions: ['new', 'continue', 'resume'],
    environments: ['local', 'docker', 'cloud'],
    install: {
      command: 'irm https://chatgpt.com/codex/install.ps1 | iex',
      docsUrl: 'https://github.com/openai/codex',
      update: 'codex update',
      requires: 'Windows 10 1809 oder neuer',
    },
    profiles: false,
  },
  {
    id: 'antigravity',
    label: 'Antigravity',
    models: [
      {
        id: 'default',
        label: 'Standard',
        hint: 'Ohne --model: Standard aus Konto und Einstellungen; eigenes Modell als Slug (agy models)',
      },
      {
        id: 'gemini-4-neon',
        label: 'Gemini 4 Neon',
        efforts: ['low', 'medium', 'high', 'xhigh'],
      },
      {
        id: 'gemini-4-carbon',
        label: 'Gemini 4 Carbon',
        efforts: ['low', 'medium', 'high'],
      },
      {
        id: 'gemini-4-hydrogen',
        label: 'Gemini 4 Hydrogen',
        efforts: ['low', 'medium', 'high', 'xhigh'],
      },
      {
        id: 'gemini-pro-orchestrator-neon',
        label: 'Orchestrator (Neon)',
        efforts: [],
      },
      {
        id: 'gemini-pro-orchestrator',
        label: 'Orchestrator (Carbon)',
        efforts: [],
      },
      {
        id: 'gemini-pro-orchestrator-argon',
        label: 'Orchestrator (Argon)',
        efforts: [],
      },
      {
        id: 'claude-opus-5-5',
        label: 'Claude Opus 5.5',
        efforts: ['low', 'medium', 'high'],
      },
      {
        id: 'claude-sonnet-5-5',
        label: 'Claude Sonnet 5.5',
        efforts: ['low', 'medium', 'high'],
      },
    ],
    freeModel: true,
    efforts: efforts('Ohne --effort: Standard des Modells'),
    permissions: permissions('Bypass', [
      'Standardmodus: fragt vor Änderungen und Befehlen',
      'Übernimmt Dateiänderungen ohne Rückfrage, fragt vor Befehlen',
      'Überspringt alle Rückfragen',
    ]),
    sessions: ['new', 'continue'],
    environments: ['local', 'docker', 'cloud'],
    install: {
      command: 'irm https://antigravity.google/cli/install.ps1 | iex',
      docsUrl: 'https://antigravity.google/docs/cli/overview',
      update: 'agy update',
      requires: 'Google-AI-Abo (Free, Plus, Pro, Ultra), kein Workspace-Konto',
    },
    profiles: false,
  },
];
