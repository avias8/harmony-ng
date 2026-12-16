import type { PairActivity, PairSession } from '../../../lib/services/types';

/**
 * The flow of the Hub's network pairing session (docs/API.md 3.11), as the old page's
 * `app_netpair.js` and the Companion apps run it: search, pick, pair (a code or a prompt on the
 * device), name it and choose its activities, save.
 */

/** The stages in which the Hub is working and the page waits. */
export const BUSY_STAGES: ReadonlySet<string> = new Set(['discovering', 'pairing', 'applying']);
/** The stages after which no session runs. */
export const ENDED_STAGES: ReadonlySet<string> = new Set(['idle', 'done', 'error']);
/** How often the state is read again, beside the pushed changes. */
export const POLL_MS = 1500;

export type ActivityMode = 'replace' | 'add' | 'skip';

/** The activities offered: those the Hub suggests keeping as they are are left out. */
export function offeredActivities(state: PairSession): PairActivity[] {
  return (state.activities ?? []).filter((activity) => activity.suggest !== 'keep');
}

/** The modes an activity offers: replacing needs a device to replace. */
export function activityModes(activity: PairActivity): ActivityMode[] {
  return activity.replaces ? ['replace', 'add', 'skip'] : ['add', 'skip'];
}

/** What the Hub suggests: replace the old device where it says so, else leave it as is. */
export function suggestedMode(activity: PairActivity): ActivityMode {
  return activity.suggest === 'replace' && activity.replaces ? 'replace' : 'skip';
}

/** An activity of the finish step: the device replaces another there, or joins it. */
export type FinishActivity =
  { id: string; mode: 'replace'; replaces: string } | { id: string; mode: 'add' };

/** The `activities` of the finish step, from the mode chosen for each offered activity. */
export function finishActivities(
  activities: readonly PairActivity[],
  modes: Readonly<Record<string, ActivityMode>>,
): FinishActivity[] {
  return activities.flatMap((activity): FinishActivity[] => {
    const mode = modes[activity.id] ?? suggestedMode(activity);
    if (mode === 'skip') return [];
    if (mode === 'replace' && activity.replaces) {
      return [{ id: activity.id, mode, replaces: activity.replaces }];
    }
    return [{ id: activity.id, mode: 'add' }];
  });
}

/** Every command left on the old device, from each activity and remote of the result. */
export function keptCommands(result: unknown): string[] {
  const kept = new Set<string>();
  const walk = (value: unknown): void => {
    if (!value || typeof value !== 'object') return;
    const record = value as Record<string, unknown>;
    if (Array.isArray(record['kept'])) for (const name of record['kept']) kept.add(String(name));
    for (const child of Object.values(record)) walk(child);
  };
  walk(result);
  return [...kept];
}

/** A session another client started (a remote, the old page), named for the page. */
export function startedElsewhere(state: PairSession): string | null {
  const by = state.started_by;
  return by && by !== 'app' ? by : null;
}
