import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { WindowsAccounts } from '../../lib/platform/windows-accounts';
import SignInCard from './SignInCard.svelte';
describe('Windows Hub sign-in card', () => {
  it.each(['once', 'remember'])(
    'requires an explicit %s action after assisted paste',
    async (mode) => {
      const user = userEvent.setup();
      const signIn = vi.fn().mockResolvedValue(undefined);
      const windows = new WindowsAccounts(async () => {
        throw new Error('unexpected call');
      });
      windows.selected = {
        epoch: 1,
        origin: 'http://192.168.1.86:8089',
        name: 'Test Hub',
        canRemember: true,
        autoFill: 'https://harmony-ng.downwithmusk.ca/',
        warning: 'Unencrypted HTTP',
        saved: [],
      };
      render(SignInCard, { props: { windows, signIn } });
      expect(screen.getByText(/Test Hub/)).toHaveTextContent('192.168.1.86:8089');
      const name = screen.getByLabelText('User name');
      expect(name).toHaveValue('admin');
      await user.clear(name);
      await user.type(name, 'operator');
      const password = screen.getByLabelText('Password');
      expect(password).toHaveAttribute('type', 'password');
      await user.click(password);
      await user.paste('sample entry');
      await user.keyboard('{Enter}');
      await user.click(screen.getByRole('button', { name: /show password/i }));
      expect(password).toHaveAttribute('type', 'text');
      expect(signIn).not.toHaveBeenCalled();
      await user.click(screen.getByRole('button', { name: 'Password manager help' }));
      await user.click(screen.getByRole('button', { name: 'Copy AutoFill URL' }));
      expect(await navigator.clipboard.readText()).toBe('https://harmony-ng.downwithmusk.ca/');
      expect(signIn).not.toHaveBeenCalled();
      await user.click(
        screen.getByRole('button', {
          name: mode === 'remember' ? 'Sign in and remember' : 'Sign in once',
        }),
      );
      expect(signIn).toHaveBeenCalledWith('operator', 'sample entry', mode);
      expect(screen.getByLabelText('Password')).toHaveValue('');
      expect(screen.getByLabelText('Password')).toHaveAttribute('type', 'password');
    },
  );
});
