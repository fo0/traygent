/**
 * Dev Drives (ADR-0023): the composer's chip, the dialog that creates one or
 * moves a project onto one or into WSL, and the „Workspaces“ menu items.
 */
export const devDrive = {
  label: 'Dev Drive',
  beta: 'Beta',
  off: 'Off',
  offTitle: 'Start where the project is',
  /** The chip's name and tooltip. */
  chipOff: 'Dev Drive: off',
  chip: (letter: string) => `Dev Drive ${letter}:`,
  free: (gb: number) => `${gb} GB free`,
  /** Tooltip of a drive in a list. */
  drive: (label: string, free: number, size: number) =>
    `${label ? `${label} · ` : ''}${free} of ${size} GB free`,
  add: 'New Dev Drive…',
  menu: 'Move to Dev Drive…',
  create: {
    title: 'New Dev Drive',
    size: 'Size in GB',
    sizeTitle: 'The most it can hold; its file grows as it fills',
    letter: 'Drive',
    location: 'Location',
    browse: 'Choose folder',
    help: 'Windows asks for administrator rights.',
    noRoom: 'A Dev Drive needs 50 GB, which are not free there.',
    action: 'Create',
    running: 'Creating…',
    created: (letter: string) => `Dev Drive ${letter}: created.`,
  },
  move: {
    title: 'Move to Dev Drive',
    from: 'From',
    to: 'To',
    help: 'End its sessions first; “Continue” cannot reach them later.',
    helpOneDrive:
      'OneDrive deletes its cloud copy too. End its sessions first.',
    action: 'Move',
    andStart: 'Move and start',
    phases: {
      reading: 'Reading files…',
      copying: 'Copying…',
      finishing: 'Finishing…',
    },
    cancelling: 'Cancelling…',
    moved: (name: string) => `Moved: “${name}”`,
  },
  /** The same dialog for a Docker project (ADR-0024). */
  wsl: {
    menu: 'Move to WSL…',
    title: 'Move to WSL',
    label: 'Distribution',
    starting: 'WSL is starting…',
    helpDocker: (distro: string) =>
      `First turn on Docker’s WSL integration for “${distro}”.`,
  },
};
