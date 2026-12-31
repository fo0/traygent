import { isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { Bridge, ObserveSnapshots } from './bridgeTypes';
import { createDemoBridge } from './demo';
import { call, channel } from './ipc';
import type { Snapshot } from './types';

export const native = isTauri();

/** Native commands; the browser preview serves the labelled demo instead. */
const nativeBridge: Bridge = {
  snapshot: () => call('snapshot'),
  getAgentQuota: (agent, profile, env) =>
    call('get_agent_quota', { agent, profile, env }),
  refreshDetection: () => call('refresh_detection'),
  saveSettings: (settings) => call('save_settings', { settings }),
  launchSession: (request) => call('launch_session', { request }),
  networkFolder: (request) => call('network_folder', { request }),
  confirmNetworkFolder: (folder) => call('confirm_network_folder', { folder }),
  removeRecent: (id) => call('remove_recent', { id }),
  restoreRecent: (recent) => call('restore_recent', { recent }),
  updateRecent: (
    id,
    agent,
    env,
    options,
    ports,
    profile,
    keepAgentModel,
    dockerSocket,
    cloud,
  ) =>
    call('update_recent', {
      id,
      agent,
      env,
      options,
      ports,
      profile: profile ?? null,
      keepAgentModel,
      dockerSocket,
      cloud: cloud ?? null,
    }),
  codexCloudEnvironments: () => call('codex_cloud_environments'),
  pickFolder: (initial) => call('pick_folder', { initial }),
  installAgent: (agent) => call('install_agent', { agent }),
  openFolder: (path) => call('open_folder', { path }),
  githubConnectToken: (token) => call('github_connect_token', { token }),
  githubLocalAccounts: () => call('github_local_accounts'),
  githubImportLocal: (login) => call('github_import_local', { login }),
  githubDisconnect: () => call('github_disconnect'),
  githubRefreshRepos: () => call('github_refresh_repos'),
  updateAgents: () => call('update_agents'),
  syncProfiles: () => call('sync_profiles'),
  profileLogin: (agent, profile) => call('profile_login', { agent, profile }),
  cancelProfileLogin: (agent, profile) =>
    call('cancel_profile_login', { agent, profile }),
  openLogFolder: () => call('open_log_folder'),
  devDrives: (location) => call('dev_drives', { location }),
  createDevDrive: (request) => call('create_dev_drive', { request }),
  movePlan: (target) => call('move_plan', { target }),
  moveProject: (target, onProgress) =>
    call('move_project', { target, onProgress: channel(onProgress) }),
  cancelMove: () => call('cancel_move'),
  moveLeftovers: () => call('move_leftovers'),
  restoreLeftover: (folder) => call('restore_leftover', { folder }),
  showLeftover: (folder) => call('show_leftover', { folder }),
};

/** Snapshots the native shell pushes (`traygent:snapshot`). */
const observeNative: ObserveSnapshots = async (callback) => {
  try {
    return await listen<Snapshot>('traygent:snapshot', (event) =>
      callback(event.payload),
    );
  } catch {
    /* A shell without event permissions can still read native snapshots. */
    return () => {};
  }
};

const demo = native ? null : createDemoBridge();

export const bridge: Bridge = demo ?? nativeBridge;
/** Natively the shell's events; in the browser the demo's simulated detection. */
export const observeSnapshots: ObserveSnapshots = demo
  ? demo.observe
  : observeNative;
