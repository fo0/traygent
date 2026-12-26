import { catalogEntry, nextPermission, sentOptions } from './agents';
import {
  cloudOptions,
  cloudSessions,
  cloudStart,
  defaultCloudEnv,
} from './cloudStart';
import { STANDARD_ENVIRONMENT } from './codexCloud';
import { fittedOptions, followedOptions } from './composerOptions';
import type { ProjectMove } from './devDriveActions.svelte';
import { shownEnv, shownEnvs } from './environments';
import { isBelow } from './folderPath';
import { rebase, same } from './jsonValues';
import {
  DEFAULT_PROFILE,
  agentProfiles,
  defaultProfile,
  knownProfile,
  profilesApply,
} from './profiles';
import { typedPorts } from './ports';
import { shownAgent, shownAgents } from './shownAgents';
import { classifyTarget, repoLabel, type Target } from './target';
import type {
  AgentId,
  AppSettings,
  EnvId,
  LaunchOptions,
  LaunchRequest,
  SessionMode,
  Snapshot,
} from './types';

/** Before the first snapshot: the native default options. */
const FALLBACK: LaunchOptions = {
  model: 'default',
  effort: 'default',
  permission: 'auto',
  extraArgs: '',
};

/**
 * The „Neue Session“ form. It starts from the saved defaults (agent,
 * environment, the agent's options) and the newest recent target; what the
 * user changes here applies to the next start only and never to the defaults.
 * Its agent and environment are always ones the settings show
 * (`shownAgents.ts`, `environments.ts`).
 */
export class Composer {
  agent = $state<AgentId>('claude');
  env = $state<EnvId>('local');
  /** The field text: a folder, a repository or search text (`target`). */
  folder = $state('');
  options = $state<LaunchOptions>({ ...FALLBACK });
  /** Per start only; back to `new` after every start and agent change. */
  session = $state<SessionMode>('new');
  /**
   * Published ports, sent with a Docker start only; from the saved Docker
   * defaults, back to them after every start.
   */
  ports = $state<string[]>([]);
  /** Typed in the „Ports“ field, not added yet; a start takes it along. */
  portText = $state('');
  /**
   * The agent's profile, initialized from its saved default and reset
   * after every start and agent change.
   */
  profile = $state(DEFAULT_PROFILE);
  /** The cloud prompt (Cloud only); kept across agents, cleared by a start. */
  prompt = $state('');
  /**
   * The Codex Cloud environment id, `''` for „Standard“; from the saved
   * default, back to it after every start and agent change, like `profile`.
   */
  cloudEnvironment = $state(STANDARD_ENVIRONMENT);
  /**
   * The letter of the Dev Drive the next Local start uses, `''` for none
   * (ADR-0023); never set by itself, back to none after every start.
   */
  devDrive = $state('');
  /** The snapshot the form follows; null until the first one. */
  #snapshot = $state.raw<Snapshot | null>(null);
  /** Counts `resetOptions`: a settling start sees one that came since. */
  #resets = 0;
  /** Counts `cyclePermission`: a permission touched since a press stays. */
  #cycles = 0;

  get ready() {
    return this.#snapshot !== null;
  }

