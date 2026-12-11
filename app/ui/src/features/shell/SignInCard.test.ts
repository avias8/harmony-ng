import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { SignInError } from '../../lib/services/auth';
import SignInCard from './SignInCard.svelte';

describe('SignInCard', () => {
  it('signs in with the typed name and password', async () => {
    const signIn = vi.fn(() => Promise.resolve());
    render(SignInCard, { props: { signIn, hubName: 'Theatre Hub' } });
    expect(screen.getByText(/Theatre Hub/)).toBeInTheDocument();
    await userEvent.type(screen.getByLabelText('User name'), ' avi ');
    await userEvent.type(screen.getByLabelText('Password'), 'secret');
    await userEvent.click(screen.getByRole('button', { name: 'Sign in' }));
    expect(signIn).toHaveBeenCalledWith('avi', 'secret');
  });

  it('shows a wrong password inline', async () => {
    const signIn = vi.fn(() => Promise.reject(new SignInError('invalid', 'Invalid')));
    render(SignInCard, { props: { signIn } });
    await userEvent.type(screen.getByLabelText('User name'), 'avi');
    await userEvent.type(screen.getByLabelText('Password'), 'nope');
    await userEvent.click(screen.getByRole('button', { name: 'Sign in' }));
    expect(await screen.findByText('Wrong user name or password.')).toBeInTheDocument();
  });

  it('says how long a locked address waits', async () => {
    const signIn = vi.fn(() => Promise.reject(new SignInError('locked', 'Locked', 8)));
    render(SignInCard, { props: { signIn } });
    await userEvent.type(screen.getByLabelText('User name'), 'avi');
    await userEvent.type(screen.getByLabelText('Password'), 'nope');
    await userEvent.click(screen.getByRole('button', { name: 'Sign in' }));
    expect(await screen.findByText(/Wait 8 seconds/)).toBeInTheDocument();
  });
});
