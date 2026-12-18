/**
 * Shared words and the language setting — the foundation's area. Other areas
 * read it and never edit it; a word only one area uses lives in that area.
 */
export const common = {
  cancel: 'Cancel',
  save: 'Save',
  /** A value that sends no flag: the CLI's or the account's own choice. */
  standard: 'Default',
  /** A dialog's Escape or close button while it holds unsaved edits. */
  discard: {
    title: 'Discard changes?',
    text: 'Not saved yet.',
    confirm: 'Discard',
    keep: 'Keep editing',
  },
  language: {
    heading: 'Language',
    system: 'System',
    /** Tooltip of „System“. */
    systemRule: 'German when Windows is German, otherwise English',
    /**
     * The same tooltip once the system's language is known — Windows', or the
     * browser's in the demo.
     */
    followsSystem: (name: string) => `Follows the system: ${name}`,
  },
};
