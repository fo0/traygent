/**
 * The English catalogue — the source every other language is typed against.
 * One module per area; this index is complete and never needs an edit when
 * an area gains texts.
 */
import { agentSettings } from './agentSettings';
import { appSettings } from './appSettings';
import { common } from './common';
import { composer } from './composer';
import { dashboard } from './dashboard';
import { demo } from './demo';
import { devDrive } from './devDrive';

export const en = {
  common,
  composer,
  dashboard,
  agentSettings,
  appSettings,
  devDrive,
  demo,
};

/** The shape every language's catalogue has. */
export type Messages = typeof en;
