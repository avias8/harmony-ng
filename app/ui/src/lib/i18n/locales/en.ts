/**
 * English is the reference catalogue: its shape is the type every other catalogue must match.
 *
 * Keys are lower case with underscores and are looked up with a dotted path (`terms.turn_off`).
 * A message is either a string or a plural object keyed by `Intl.PluralRules` categories; see
 * `src/lib/i18n/README.md` for the syntax.
 */

/** A plural message: at least `other`, optionally the categories the language uses. */
export type PluralMessage = Partial<Record<Intl.LDMLPluralRule, string>> & { other: string };

export type Message = string | PluralMessage;

const en = {
  terms: {
    activity: 'Activity',
    device: 'Device',
    command: 'Command',
    input: 'Input',
    remote: 'Remote',
    hub: 'Hub',
    turn_off: 'Turn off',
    fix_it: 'Fix it',
  },
  app: {
    name: 'Harmony-NG',
    loading: 'Loading…',
  },
  nav: {
    remote: 'Remote',
    activities: 'Activities',
    devices: 'Devices',
    settings: 'Settings',
    primary: 'Primary',
    not_found: 'Page not found',
    not_found_body: 'The address does not match a screen.',
    open_remote: 'Open Remote',
    route_error: 'This screen could not be loaded.',
  },
  screen: {
    activity_editor: 'Edit activity',
    device: 'Device',
    device_commands: 'Commands',
    settings_section: 'Settings',
    remote_settings: 'Remote',
    gallery: 'Component gallery',
    placeholder: 'This screen is not available yet.',
  },
  actions: {
    save: 'Save',
    cancel: 'Cancel',
    close: 'Close',
    retry: 'Retry',
    delete: 'Delete',
    back: 'Back',
    show_password: 'Show password',
    hide_password: 'Hide password',
  },
  counts: {
    activities: {
      one: '{count} activity',
      other: '{count} activities',
    },
  },
  errors: {
    generic: 'Something went wrong: {error}',
    hub_unreachable: 'Hub unreachable',
    hub_sign_in: 'Sign-in required on this Hub',
  },
  auth: {
    account: 'Account',
    switch_hub: 'Choose another Hub',
    title: 'Sign in',
    body: 'This Hub asks for a user name and password.',
    username: 'User name',
    password: 'Password',
    autofill: 'AutoFill with Passwords',
    autofill_unavailable: 'AutoFill is unavailable. Enter your Hub password.',
    submit: 'Sign in',
    invalid: 'Wrong user name or password.',
    locked: {
      one: 'Too many tries. Wait {count} second, then try again.',
      other: 'Too many tries. Wait {count} seconds, then try again.',
    },
    unreachable: 'The Hub did not answer. Check that it is on, then try again.',
    failed: 'Could not sign in: {error}',
    signed_in_as: 'Signed in as {name}',
    sign_out: 'Sign out',
    auth_off: 'This Hub does not ask for sign-in.',
  },
  remote: {
    choose: 'Choose an activity',
    none: 'This Hub has no activities yet.',
    idle: 'Nothing is on',
    starting: 'Starting…',
    stopping: 'Stopping…',
    running: 'On',
    switch: 'Switch activity',
    no_commands: 'This device has no commands.',
    load_failed: 'Could not load the activities: {error}',
    start_failed: 'Could not start {name}: {error}',
    stop_failed: 'Could not turn off: {error}',
    send_failed: 'Could not send {command}: {error}',
  },
};

type Widen<T> = T extends string
  ? string
  : T extends { other: string }
    ? PluralMessage
    : { [K in keyof T]: Widen<T[K]> };

/** The shape every catalogue must match; derived from English, the source of truth. */
export type Catalog = Widen<typeof en>;

type Leaves<T> = {
  [K in keyof T & string]: T[K] extends string
    ? K
    : T[K] extends { other: string }
      ? K
      : `${K}.${Leaves<T[K]>}`;
}[keyof T & string];

/** Every dotted key the catalogue defines, e.g. `terms.activity`. */
export type MessageKey = Leaves<typeof en>;

export default en;
