import type { Catalog } from './en';

const de: Catalog = {
  terms: {
    activity: 'Aktion',
    device: 'Gerät',
    command: 'Befehl',
    input: 'Eingang',
    remote: 'Fernbedienung',
    hub: 'Hub',
    turn_off: 'Ausschalten',
    fix_it: 'Beheben',
  },
  app: {
    name: 'Harmony-NG',
    loading: 'Wird geladen…',
  },
  nav: {
    remote: 'Fernbedienung',
    activities: 'Aktionen',
    devices: 'Geräte',
    settings: 'Einstellungen',
    primary: 'Hauptnavigation',
    not_found: 'Seite nicht gefunden',
    not_found_body: 'Die Adresse gehört zu keinem Bildschirm.',
    open_remote: 'Fernbedienung öffnen',
    route_error: 'Dieser Bildschirm konnte nicht geladen werden.',
  },
  screen: {
    activity_editor: 'Aktion bearbeiten',
    device: 'Gerät',
    device_commands: 'Befehle',
    settings_section: 'Einstellungen',
    remote_settings: 'Fernbedienung',
    gallery: 'Komponentengalerie',
    placeholder: 'Dieser Bildschirm ist noch nicht verfügbar.',
  },
  actions: {
    save: 'Speichern',
    cancel: 'Abbrechen',
    close: 'Schließen',
    retry: 'Wiederholen',
    delete: 'Löschen',
    back: 'Zurück',
    show_password: 'Passwort anzeigen',
    hide_password: 'Passwort ausblenden',
  },
  counts: {
    activities: {
      one: '{count} Aktion',
      other: '{count} Aktionen',
    },
  },
  errors: {
    generic: 'Etwas ist schiefgelaufen: {error}',
    hub_unreachable: 'Hub nicht erreichbar',
    hub_sign_in: 'Anmeldung an diesem Hub erforderlich',
  },
  auth: {
    account: 'Konto',
    switch_hub: 'Anderen Hub wählen',
    title: 'Anmelden',
    body: 'Dieser Hub verlangt einen Benutzernamen und ein Passwort.',
    username: 'Benutzername',
    password: 'Passwort',
    autofill: 'Mit Passwörter ausfüllen',
    autofill_unavailable:
      'Automatisches Ausfüllen ist nicht verfügbar. Gib das Passwort für den Hub ein.',
    submit: 'Anmelden',
    invalid: 'Falscher Benutzername oder falsches Passwort.',
    locked: {
      one: 'Zu viele Versuche. Warte {count} Sekunde und versuche es dann erneut.',
      other: 'Zu viele Versuche. Warte {count} Sekunden und versuche es dann erneut.',
    },
    unreachable:
      'Der Hub hat nicht geantwortet. Prüfe, ob er eingeschaltet ist, und versuche es erneut.',
    failed: 'Anmeldung nicht möglich: {error}',
    signed_in_as: 'Angemeldet als {name}',
    sign_out: 'Abmelden',
    auth_off: 'Dieser Hub verlangt keine Anmeldung.',
  },
  remote: {
    choose: 'Aktion wählen',
    none: 'Dieser Hub hat noch keine Aktionen.',
    idle: 'Nichts ist eingeschaltet',
    starting: 'Wird gestartet…',
    stopping: 'Wird ausgeschaltet…',
    running: 'Läuft',
    switch: 'Aktion wechseln',
    no_commands: 'Dieses Gerät hat keine Befehle.',
    load_failed: 'Die Aktionen konnten nicht geladen werden: {error}',
    start_failed: '{name} konnte nicht gestartet werden: {error}',
    stop_failed: 'Ausschalten nicht möglich: {error}',
    send_failed: '{command} konnte nicht gesendet werden: {error}',
  },
};

export default de;
