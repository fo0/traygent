import { resetAgent, resetCloud, resetDocker } from './draftReset';
import { toggleEnv } from './environments';
import { errorMessage } from './format';
import { t } from './i18n';
import { rebase, same } from './jsonValues';
import { emptyShare, type ShareKind } from './profileShare';
import { typedPorts } from './ports';
import { DEFAULT_PROFILE, newProfileProblem, profileId } from './profiles';
import {
  MAX_QUOTA_PROFILES,
  QUOTA_READ_DEFAULTS,
  quotaReadOn,
  shownQuotaProfiles,
  type QuotaMetric,
} from './quotaTypes';
import type { AgentId, AgentProfile, AppSettings, EnvId } from './types';
import { toggleAgent } from './shownAgents';
import { settingsProblems, type SettingsField } from './validation';

/** Saves settings at once (`save_settings`); rejects with the app-language message. */
type SaveNow = (settings: AppSettings) => Promise<AppSettings>;

/**
 * The staged settings of the „Agenten“, „Umgebung“, „GitHub“ and „Updates“
 * tabs. The fields edit `value`; „Speichern“ sends it whole (`save_settings`)
 * and commits the answer as the new baseline, „Abbrechen“ drops it with the
 * dialog. Adding a profile is the one immediate change (`addProfile`); it
 * moves the baseline under the staged edits. `labels` name the agents in the
 * messages that name one.
 */
export class SettingsDraft {
  /** The baseline: the settings as last saved. */
  saved: AppSettings;
  value: AppSettings;
  /** Typed in the „Standard-Ports“ field, not added yet; staged like it. */
  portText = $state('');
  readonly problems: Partial<Record<SettingsField, string>>;
  readonly dirty: boolean;
  readonly invalid: boolean;
  /** A new profile is being saved at once (`addProfile`). */
  adding = $state(false);
  /** „Speichern“ runs; set by the dialog. */
  saving = $state(false);
  /**
   * Codex Cloud environments „Environments abrufen“ renamed (id → the name
   * before), marked until „Speichern“ (ADR-0018).
   */
  cloudRenamed = $state<Record<string, string>>({});

  constructor(
    settings: AppSettings,
    labels: Partial<Record<AgentId, string>> = {},
  ) {
    this.saved = $state.raw(settings);
    this.value = $state(structuredClone(settings));
    this.problems = $derived.by(() => {
      const problems = settingsProblems(this.value, labels);
      const typed = typedPorts(this.value.docker.ports, this.portText).problem;
      return typed ? { ...problems, 'docker.ports': typed } : problems;
    });
    this.dirty = $derived(
      !!this.portText.trim() || !same($state.snapshot(this.value), this.saved),
    );
    this.invalid = $derived(Object.keys(this.problems).length > 0);
  }

  problem(field: SettingsField) {
    return this.problems[field] ?? '';
  }

  /** Whether a field of this group is invalid, e.g. `docker`, or the field itself. */
  invalidIn(
    group:
      'app' | 'agents' | 'docker' | 'environments' | 'shownAgents' | 'github',
  ) {
    return Object.keys(this.problems).some(
      (field) => field === group || field.startsWith(`${group}.`),
    );
  }

  /** Docker's settings and probes are in view while the staged list shows Docker. */
  get dockerInView() {
    return this.value.environments.includes('docker');
  }

  /**
   * Shows or hides one environment. Hiding Docker resets each invalid Docker
   * field to its saved value and keeps the valid edits staged, so a hidden
   * field never blocks „Speichern“ and nothing half-typed is saved. The
   * default ports are one field: a list with a conflict resets as a whole;
   * a typed port joins it when valid and is dropped otherwise.
   * Hiding Cloud does the same for the staged Codex Cloud list.
   */
  toggleEnv(env: EnvId, on: boolean) {
    toggleEnv(this.value, env, on);
    if (env === 'docker' && !on) {
      this.value.docker.ports = this.current().docker.ports;
      this.portText = '';
      resetDocker(this.value, this.saved, this.problems);
    }
    if (
      env === 'cloud' &&
      !on &&
      resetCloud(this.value, this.saved, this.problems)
    )
      this.cloudRenamed = {};
  }

  /** Cloud's settings are in view while the staged list shows Cloud. */
  get cloudInView() {
    return this.value.environments.includes('cloud');
  }

