import { describe, expect, it } from 'vitest';
import { demoSnapshot } from './demoData';
import { DemoNetworkFolders } from './demoNetwork';
import { hostName } from './folderPath';
import type { LaunchRequest } from './types';

const NAS = '\\\\nas\\team\\app';
const repo = { owner: 'fo0', name: 'app' };

function start(folder: string, more: Partial<LaunchRequest> = {}) {
  const { agent, options } = demoSnapshot().recents[0]!;
  const session = 'new' as const;
  return {
    agent,
    options,
    session,
    env: 'local' as const,
    folder,
    ports: [],
    ...more,
  };
}

describe('network folders in the demo', () => {
  it('asks once per folder, for what lies in it as well', () => {
    const folders = new DemoNetworkFolders();
    const data = demoSnapshot();
    expect(folders.ask(data, start(' //nas/team/app '))).toBe(NAS);
    folders.agree(NAS);
    expect(folders.ask(data, start(NAS))).toBeNull();
    expect(folders.ask(data, start(`${NAS.toUpperCase()}\\docs`))).toBeNull();
    expect(folders.ask(data, start(`${NAS}2`))).toBe(`${NAS}2`);
  });

  it('asks only about another machine a start would look at', () => {
    const folders = new DemoNetworkFolders();
    const data = demoSnapshot();
    for (const near of [
      'C:\\app',
      'Z:\\app',
      '\\\\wsl.localhost\\Ubuntu\\home',
      '\\\\wsl$\\Ubuntu\\srv',
    ])
      expect(folders.ask(data, start(near)), near).toBeNull();
    expect(folders.ask(data, start(NAS, { env: 'docker' }))).toBeNull();
    expect(folders.ask(data, start(NAS, { repo, devDrive: 'V' }))).toBeNull();
    // A clone goes below the Klon-Ordner.
    expect(folders.ask(data, start('', { repo }))).toBeNull();
    data.settings.github.cloneRoot = '\\\\nas\\clones';
    expect(folders.ask(data, start('', { repo }))).toBe('\\\\nas\\clones');
  });

  it('names the machine of a path', () => {
    expect(hostName(NAS)).toBe('nas');
    expect(hostName('\\\\files.example@SSL@443\\DavWWWRoot\\x')).toBe(
      'files.example',
    );
    expect(hostName('\\\\nas@8080\\share')).toBe('nas');
    // Only the port goes: the rest is the machine that gets the sign-in.
    expect(hostName('\\\\nas@evil.example\\share')).toBe('nas@evil.example');
    expect(hostName('C:\\app')).toBe('');
  });
});
