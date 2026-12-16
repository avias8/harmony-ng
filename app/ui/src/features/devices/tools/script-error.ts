import { t } from '../../../lib/i18n/index.svelte';
import type { BtScriptError } from './bt-macro.svelte';
export function describe(error: BtScriptError): string {
  if (error.reason === 'empty') return t('bt_tool.script_empty');
  if (error.reason === 'chars') {
    return t('bt_tool.script_chars', { line: error.line, chars: error.chars.join(' ') });
  }
  const messages = {
    syntax: 'bt_tool.script_syntax',
    wait: 'bt_tool.script_wait',
    key: 'bt_tool.script_key',
    text: 'bt_tool.script_text',
  } as const;
  return t(messages[error.reason], { line: error.line });
}