  /**
   * Follows the snapshot: the first one initialises the form; a later one
   * applies only defaults that changed (a saved settings dialog) and keeps
   * every other choice.
   */
  sync(snapshot: Snapshot) {
    const previous = this.#snapshot?.settings;
    this.#snapshot = snapshot;
    const settings = snapshot.settings;
    if (!previous) {
      this.agent = shownAgent(settings.defaultAgent, settings);
      this.env = shownEnv(settings.defaultEnv, settings.environments);
      this.resetOptions();
      this.resetPorts();
      return;
    }
    if (settings.defaultAgent !== previous.defaultAgent)
      this.agent = settings.defaultAgent;
    // A saved settings dialog may have hidden the selected agent.
    const hidden = !shownAgents(settings.shownAgents).includes(this.agent);
    this.agent = shownAgent(this.agent, settings);
    if (settings.defaultEnv !== previous.defaultEnv)
      this.env = settings.defaultEnv;
    // A saved settings dialog may have hidden the selected environment.
    this.env = shownEnv(this.env, settings.environments);
    if (hidden || settings.defaultAgent !== previous.defaultAgent)
      this.resetOptions();
    else if (!same(settings.agents[this.agent], previous.agents[this.agent]))
      this.options = followedOptions(
        this.#entry,
        $state.snapshot(this.options),
        previous.agents[this.agent],
        settings.agents[this.agent],
      );
    if (!same(settings.docker.ports, previous.docker.ports)) this.resetPorts();
    // A changed default, or the chosen profile removed meanwhile.
    if (
      settings.agentProfile?.[this.agent] !==
        previous.agentProfile?.[this.agent] ||
      !knownProfile(settings, this.agent, this.profile)
    )
      this.profile = defaultProfile(settings, this.agent);
    // A changed default, or the chosen environment removed meanwhile;
    // „Standard“ is never in the list and stays chosen.
    const { codexCloud } = settings;
    if (
      codexCloud.defaultEnvironment !==
        previous.codexCloud.defaultEnvironment ||
      (this.cloudEnvironment !== STANDARD_ENVIRONMENT &&
        !codexCloud.environments.some((e) => e.id === this.cloudEnvironment))
    )
      this.cloudEnvironment = defaultCloudEnv(codexCloud);
  }

