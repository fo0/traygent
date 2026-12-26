import type { demo as Source } from '../en/demo';

export const demo: typeof Source = {
  catalog: {
    efforts: {
      low: 'Niedrig',
      medium: 'Mittel',
      high: 'Hoch',
      xhigh: 'Sehr hoch',
      max: 'Maximal',
    },
    ask: 'Nachfragen',
    modelDefaultEffort: 'Ohne --effort: Standard des Modells',
    claude: {
      model: 'Ohne --model: Standard des Kontos',
      fable: 'Für die schwersten, längsten Aufgaben',
      haiku: 'Schnell und günstig',
      opusplan: 'Opus beim Planen, sonst Sonnet',
      ask: 'Fragt vor Änderungen und Befehlen',
      auto: 'Auto-Modus: sichere Schritte ohne Rückfrage',
      bypass: 'Überspringt alle Rückfragen',
      requires: 'Git for Windows empfohlen',
    },
    opencode: {
      model:
        'Aus der OpenCode-Konfiguration; eigenes Modell als provider/model (opencode models)',
      effort: 'Nur mit gewähltem Modell (Modell-Variante)',
      ask: 'Regeln aus der OpenCode-Konfiguration',
      auto: 'Genehmigt alles, was nicht ausdrücklich verboten ist',
      bypass: 'Erlaubt jede Aktion ohne Rückfrage',
      requires: 'Node.js + npm',
    },
    codex: {
      model: 'Ohne -m: Standard aus Konto und Konfiguration',
      effort: 'Ohne model_reasoning_effort: Standard des Modells',
      ask: 'Lokal nur lesen, Änderungen nach Rückfrage; in Docker fragt Codex nur bei Bedarf',
      auto: 'Automatische Prüfung, schreibt im Arbeitsordner',
      bypass: 'Ohne Rückfragen und ohne Sandbox',
      requires: 'Windows 10 1809+ mit winget',
    },
    antigravity: {
      model:
        'Ohne --model: Standard aus Konto und Einstellungen; eigenes Modell als Slug (agy models)',
      ask: 'Standardmodus: fragt vor Änderungen und Befehlen',
      auto: 'Übernimmt Dateiänderungen ohne Rückfrage, fragt vor Befehlen',
      bypass: 'Überspringt alle Rückfragen',
      requires: 'Google-AI-Abo (Free, Plus, Pro, Ultra), kein Workspace-Konto',
    },
  },
  probe: {
    firstInstall: 'CLI wird beim ersten Start installiert',
    firstPull: 'Image wird beim ersten Start geladen',
  },
  bridge: {
    cloneRoot: (problem: string) => `Klon-Ordner: ${problem}`,
    notRestorable: 'Eintrag kann nicht wiederhergestellt werden.',
    alreadyListed: 'Dieser Workspace steht schon in „Workspaces“.',
    tokenMissing: 'Token fehlt.',
    tokenRejected: 'GitHub hat das Token abgelehnt.',
    notImportable: (login: string) =>
      `Die Anmeldung ${login} lässt sich nicht übernehmen.`,
    noAccount: 'Kein GitHub-Konto verbunden.',
  },
  launch: {
    notReady: 'Diese Umgebung ist nicht bereit.',
    wrongEnvironment: (agent: string) =>
      `${agent} kann in dieser Umgebung nicht starten.`,
    notInstalled: (agent: string) => `${agent} ist lokal nicht installiert.`,
    noGithubAccount:
      'Für die Token-Weitergabe bitte unter GitHub ein Konto verbinden oder „GitHub-Token weitergeben“ ausschalten.',
    recentGone: 'Dieser Workspace steht nicht mehr in „Workspaces“.',
  },
  devDrive: {
    gone: (letter: string) => `${letter}: ist kein Dev Drive.`,
    taken: 'Dieser Laufwerksbuchstabe ist belegt. Es wurde nichts angelegt.',
    exists: (to: string) => `„${to}“ gibt es schon.`,
    notOn: (letter: string) => `Der Ordner liegt noch nicht auf ${letter}:.`,
  },
  updating: (agent: string) => `${agent} wird gerade aktualisiert.`,
  cloud: {
    toCloud:
      'Ein Workspace kann nicht nachträglich auf Cloud umgestellt werden.',
    fromCloud: 'Ein Cloud-Workspace kann die Umgebung nicht wechseln.',
    needsLocal: 'Cloud braucht einen lokalen Ordner.',
    needsRepo: 'Cloud braucht ein GitHub-Repository.',
    notEnabled: 'Erst Cloud aktivieren und speichern.',
    busy: 'Die Cloud-Environments werden bereits abgerufen.',
    tooSoon:
      'Bitte kurz warten, bevor die Cloud-Environments erneut abgerufen werden.',
  },
  quota: {
    unavailable: 'Kontingent in dieser Umgebung nicht verfügbar.',
    signedOut: 'Bei Claude Code anmelden, um das Kontingent zu sehen.',
    dockerLocal:
      'Zeigt das Kontingent der lokalen Anmeldung (Docker nutzt ein eigenes Volume).',
  },
  signIn: {
    running: 'Die Anmeldung läuft bereits.',
    cancelled: 'Anmeldung abgebrochen.',
  },
  organization: {
    standard: 'Beispiel GmbH',
    of: (label: string) => `Beispiel ${label}`,
  },
  folders: {
    projects: 'Projekte',
    work: 'Arbeit',
    portal: 'kunden-portal',
    notes: 'Notizen',
  },
  repos: {
    traygent: 'Tray-App für Coding-Agent-Sessions',
    repoWatch: 'GitHub-Actions im Tray',
    portal: 'Portal für Kunden (Demo)',
    agentTools: 'Docker-Rezepte für Agenten',
    designSystem: 'Gemeinsame UI-Bausteine',
    gateway: 'Gateway der Demo-Dienste',
    mobile: 'App für iOS und Android',
    docs: 'Handbuch der Demo-Organisation',
  },
};