  /**
   * Shows or hides one agent (#132). Hiding it resets each of its invalid
   * fields to the saved value and keeps the valid edits staged, like Docker.
   */
  toggleAgent(agent: AgentId, on: boolean) {
    toggleAgent(this.value, agent, on);
    if (!on) resetAgent(this.value, this.saved, this.problems, agent);
  }

  /** An add or „Speichern“ runs: the other one waits. */
  get busy() {
    return this.adding || this.saving;
  }

  /**
   * Adds one more profile of `agent` from a typed name at once (#37), its id
   * derived (`profiles.ts → profileId`): `save` gets the saved baseline plus
   * the new profile, never the other staged edits, and the answer becomes
   * the baseline (`adopt`). A name whose id the baseline still holds (a
   * staged removal) brings that profile back instead, without a save.
   * Resolves to why it was refused, `''` when added, null while busy.
   */
  async addProfile(
    agent: AgentId,
    name: string,
    save: SaveNow,
  ): Promise<string | null> {
    if (this.busy) return null;
    const label = name.trim();
    const problem = newProfileProblem(label, this.value.profiles[agent] ?? []);
    if (problem) return problem;
    const profile = { id: profileId(label), label };
    const stored = this.saved.profiles?.[agent] ?? [];
    const kept = stored.find((item) => item.id === profile.id);
    if (kept) {
      this.#restore(agent, { ...kept, label });
      return '';
    }
    // Only a staged removal or rename hides a clash with the baseline.
    const clash = newProfileProblem(label, stored);
    if (clash) return t().appSettings.saveFirst(clash);
    const base = structuredClone(this.saved);
    base.profiles = { ...base.profiles, [agent]: [...stored, profile] };
    this.adding = true;
    try {
      this.adopt(await save(base), agent, profile.id);
      return '';
    } catch (cause) {
      return errorMessage(cause);
    } finally {
      this.adding = false;
    }
  }

  /**
   * Takes the answer of an immediate save as the new baseline and keeps
   * every staged edit staged (`rebase`); the profile `id` of `agent` the
   * answer added joins the staged list, so the add alone never makes the
   * draft dirty.
   */
  adopt(settings: AppSettings, agent: AgentId, id: string) {
    const value = rebase(this.saved, settings, $state.snapshot(this.value));
    const added = settings.profiles?.[agent]?.find((item) => item.id === id);
    const list = (value.profiles[agent] ??= []);
    if (added && !list.some((item) => item.id === id)) list.push({ ...added });
    this.saved = settings;
    this.value = value;
  }