  /** The agents the form offers, in catalog order. */
  get agents() {
    return shownAgents(this.#snapshot?.settings.shownAgents);
  }

  /** The environments the form offers, in display order. */
  get environments() {
    return shownEnvs(this.#snapshot?.settings.environments);
  }

  /** What the field text names (docs/SPEC.md → Repositories). */
  get target(): Target {
    return classifyTarget(this.folder);
  }

  /** The catalog entry of the selected agent. */
  get #entry() {
    return this.#snapshot
      ? catalogEntry(this.#snapshot, this.agent)
      : undefined;
  }

  #defaults(settings: AppSettings | undefined): LaunchOptions {
    return { ...(settings?.agents[this.agent] ?? FALLBACK) };
  }

  /** The agent's saved defaults (its profile too) and a new session. */
  resetOptions() {
    this.#resets += 1;
    const settings = this.#snapshot?.settings;
    this.options = this.#defaults(settings);
    this.profile = settings
      ? defaultProfile(settings, this.agent)
      : DEFAULT_PROFILE;
    this.cloudEnvironment = settings
      ? defaultCloudEnv(settings.codexCloud)
      : STANDARD_ENVIRONMENT;
    this.session = 'new';
  }

  /** The saved Docker default ports. */
  resetPorts() {
    this.ports = [...(this.#snapshot?.settings.docker.ports ?? [])];
  }

  /** Why the typed port holds a Docker start; no other one sends ports. */
  get portsProblem() {
    return this.env === 'docker'
      ? typedPorts(this.ports, this.portText).problem
      : '';
  }

  /** Adds the typed port when it is valid; a refused one stays to be fixed. */
  takePorts() {
    const { list, problem } = typedPorts(this.ports, this.portText);
    if (problem) return;
    this.ports = list;
    this.portText = '';
  }

  selectAgent(agent: AgentId) {
    if (agent === this.agent) return;
    this.agent = agent;
    this.resetOptions();
  }

  selectEnv(env: EnvId) {
    this.env = env;
  }

  cyclePermission() {
    this.#cycles += 1;
    this.options.permission = nextPermission(
      this.options.permission,
      this.#entry?.permissions ?? [],
    );
  }

  /** Whether this agent and environment support the selected profile. */
  get profileApplies() {
    return (
      !!this.#snapshot && profilesApply(this.#snapshot, this.agent, this.env)
    );
  }

  /**
   * The profiles the „Profil“ chip offers, „Standard“ first; empty (no chip)
   * where the profile does not apply or the agent has no extra profile.
   */
  get profiles() {
    const snapshot = this.#snapshot;
    if (!snapshot || !this.profileApplies) return [];
    const list = agentProfiles(snapshot, this.agent);
    return list.length > 1 ? list : [];
  }

  /**
   * The session modes the selected agent supports here; `new` always. Cloud
   * has its own set per agent (`cloudStart.ts`).
   */
  get sessions(): SessionMode[] {
    const entry = this.#entry;
    const modes = entry?.sessions.length ? entry.sessions : ['new' as const];
    return this.env === 'cloud' ? cloudSessions(this.agent, modes) : modes;
  }

  /** The session mode a start sends: the chosen one while it is offered. */
  get sentSession(): SessionMode {
    return this.sessions.includes(this.session) ? this.session : 'new';
  }

  /**
   * What „Starten“ sends: a repository with folder `''`, else the trimmed
   * field text; an effort the model cannot use goes as `default`. A cloud
   * start adds `cloud` and carries what the agent takes there
   * (`cloudOptions`): never extra arguments, a profile for Claude Code.
   */
  request(): LaunchRequest {
    const session = this.sentSession;
    const cloud = this.env === 'cloud';
    const options = sentOptions(this.#entry, $state.snapshot(this.options));
    const target = this.target;
    return {
      agent: this.agent,
      env: this.env,
      folder: target.kind === 'repo' ? '' : this.folder.trim(),
      ...(target.kind === 'repo' && { repo: target.repo }),
      options: cloud ? cloudOptions(this.agent, session, options) : options,
      session,
      ports: this.env === 'docker' ? $state.snapshot(this.ports) : [],
      ...(this.env === 'docker' &&
        this.#snapshot?.settings.docker.socket && { dockerSocket: true }),
      ...(this.profileApplies &&
        this.profile !== DEFAULT_PROFILE && { profile: this.profile }),
      ...(this.env === 'local' && this.devDrive && { devDrive: this.devDrive }),
      ...(cloud && {
        cloud: cloudStart(
          this.agent,
          session,
          this.prompt,
          this.cloudEnvironment,
        ),
      }),
    };
  }

  /**
   * A project moved: a field that names it follows, so the next start neither
   * misses it nor clones its repository a second time.
   */
  follow({ from, to, repo }: ProjectMove) {
    const { target } = this;
    const named =
      target.kind === 'repo'
        ? !!repo &&
          repoLabel(target.repo).toLowerCase() === repoLabel(repo).toLowerCase()
        : isBelow(this.folder, from);
    if (!named) return;
    const inside =
      target.kind === 'repo' ? '' : this.folder.trim().slice(from.length);
    this.folder = `${to}${inside}`;
  }

  /** What a start takes back to the defaults, read at its press. */
  pressed() {
    return {
      reset: this.#resets,
      cycles: this.#cycles,
      options: $state.snapshot(this.options),
      session: this.session,
      profile: this.profile,
      cloudEnvironment: this.cloudEnvironment,
      devDrive: this.devDrive,
      ports: $state.snapshot(this.ports),
      portText: this.portText,
      prompt: this.prompt,
    };
  }

  /**
   * After a successful start: the next one begins from the defaults again,
   * except for each field changed since the press. An agent change since then
   * already reset the agent's own fields; what was picked after it stays. So
   * does a permission touched since, even back at the sent value: the default
   * may ask less than the user just chose.
   */
  launched(pressed = this.pressed()) {
    const now = this.pressed();
    if (pressed.reset === now.reset) this.resetOptions();
    this.resetPorts();
    this.portText = '';
    this.prompt = '';
    this.devDrive = '';
    const next = rebase(pressed, this.pressed(), now);
    if (now.cycles !== pressed.cycles)
      next.options.permission = now.options.permission;
    this.options = fittedOptions(this.#entry, next.options);
    this.session = next.session;
    this.profile = next.profile;
    this.cloudEnvironment = next.cloudEnvironment;
    this.devDrive = next.devDrive;
    this.ports = next.ports;
    this.portText = next.portText;
    this.prompt = next.prompt;
  }
}
