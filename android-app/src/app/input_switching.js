import { escapeHtml as esc } from '../html_escape.js';
import { t } from '../i18n.js';

const control = 'form-control form-control-sm';
const options = (values, selected) => values.map(v =>
  `<option value="${esc(v)}" ${v === selected ? 'selected' : ''}>${esc(v)}</option>`).join('');

export function activityInputPicker(device, target) {
  const inputs = device?.inputSwitching?.inputs;
  if (!Array.isArray(inputs) || !inputs.length) return '';
  return `<label class="mini muted" style="flex-basis:100%">${t('source_target')}
    <select class="${control} act-input-target">
      <option value="">${t('source_leave')}</option>${options(inputs, target)}
    </select></label>`;
}

export function inputSettings(mode, fields, direct) {
  if (!mode) return null;
  const inputs = mode === 'direct' ? direct : fields.inputs.split(/\r?\n/).map(v => v.trim()).filter(Boolean);
  const menu = mode === 'fixed' || mode === 'current';
  const profile = { mode, inputs, stepDelayMs: Number(fields.stepDelayMs) };
  if (mode !== 'direct') profile.next = fields.next;
  if (menu) {
    profile.open = fields.open;
    profile.menuDelayMs = Number(fields.menuDelayMs);
    if (fields.confirm) profile.confirm = fields.confirm;
    if (mode === 'current' && fields.previous) profile.previous = fields.previous;
  }
  const validTime = v => Number.isInteger(v) && v >= 100 && v <= 5000;
  if (inputs.length < (mode === 'direct' ? 1 : 2) || inputs.length > 32 ||
      new Set(inputs).size !== inputs.length || !validTime(profile.stepDelayMs) ||
      (mode !== 'direct' && !profile.next) || (menu && (!profile.open || !validTime(profile.menuDelayMs)))) {
    throw new Error(t('source_invalid'));
  }
  return profile;
}

export function renderInputSwitching(root, dev, client) {
  if (!root) return;
  root.replaceChildren();
  if (!dev || !client || dev.type === 'HomeAssistant') return;
  const panel = document.createElement('details');
  panel.style.cssText = 'margin:10px 0;padding:8px 0;border-top:1px solid var(--border)';
  panel.innerHTML = `<summary style="cursor:pointer;font-weight:600">${t('source_setup')}</summary>
    <div class="source-editor"></div><div role="status" class="mini muted"></div>`;
  root.appendChild(panel);
  const editor = panel.querySelector('.source-editor');
  const status = panel.querySelector('[role=status]');
  const deviceId = String(dev.id);
  const position = input => client.postJson('/api/input-position', { deviceId, input });
  const keys = (dev.commands || []).map(c => c.name).filter(Boolean);
  const showError = err => { status.textContent = err.message; };

  function draw(profile, estimate) {
    const labels = { open: t('source_open'), next: t('source_next'), previous: t('source_previous'), confirm: t('source_confirm') };
    const modes = { off: t('source_off'), direct: t('source_direct'), current: t('source_current'),
      fixed: t('source_fixed'), cycle: t('source_cycle') };
    const select = key => `<label class="mini">${labels[key]}
      <select class="${control}" name="${key}"><option value="">—</option>${options(keys, profile[key])}</select></label>`;
    const wait = (key, caption, ms) => `<label class="mini">${caption}
      <input class="${control}" name="${key}DelayMs" type="number" min="100" max="5000" value="${esc(ms)}"></label>`;
    const tracked = ['cycle', 'current'].includes(profile.mode);
    editor.innerHTML = `
      ${tracked ? `<p class="mini muted">${t('source_sync_hint')}</p>
        <div style="display:flex;gap:6px;align-items:center">
        <select class="${control}" aria-label="${t('source_sync')}" name="position">
          <option value="">${t('source_unknown')}</option>${options(profile.inputs, estimate)}</select>
        <button type="button" class="btn btn-secondary btn-xs sync">${t('source_sync')}</button></div>` : ''}
      <select class="${control}" name="mode" style="margin:10px 0" aria-label="${t('source_setup')}">
        ${Object.entries(modes).map(([m, caption]) =>
          `<option value="${m === 'off' ? '' : m}" ${m === profile.mode ? 'selected' : ''}>${caption}</option>`).join('')}
      </select>
      <div class="discrete"><p class="mini muted">${t('source_discrete')}</p>
        <div style="max-height:180px;overflow:auto">${keys.map(k =>
          `<label style="display:block;padding:4px"><input type="checkbox" value="${esc(k)}"
          ${profile.mode === 'direct' && profile.inputs.includes(k) ? 'checked' : ''}> ${esc(k)}</label>`).join('')}</div></div>
      <label class="ordered mini muted">${t('source_order')}
        <textarea class="${control}" name="inputs" rows="4" placeholder="HDMI 1&#10;HDMI 2&#10;HDMI 3">${esc((profile.inputs || []).join('\n'))}</textarea>
      </label>
      <div style="display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:8px;margin:8px 0">
        ${select('open')}${select('next')}${select('previous')}${select('confirm')}
        ${wait('menu', t('source_wait'), profile.menuDelayMs ?? 600)}${wait('step', t('source_gap'), profile.stepDelayMs ?? 250)}
      </div>
      <button type="button" class="btn btn-secondary btn-xs save">${t('source_save')}</button>`;
    const field = key => editor.querySelector(`[name="${key}"]`);
    const mode = field('mode');
    function update() {
      const menu = ['current', 'fixed'].includes(mode.value);
      editor.querySelector('.discrete').hidden = mode.value !== 'direct';
      editor.querySelector('.ordered').hidden = !menu && mode.value !== 'cycle';
      for (const k of ['open', 'confirm', 'menuDelayMs']) field(k).parentElement.hidden = !menu;
      field('next').parentElement.hidden = !menu && mode.value !== 'cycle';
      field('previous').parentElement.hidden = mode.value !== 'current';
      field('stepDelayMs').parentElement.hidden = !mode.value;
    }
    mode.onchange = update;
    update();
    editor.querySelector('.sync')?.addEventListener('click', async () => {
      try {
        const reply = await position(field('position').value);
        status.textContent = reply.input || t('source_unknown');
      } catch (err) { showError(err); }
    });
    editor.querySelector('.save').onclick = async event => {
      const button = event.currentTarget;
      button.disabled = true;
      try {
        const fields = Object.fromEntries([...editor.querySelectorAll('[name]')].map(el => [el.name, el.value]));
        const direct = [...editor.querySelectorAll('input:checked')].map(el => el.value);
        const inputSwitching = inputSettings(mode.value, fields, direct);
        const saved = await client.postJson('/api/device-save', { id: deviceId, inputSwitching });
        if (!saved.ok) throw new Error(saved.error || t('source_invalid'));
        dev.inputSwitching = inputSwitching;
        await refresh();
        status.textContent = t('source_saved');
      } catch (err) { showError(err); }
      finally { button.disabled = false; }
    };
  }

  async function refresh() {
    const profile = dev.inputSwitching || {};
    const estimate = ['cycle', 'current'].includes(profile.mode) ? (await position()).input : '';
    draw(profile, estimate);
  }
  panel.ontoggle = async () => {
    if (!panel.open) return;
    status.textContent = '';
    try {
      const info = await client.getStatus();
      if (!info?.capabilities?.includes('input_switching')) {
        status.textContent = t('source_unavailable');
        return;
      }
      await refresh();
    } catch (err) { showError(err); }
  };
}
