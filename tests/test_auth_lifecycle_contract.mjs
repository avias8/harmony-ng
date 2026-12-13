/**
 * Test-only reference model for docs/AUTH_LIFECYCLE_CONTRACT.md.
 * No production imports, transport, credential store, timers or hardware.
 * A passing result validates these vectors, not production conformance.
 */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

const fixture = JSON.parse(readFileSync(
  new URL('./fixtures/auth_lifecycle_v1.json', import.meta.url), 'utf8',
));
const stop = ['stop_connections', 'discard_pending_controls'];
const resume = ['refresh_snapshot', 'connect_events'];

function endAccess(state) {
  if (state.status === 'sign_in_required') return [];
  Object.assign(state, {
    status: 'sign_in_required', credential: 'none', role: 'none',
    reconnect: 'paused', pending_controls: 0, prompt_count: state.prompt_count + 1,
  });
  return [...stop, 'forget_rejected_credential', 'show_sign_in'];
}

function detach(state, status) {
  Object.assign(state, {
    status, credential: 'none', role: 'none', epoch: state.epoch + 1,
    reconnect: 'paused', pending_controls: 0, revocation: 'none',
  });
}

function reduceHttp(previous, event) {
  const state = { ...previous };
  // Epoch is local correlation metadata, never sent to a Hub.
  if (event.epoch !== undefined && event.epoch !== state.epoch) {
    return { state, effects: [] };
  }
  let effects = [];
  switch (event.type) {
    case 'signed_in':
      assert.ok(['session', 'pat'].includes(event.credential));
      assert.ok(['operator', 'owner'].includes(event.role));
      Object.assign(state, {
        status: 'ready', credential: event.credential, role: event.role,
        epoch: state.epoch + 1, reconnect: 'connect', pending_controls: 0,
        revocation: 'none',
      });
      effects = resume;
      break;
    case 'restore':
      assert.ok(['session', 'pat'].includes(event.credential));
      Object.assign(state, {
        status: 'checking', credential: event.credential, role: 'none',
        epoch: state.epoch + 1, reconnect: 'paused', pending_controls: 0,
        revocation: 'none',
      });
      effects = ['verify_saved_credential'];
      break;
    case 'accepted':
      // This observation already includes auth_enabled=true and valid identity.
      if (state.credential === 'none') break; // A late probe cannot undo rejection.
      assert.ok(['operator', 'owner'].includes(event.role));
      Object.assign(state, {
        status: 'ready', role: event.role, reconnect: 'connect', pending_controls: 0,
      });
      effects = resume;
      break;
    case 'session_elapsed':
      assert.ok(state.credential === 'session' || state.status === 'sign_in_required');
      effects = endAccess(state);
      break;
    case 'rejected':
      if (state.credential !== 'none' || state.status === 'sign_in_required') {
        effects = endAccess(state);
      }
      break;
    case 'connection_lost':
      if (state.status !== 'ready') break; // One probe for concurrent failures.
      Object.assign(state, {
        status: 'checking', role: 'none', reconnect: 'paused', pending_controls: 0,
      });
      effects = [...stop, 'verify_current_credential'];
      break;
    case 'unavailable':
      if (state.credential === 'none') break;
      Object.assign(state, {
        status: 'offline', role: 'none', reconnect: 'backoff', pending_controls: 0,
      });
      effects = ['show_connection_unavailable'];
      break;
    case 'retry_due':
      if (state.status !== 'offline') break;
      Object.assign(state, { status: 'checking', reconnect: 'paused' });
      effects = ['verify_current_credential'];
      break;
    case 'control_requested':
    case 'management_requested':
      // Existing auth-off operation is deliberately outside this role model.
      assert.notEqual(state.status, 'unprotected');
      if (state.status !== 'ready') effects = ['show_connection_unavailable'];
      else if (event.type === 'control_requested') effects = ['send_control_once'];
      else effects = [state.role === 'owner' ? 'confirm_management' : 'show_owner_required'];
      break;
    case 'management_forbidden':
      effects = ['show_owner_required'];
      break;
    case 'sign_out': {
      const oldKind = state.credential;
      detach(state, 'signed_out');
      effects = [...stop, 'forget_local_credential'];
      if (oldKind !== 'none') {
        state.revocation = 'pending';
        effects.push(oldKind === 'pat' ? 'request_own_pat_revocation' : 'request_session_logout');
      }
      break;
    }
    case 'revocation_result':
      if (state.status !== 'signed_out' || state.revocation !== 'pending') break;
      assert.ok(['confirmed', 'unconfirmed'].includes(event.result));
      state.revocation = event.result;
      effects = [event.result === 'confirmed' ? 'show_signed_out' : 'show_revocation_unconfirmed'];
      break;
    case 'identity_changed':
      detach(state, 'choose_hub');
      effects = [...stop, 'detach_old_profile', 'show_choose_hub'];
      break;
    case 'reset_confirmed':
      detach(state, 'choose_hub');
      effects = [...stop, 'forget_local_credential', 'show_reset_recovery'];
      break;
    case 'auth_disabled':
      detach(state, 'unprotected');
      effects = [...stop, 'detach_old_profile', 'show_auth_disabled'];
      break;
    default:
      throw new Error('Unknown HTTP model event: ' + event.type);
  }
  return { state, effects: [...effects] };
}

