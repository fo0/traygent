import type { composer as Source } from '../en/composer';

export const composer: typeof Source = {
  environment: 'Umgebung',
  local: 'Lokal',
  soon: 'Bald verfügbar',
  fields: {
    open: 'Ordner, Umgebung und Optionen (Strg+L)',
    close: 'Einklappen',
  },
  options: 'Optionen',
  model: 'Modell',
  models: 'Modelle',
  effort: 'Denken',
  permission: 'Freigabe',
  start: {
    action: 'Starten',
    running: 'Startet …',
    install: 'Installieren …',
    title: 'Starten (Enter)',
    notInstalled: (agent: string) => `${agent} ist lokal nicht installiert`,
    notIn: (agent: string, env: string) => `${agent} läuft nicht in ${env}`,
    chooseFolder: 'Ordner wählen',
    chooseTarget: 'Ordner oder Repo wählen',
  },
  session: {
    labels: { new: 'Neu', continue: 'Fortsetzen', resume: 'Auswahl' },
    hints: {
      new: 'Neue Session',
      continue: 'Letzte Session dieses Ordners fortsetzen',
      resume: 'Session aus der Liste des Agenten wählen',
    },
    title: (hint: string, container: boolean) =>
      `Session: ${hint}${container ? ' (im Container)' : ''}`,
  },
  effortReason: {
    needsModel: 'Denken: nur mit gewähltem Modell',
    unsupported: 'Denken: von diesem Modell nicht unterstützt',
    unknown: (agent: string) => `Unbekannte Denkstufe für ${agent}.`,
  },
  permissionChip: {
    name: (label: string) => `Freigabe: ${label}`,
    title: (label: string, hint: string) =>
      `Freigabe: ${label}${hint ? ` – ${hint}` : ''} (klicken zum Wechseln)`,
  },
  provider: {
    label: 'Anbieter',
    hint: 'Freigaben legt der Anbieter fest',
    antigravity: 'Remote-Agent läuft ohne Rückfragen (always-proceed)',
  },
  cloudEnvironment: 'Environment',
  cloudEnvInvalid: 'Die ID des Cloud-Environments ist ungültig.',
  probe: {
    ready: 'bereit',
    missing: 'nicht installiert',
    stopped: 'nicht erreichbar',
    unavailable: 'nicht verfügbar',
    unknown: 'wird erkannt',
  },
  docker: {
    ready: 'Docker bereit',
    readyVersion: (version: string) => `Docker ${version} · bereit`,
    missing: 'Docker fehlt',
    stopped: 'Docker nicht erreichbar',
    unavailable: 'Docker nicht verfügbar',
    unknown: 'Docker wird erkannt …',
  },
  envs: {
    noneActive: 'Mindestens eine Umgebung muss aktiv sein.',
    cloudDefault: 'Cloud kann nicht die Standard-Umgebung sein.',
    wslSoon: 'WSL ist noch nicht verfügbar.',
    defaultOff: 'Die Standard-Umgebung ist deaktiviert.',
  },
  agents: {
    noneActive: 'Mindestens ein Agent muss aktiv sein.',
    defaultHidden: 'Der Standard-Agent ist ausgeblendet.',
  },
  folder: {
    hint: 'Lokaler Ordner, GitHub-URL, owner/name oder Suchtext über die eigenen Repos und letzten Ordner',
    shortcut: (hint: string) => `${hint} (Strg+L)`,
    name: 'Ordner oder Repo',
    placeholder: 'C:\\Projekte\\app oder owner/repo',
    repo: (repo: string) => `GitHub-Repository ${repo}`,
    recent: 'Zuletzt verwendete Ordner',
    repos: 'GitHub-Repositories',
    browse: 'Ordner durchsuchen',
    connect: 'GitHub verbinden …',
    noRepos: 'Keine Repositories geladen',
    settings: 'GitHub-Einstellungen …',
    suggestions: 'Vorschläge',
    private: 'Privat',
    privateSuffix: ' · privat',
  },
  repoInvalid: 'Ungültiges Repository.',
  args: {
    label: 'Extra-Argumente',
    none: 'keine',
    hint: 'Durch Leerzeichen getrennt, ohne Anführungszeichen',
  },
  profile: {
    label: 'Profil',
    signedOut: 'Nicht angemeldet',
    value: (label: string) => `Profil: ${label}`,
    mark: (label: string) => `Profil ${label}`,
  },
  mark: {
    tooLong: (max: number) => `Höchstens ${max} Zeichen.`,
    control: 'Keine Steuerzeichen.',
  },
  prompt: {
    optional: 'Prompt (optional)',
    hint: 'Wird mit der Workspaces-Zeile im Klartext gespeichert – keine Zugangsdaten eintragen',
    missing: 'Prompt fehlt',
    tooLong: (max: number) =>
      `Der Prompt ist zu lang (höchstens ${max} Zeichen).`,
    control:
      'Der Prompt darf keine Zeilenumbrüche oder Steuerzeichen enthalten.',
    format: 'Der Prompt darf keine unsichtbaren Formatzeichen enthalten.',
    quotes: 'Der Prompt darf keine doppelten Anführungszeichen enthalten.',
    dash: 'Der Prompt darf nicht mit „-“ beginnen.',
    backslash: 'Der Prompt darf nicht mit „\\“ enden.',
    shim: (agent: string) =>
      `Der Prompt für ${agent} darf bei einer npm-Installation keines der Zeichen & | < > ^ % ! ( ) enthalten.`,
  },
  ports: {
    none: 'keine',
    exposed: 'im Netzwerk erreichbar',
    tooMany: (max: number) => `Höchstens ${max} Port-Angaben erlaubt.`,
    dockerOnly: 'Ports lassen sich nur für Docker-Sessions freigeben.',
    invalid: (spec: string) => `Port „${spec}“ ist ungültig.`,
    outOfRange: (spec: string) => `Port „${spec}“ liegt außerhalb von 1–65535.`,
    invalidIp: (spec: string) =>
      `IP-Adresse in „${spec}“ ist ungültig (nur IPv4).`,
    unequal: (spec: string) =>
      `Host- und Container-Bereich in „${spec}“ müssen gleich lang sein.`,
    tooWide: (spec: string, max: number) =>
      `Bereich in „${spec}“ umfasst mehr als ${max} Ports.`,
    doubled: (port: string) => `Host-Port ${port} ist doppelt belegt.`,
    bindHint: 'Dienst im Container auf 0.0.0.0 binden',
    custom: (label: string) => `Eigene ${label}`,
    remove: (entry: string) => `${entry} entfernen`,
    removeTitle: 'Entfernen',
    customPort: 'Eigener Port',
    customHint:
      'PORT, HOST:CONTAINER oder IP:HOST:CONTAINER, Bereich A-B, optional /udp; mehrere durch Komma oder Leerzeichen getrennt',
    add: 'Port hinzufügen',
    addTitle: 'Hinzufügen (Enter)',
  },
};
