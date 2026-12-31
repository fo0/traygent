import type { devDrive as Source } from '../en/devDrive';

export const devDrive: typeof Source = {
  label: 'Dev Drive',
  beta: 'Beta',
  off: 'Aus',
  offTitle: 'Dort starten, wo das Projekt liegt',
  chipOff: 'Dev Drive: aus',
  chip: (letter: string) => `Dev Drive ${letter}:`,
  free: (gb: number) => `${gb} GB frei`,
  drive: (label: string, free: number, size: number) =>
    `${label ? `${label} · ` : ''}${free} von ${size} GB frei`,
  add: 'Neues Dev Drive …',
  menu: 'Auf Dev Drive verschieben …',
  create: {
    title: 'Neues Dev Drive',
    size: 'Größe in GB',
    sizeTitle:
      'So viel passt höchstens hinein; die Datei wächst mit dem Inhalt',
    letter: 'Laufwerk',
    location: 'Speicherort',
    browse: 'Ordner wählen',
    help: 'Windows fragt nach Administratorrechten.',
    noRoom: 'Ein Dev Drive braucht 50 GB, die sind dort nicht frei.',
    action: 'Anlegen',
    running: 'Wird angelegt …',
    created: (letter: string) => `Dev Drive ${letter}: angelegt.`,
  },
  move: {
    title: 'Auf Dev Drive verschieben',
    from: 'Von',
    to: 'Nach',
    help: 'Sessions vorher beenden, „Fortsetzen“ findet sie danach nicht.',
    helpOneDrive:
      'OneDrive löscht auch seine Cloud-Kopie. Sessions vorher beenden.',
    action: 'Verschieben',
    andStart: 'Verschieben und starten',
    phases: {
      reading: 'Dateien werden gelesen …',
      copying: 'Wird kopiert …',
      finishing: 'Wird abgeschlossen …',
    },
    cancelling: 'Wird abgebrochen …',
    moved: (name: string) => `Verschoben: „${name}“`,
  },
  left: {
    interrupted: (name: string) => `Verschieben von „${name}“ unterbrochen`,
    rest: (name: string) => `Alter Ordner von „${name}“ ist noch da`,
    original: (folder: string) =>
      `Das Projekt liegt vollständig unter „${folder}“.`,
    taken: (folder: string, from: string) =>
      `Das Projekt liegt vollständig unter „${folder}“, „${from}“ gibt es aber wieder.`,
    moved: (folder: string, to: string) =>
      `Das Projekt liegt unter „${to}“, der Rest des alten Ordners unter „${folder}“.`,
    copy: (folder: string) => `Unter „${folder}“ liegt eine unfertige Kopie.`,
    maybe: (folder: string) => `Unter „${folder}“ liegt vielleicht eine Kopie.`,
    unknown: (folder: string) =>
      `„${folder}“ ist das Projekt oder eine unfertige Kopie davon.`,
    restore: 'Zurückbenennen',
    show: 'Ordner zeigen',
    restored: (name: string) => `„${name}“ hat seinen Namen zurück`,
  },
  wsl: {
    menu: 'In WSL verschieben …',
    title: 'In WSL verschieben',
    label: 'Distribution',
    starting: 'WSL startet …',
    helpDocker: (distro: string) =>
      `Erst in Docker die WSL-Integration für „${distro}“ einschalten.`,
  },
};