function reduceRfTarget(previous, event) {
  const state = { ...previous };
  let effects;
  switch (event.type) {
    case 'cloud_lost':
      effects = ['show_local_control'];
      break;
    case 'control_requested':
      effects = [state.paired === 'unknown' ? 'show_radio_ownership_check'
        : state.paired === 'no' ? 'show_pairing_required'
        : state.link === 'down' ? 'show_hub_unavailable' : 'send_control_once'];
      break;
    case 'management_requested':
      state.management = 'awaiting_owner';
      effects = ['show_owner_handoff']; // Target design, NOT current RF enforcement.
      break;
    case 'link_lost':
    case 'remote_restart':
      Object.assign(state, { link: 'down', pending_controls: 0 });
      effects = ['discard_pending_controls',
        event.type === 'remote_restart' ? 'show_reconnecting' : 'show_hub_unavailable'];
      break;
    case 'link_restored':
      assert.equal(state.paired, 'yes');
      Object.assign(state, { link: 'up', pending_controls: 0 });
      effects = ['refresh_snapshot'];
      break;
    case 'owner_window_opened':
      state.window = 'open';
      effects = ['show_pairing_window'];
      break;
    case 'window_closed':
      state.window = 'closed';
      effects = ['show_pairing_retry'];
      break;
    case 'pair_confirmed':
      assert.equal(state.window, 'open');
      Object.assign(state, {
        paired: 'yes', link: 'up', window: 'closed', management: 'idle', pending_controls: 0,
      });
      effects = ['refresh_snapshot'];
      break;
    case 'unpair_confirmed':
    case 'reset_confirmed':
      Object.assign(state, {
        paired: event.type === 'reset_confirmed' ? 'unknown' : 'no',
        link: 'down', window: 'closed', management: 'idle', pending_controls: 0,
      });
      effects = event.type === 'reset_confirmed'
        ? ['discard_pending_controls', 'show_radio_ownership_check']
        : ['discard_pending_controls', 'forget_remote_configuration', 'show_pairing_required'];
      break;
    default:
      throw new Error('Unknown RF target event: ' + event.type);
  }
  return { state, effects };
}

test('fixture provenance and intended scope are explicit', () => {
  assert.equal(fixture.schema_version, 1);
  assert.equal(fixture.baseline.commit, 'c3b28ae292f6bb945a3160376515eb5909e7fd1e');
  assert.equal(fixture.baseline.session.ttl_seconds, 86400);
  assert.equal(fixture.baseline.account_owned_pat.automatic_expiry_seconds, null);
  assert.equal(fixture.baseline.rf.owner_management_enforced, false);
  assert.equal(fixture.contract_status, 'proposed_client_contract_not_firmware_conformance');
  assert.equal(new Set(fixture.cases.map(c => c.id)).size, fixture.cases.length);
});

for (const scenario of fixture.cases) {
  test(scenario.model + ': ' + scenario.id, () => {
    assert.ok(['http', 'rf_target'].includes(scenario.model));
    let state = { ...fixture.initial_states[scenario.model], ...scenario.initial };
    const reduce = scenario.model === 'http' ? reduceHttp : reduceRfTarget;
    for (const [index, step] of scenario.steps.entries()) {
      const label = scenario.id + ' step ' + (index + 1) + ' (' + step.event.type + ')';
      const before = { ...state };
      const result = reduce(state, step.event);
      assert.deepEqual(state, before, label + ': input state must remain immutable');
      for (const [key, expected] of Object.entries(step.expect)) {
        assert.ok(Object.hasOwn(result.state, key), label + ': unknown projected field ' + key);
        assert.deepEqual(result.state[key], expected, label + ': ' + key);
      }
      assert.deepEqual(result.effects, step.effects, label + ': exact one-shot effects');
      state = result.state;
      // These checks span all traces and are independent of individual expected projections.
      if (scenario.model === 'http') {
        if (state.status === 'ready') {
          assert.ok(['session', 'pat'].includes(state.credential), label);
          assert.ok(['operator', 'owner'].includes(state.role), label);
        } else {
          assert.ok(!result.effects.includes('send_control_once'), label);
          assert.ok(!result.effects.includes('confirm_management'), label);
        }
        if (state.status === 'sign_in_required') {
          assert.equal(state.credential, 'none', label);
          assert.equal(state.reconnect, 'paused', label);
          assert.equal(state.pending_controls, 0, label);
        }
        if (result.effects.includes('confirm_management')) assert.equal(state.role, 'owner', label);
      } else {
        assert.equal(state.credential, 'none', label + ': RF never gains a human credential');
        if (result.effects.includes('send_control_once')) {
          assert.equal(state.paired, 'yes', label);
          assert.equal(state.link, 'up', label);
        }
      }
      if (result.effects.includes('discard_pending_controls')
          || result.effects.includes('refresh_snapshot')) {
        assert.equal(state.pending_controls, 0, label + ': recovery cannot replay controls');
      }
    }
  });
}
