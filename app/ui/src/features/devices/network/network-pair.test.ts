import { describe, expect, it } from 'vitest';
import {
  activityModes,
  finishActivities,
  keptCommands,
  offeredActivities,
  startedElsewhere,
  suggestedMode,
} from './network-pair';

const replacing = { id: '2', name: 'Watch Apple TV', suggest: 'replace', replaces: '3' };
const adding = { id: '4', name: 'Music', suggest: 'add', replaces: null };
const keeping = { id: '5', name: 'Game', suggest: 'keep' };

describe('network pairing', () => {
  it('offers the activities the Hub does not keep, each with its modes', () => {
    expect(
      offeredActivities({ stage: 'paired', activities: [replacing, adding, keeping] }),
    ).toEqual([replacing, adding]);
    expect(activityModes(replacing)).toEqual(['replace', 'add', 'skip']);
    expect(activityModes(adding)).toEqual(['add', 'skip']);
    expect(suggestedMode(replacing)).toBe('replace');
    expect(suggestedMode(adding)).toBe('skip');
  });

  it('finishes with the activities chosen, replacing only where there is a device to replace', () => {
    expect(finishActivities([replacing, adding], {})).toEqual([
      { id: '2', mode: 'replace', replaces: '3' },
    ]);
    expect(finishActivities([replacing, adding], { '2': 'skip', '4': 'add' })).toEqual([
      { id: '4', mode: 'add' },
    ]);
    expect(finishActivities([adding], { '4': 'replace' })).toEqual([{ id: '4', mode: 'add' }]);
  });

  it('lists the commands left on the old device, once each', () => {
    expect(
      keptCommands({
        activities: [{ id: '2', kept: ['Guide'] }],
        remotes: { 1: { kept: ['Guide', 'Exit'] } },
      }),
    ).toEqual(['Guide', 'Exit']);
    expect(keptCommands(null)).toEqual([]);
  });

  it('names a session another client started', () => {
    expect(startedElsewhere({ stage: 'choose', started_by: 'remote:2' })).toBe('remote:2');
    expect(startedElsewhere({ stage: 'choose', started_by: 'app' })).toBeNull();
    expect(startedElsewhere({ stage: 'choose' })).toBeNull();
  });
});
