/*
 * The browser preview's agent catalog, in the snapshot's language. Values
 * follow docs/AGENT_RECIPES.md §5; Codex's models and the Antigravity entry
 * match src-tauri/src/catalog.rs in both languages (fixture.test.ts compares
 * them). Built anew for every language, as natively for every snapshot.
 */
import { textsIn } from './demoText';
import type {
  AgentCatalogEntry,
  Choice,
  Lang,
  PermissionChoice,
} from './types';

export function demoCatalog(lang: Lang): AgentCatalogEntry[] {
  const all = textsIn(lang);
  const text = all.demo.catalog;
  const standard = all.common.standard;
  const level = text.efforts;

  /** `default` (with the catalog's hint) plus the five levels. */
  const efforts = (hint: string): Choice[] => [
    { id: 'default', label: standard, hint },
    { id: 'low', label: level.low },
    { id: 'medium', label: level.medium },
    { id: 'high', label: level.high },
    { id: 'xhigh', label: level.xhigh },
    { id: 'max', label: level.max },
  ];

  /** The generic hints; an entry that mirrors Rust passes its own. */
  const hints: [ask: string, auto: string, bypass: string] = [
    text.hints.ask,
    text.hints.auto,
    text.hints.bypass,
  ];

  /** The bypass label follows each CLI: „Bypass“ (Claude Code) or „YOLO“. */
  const permissions = (
    bypass: string,
    [ask, auto, skip] = hints,
  ): PermissionChoice[] => [
    { id: 'ask', label: text.ask, hint: ask, danger: false },
    { id: 'auto', label: 'Auto', hint: auto, danger: false },
    { id: 'bypass', label: bypass, hint: skip, danger: true },
  ];

  const models = (
    hint: string,
    ...ids: [id: string, label: string, hint?: string][]
  ): Choice[] => [
    { id: 'default', label: standard, hint },
    ...ids.map(([id, label, hint]) =>
      hint ? { id, label, hint } : { id, label },
    ),
  ];

  return [
    {
      id: 'claude',
      label: 'Claude Code',
      models: models(
        text.claude.model,
        ['fable', 'Fable', text.claude.fable],
        ['opus', 'Opus'],
        ['sonnet', 'Sonnet'],
        ['haiku', 'Haiku', text.claude.haiku],
        ['opusplan', 'Opus Plan', text.claude.opusplan],
      ),
      freeModel: true,
      efforts: efforts(text.modelDefaultEffort),
      permissions: permissions('Bypass'),
      sessions: ['new', 'continue', 'resume'],
      environments: ['local', 'docker', 'cloud'],
      install: {
        command: 'irm https://claude.ai/install.ps1 | iex',
        docsUrl: 'https://code.claude.com/docs/en/setup',
        update: 'claude update',
        requires: text.claude.requires,
      },
      profiles: true,
    },
    {
      id: 'opencode',
      label: 'OpenCode',
      models: models(text.opencode.model),
      freeModel: true,
      efforts: efforts(text.opencode.effort),
      permissions: permissions('YOLO'),
      sessions: ['new', 'continue'],
      environments: ['local', 'docker'],
      install: {
        command: 'npm install -g @opencode/cli@latest',
        docsUrl: 'https://opencode.ai/v2/docs/',
        update: 'opencode upgrade',
        requires: text.opencode.requires,
      },
      profiles: false,
    },
    {
      id: 'codex',
      label: 'Codex',
      models: models(
        text.codex.model,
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
      efforts: efforts(text.codex.effort),
      permissions: permissions('YOLO'),
      sessions: ['new', 'continue', 'resume'],
      environments: ['local', 'docker', 'cloud'],
      install: {
        command: 'irm https://chatgpt.com/codex/install.ps1 | iex',
        docsUrl: 'https://github.com/openai/codex',
        update: 'codex update',
        requires: text.codex.requires,
      },
      profiles: false,
    },
    {
      id: 'antigravity',
      label: 'Antigravity',
      models: [
        {
          id: 'default',
          label: standard,
          hint: text.antigravity.model,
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
      efforts: efforts(text.modelDefaultEffort),
      permissions: permissions('Bypass', [
        text.antigravity.ask,
        text.antigravity.auto,
        text.antigravity.bypass,
      ]),
      sessions: ['new', 'continue'],
      environments: ['local', 'docker', 'cloud'],
      install: {
        command: 'irm https://antigravity.google/cli/install.ps1 | iex',
        docsUrl: 'https://antigravity.google/docs/cli/overview',
        update: 'agy update',
        requires: text.antigravity.requires,
      },
      profiles: false,
    },
  ];
}
