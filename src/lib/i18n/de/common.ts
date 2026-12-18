import type { common as Source } from '../en/common';

export const common: typeof Source = {
  cancel: 'Abbrechen',
  save: 'Speichern',
  standard: 'Standard',
  discard: {
    title: 'Änderungen verwerfen?',
    text: 'Noch nicht gespeichert.',
    confirm: 'Verwerfen',
    keep: 'Weiter bearbeiten',
  },
  language: {
    heading: 'Sprache',
    system: 'System',
    systemRule: 'Deutsch, wenn Windows deutsch ist, sonst Englisch',
    followsSystem: (name: string) => `Folgt Windows: ${name}`,
  },
};