  /**
   * Undoes a staged removal: the saved entry, mark included, at its saved
   * place with the typed name; the saved default too when it was this one.
   */
  #restore(agent: AgentId, profile: AgentProfile) {
    const order = (this.saved.profiles?.[agent] ?? []).map((item) => item.id);
    const place = (item: AgentProfile) => {
      const index = order.indexOf(item.id);
      return index < 0 ? order.length : index;
    };
    const list = [...(this.value.profiles[agent] ?? []), profile];
    this.value.profiles[agent] = list.sort((a, b) => place(a) - place(b));
    // The removal moved a saved default to „Standard“; it comes back too.
    if (
      this.saved.agentProfile?.[agent] === profile.id &&
      (this.value.agentProfile[agent] ?? DEFAULT_PROFILE) === DEFAULT_PROFILE
    )
      this.value.agentProfile[agent] = profile.id;
    // So does its saved place in the quota tile, while there is room: the
    // staged list itself, as the start profile already counts as shown.
    const saved = this.saved.quotaProfiles?.[agent] ?? [];
    const shown = this.value.quotaProfiles?.[agent];
    const rank = (id: string) =>
      saved.includes(id) ? saved.indexOf(id) : saved.length;
    if (
      shown &&
      shown.length < MAX_QUOTA_PROFILES &&
      saved.includes(profile.id) &&
      !shown.includes(profile.id)
    )
      this.value.quotaProfiles![agent] = [...shown, profile.id].sort(
        (a, b) => rank(a) - rank(b),
      );
  }

  /**
   * Stages a removal; a removed default profile falls back to „Standard“.
   * With the last one gone the shared names are hidden: valid edits stay
   * staged, an invalid list goes back to its saved value, so a hidden field
   * never blocks „Speichern“ (like hiding Docker).
   */
  removeProfile(agent: AgentId, id: string) {
    const list = this.value.profiles[agent] ?? [];
    this.value.profiles[agent] = list.filter((profile) => profile.id !== id);
    if (this.value.agentProfile[agent] === id)
      this.value.agentProfile[agent] = DEFAULT_PROFILE;
    const shown = this.value.quotaProfiles?.[agent];
    if (shown?.includes(id))
      this.value.quotaProfiles![agent] = shown.filter((item) => item !== id);
    if (this.value.profiles[agent].length) return;
    for (const kind of ['dirs', 'files'] as const)
      if (this.problem(`agents.${agent}.share.${kind}`))
        this.setShare(agent, kind, [
          ...(this.saved.profileShare?.[agent]?.[kind] ?? []),
        ]);
  }

  /** Stages the enabled quota bars in their display order. */
  setQuotaBars(agent: AgentId, bars: QuotaMetric[]) {
    // Restoring the implicit weekly default of an older snapshot also clears its dirty flag.
    if (
      !this.saved.quotaBars?.[agent] &&
      bars.length === 1 &&
      bars[0] === 'week'
    ) {
      if (this.value.quotaBars) delete this.value.quotaBars[agent];
      if (
        !this.saved.quotaBars &&
        !Object.keys(this.value.quotaBars ?? {}).length
      )
        delete this.value.quotaBars;
      return;
    }
    (this.value.quotaBars ??= {})[agent] = bars;
  }

  /**
   * Stages the agent's quota read switch. The record is always written whole,
   * so the save never leaves another agent to a type default.
   */
  setQuotaRead(agent: AgentId, on: boolean) {
    const reads = { ...QUOTA_READ_DEFAULTS };
    for (const id of Object.keys(reads) as AgentId[])
      reads[id] = id === agent ? on : quotaReadOn(this.value, id);
    // Back at an older snapshot's implicit defaults: nothing staged.
    if (
      !this.saved.quotaReads &&
      (Object.keys(reads) as AgentId[]).every(
        (id) => reads[id] === quotaReadOn(this.saved, id),
      )
    ) {
      delete this.value.quotaReads;
      return;
    }
    this.value.quotaReads = reads;
  }

  /** The quota tile's profiles of `agent` as staged; the default profile starts. */
  quotaProfiles(agent: AgentId): string[] {
    return shownQuotaProfiles(this.value, agent, ...this.#tile(agent));
  }

  /** The start profile and the staged profile order of `agent`. */
  #tile(agent: AgentId): [string, string[]] {
    const ids = (this.value.profiles[agent] ?? []).map((item) => item.id);
    return [
      this.value.agentProfile[agent] ?? DEFAULT_PROFILE,
      [DEFAULT_PROFILE, ...ids],
    ];
  }

  /**
   * Stages whether profile `id` of `agent` shows in the quota tile (#94),
   * refused past `MAX_QUOTA_PROFILES`. Saved as shown, so the start profile
   * stays when the default changes; back at the baseline, nothing staged.
   */
  setQuotaProfile(agent: AgentId, id: string, show: boolean) {
    const shown = this.quotaProfiles(agent);
    if (show === shown.includes(id)) return;
    if (show && shown.length >= MAX_QUOTA_PROFILES) return;
    const next = show ? [...shown, id] : shown.filter((item) => item !== id);
    const tile = this.#tile(agent);
    const saved = this.saved.quotaProfiles?.[agent];
    const back = same(
      shownQuotaProfiles({ quotaProfiles: { [agent]: next } }, agent, ...tile),
      shownQuotaProfiles(this.saved, agent, ...tile),
    );
    if (!back || saved) {
      (this.value.quotaProfiles ??= {})[agent] = back ? [...saved!] : next;
      return;
    }
    const rest = this.value.quotaProfiles ?? {};
    delete rest[agent];
    if (!this.saved.quotaProfiles && !Object.keys(rest).length)
      delete this.value.quotaProfiles;
  }

  /** Stages the extra shared folders or files of `agent`. */
  setShare(agent: AgentId, kind: ShareKind, names: string[]) {
    this.value.profileShare ??= {} as AppSettings['profileShare'];
    (this.value.profileShare[agent] ??= emptyShare())[kind] = names;
  }

  /** A plain copy for `save_settings`, the typed port added when valid. */
  current(): AppSettings {
    const value = $state.snapshot(this.value);
    value.docker.ports = typedPorts(value.docker.ports, this.portText).list;
    return value;
  }

  commit(settings: AppSettings) {
    this.cloudRenamed = {};
    this.portText = '';
    this.saved = settings;
    this.value = structuredClone(settings);
  }
}
