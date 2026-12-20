<script lang="ts">
  // HOLD(serial-v1): not imported anywhere in v2.1.50 (serial-only release, no account sign-in)
  // and its Tauri commands are not registered. Kept as it is so it can be restored later.
  //
  // Sign in / create account / forgot password for CATerm Pro. Used on the lock screen (before
  // the vault is open — the backend holds the session until unlock) and in Settings.
  // The Pro password is deliberately separate from the vault master password.
  import { Button } from '@cecepazhar/caui';
  import { t, getLocale } from '$lib/i18n/index.svelte';
  import { proErrorCode, type ProAccount } from '$lib/api/pro';
  import { proLogin, proRegister, proResendVerification, proForgotPassword } from '$lib/api/proHold';
  import { errorText } from '$lib/errors';

  let { onSignedIn }: { onSignedIn: (account: ProAccount) => void } = $props();

  type Mode = 'login' | 'register' | 'forgot' | 'checkEmail';
  let mode = $state<Mode>('login');
  let name = $state('');
  let email = $state('');
  let password = $state('');
  let confirm = $state('');
  let busy = $state(false);
  let error = $state('');
  let errorCode = $state<string | null>(null);
  let notice = $state('');

  const INPUT =
    'w-full px-3 py-2.5 bg-white dark:bg-neutral-900 border border-neutral-300 dark:border-neutral-800 rounded-lg text-sm text-neutral-900 dark:text-white placeholder-neutral-400 dark:placeholder-neutral-600 focus:outline-none focus:border-sky-500 transition-colors';
  const LABEL = 'block text-xs font-semibold uppercase tracking-wider text-neutral-500 dark:text-neutral-400 mb-1.5';
  const LINK = 'text-sky-600 dark:text-sky-400 hover:underline font-medium';

  function switchMode(next: Mode) {
    mode = next;
    error = '';
    errorCode = null;
    notice = '';
  }

  function fail(err: unknown) {
    errorCode = proErrorCode(err);
    const key = errorCode ? `pro.errors.${errorCode}` : '';
    const translated = key ? t(key) : '';
    error = translated && translated !== key ? translated : errorText(err);
  }

  async function submit(event: Event) {
    event.preventDefault();
    error = '';
    errorCode = null;
    notice = '';
    if (mode === 'register' && password !== confirm) {
      error = t('pro.errors.PASSWORD_MISMATCH');
      return;
    }
    busy = true;
    try {
      if (mode === 'login') {
        const account = await proLogin(email, password);
        password = '';
        onSignedIn(account);
      } else if (mode === 'register') {
        await proRegister(email, password, name, getLocale());
        password = '';
        confirm = '';
        switchMode('checkEmail');
      } else if (mode === 'forgot') {
        await proForgotPassword(email, getLocale());
        notice = t('pro.login.resetSent');
      }
    } catch (err) {
      fail(err);
    } finally {
      busy = false;
    }
  }

  async function resendVerification() {
    busy = true;
    try {
      await proResendVerification(email);
      notice = t('pro.login.verificationResent');
      error = '';
      errorCode = null;
    } catch (err) {
      fail(err);
    } finally {
      busy = false;
    }
  }

  async function sendSetPasswordLink() {
    busy = true;
    try {
      await proForgotPassword(email, getLocale());
      notice = t('pro.login.resetSent');
      error = '';
      errorCode = null;
    } catch (err) {
      fail(err);
    } finally {
      busy = false;
    }
  }
</script>

<div class="space-y-4">
  <div class="text-center space-y-1">
    <h3 class="text-base font-bold text-neutral-900 dark:text-white">
      {mode === 'register' ? t('pro.login.registerTitle') : mode === 'forgot' ? t('pro.login.forgotTitle') : mode === 'checkEmail' ? t('pro.login.checkEmailTitle') : t('pro.login.title')}
    </h3>
    <p class="text-xs text-neutral-500 dark:text-neutral-400">
      {mode === 'checkEmail' ? t('pro.login.checkEmailBody', { email }) : t('pro.login.separateNote')}
    </p>
  </div>

  {#if error}
    <div class="p-3 text-xs rounded-lg bg-rose-500/10 border border-rose-500/30 text-rose-700 dark:text-rose-400 space-y-1.5" role="alert">
      <p>{error}</p>
      {#if errorCode === 'EMAIL_NOT_VERIFIED'}
        <Button type="button" variant="ghost" size="sm" class="{LINK} !p-0" disabled={busy} onclick={resendVerification}>{t('pro.login.resendVerification')}</Button>
      {:else if errorCode === 'PASSWORD_NOT_SET'}
        <Button type="button" variant="ghost" size="sm" class="{LINK} !p-0" disabled={busy} onclick={sendSetPasswordLink}>{t('pro.login.sendSetPassword')}</Button>
      {/if}
    </div>
  {/if}
  {#if notice}
    <div class="p-3 text-xs rounded-lg bg-emerald-500/10 border border-emerald-500/30 text-emerald-700 dark:text-emerald-400" role="status">{notice}</div>
  {/if}

  {#if mode === 'checkEmail'}
    <div class="flex flex-col gap-2 text-xs text-center">
      <Button type="button" variant="ghost" size="sm" class="{LINK} !p-0" disabled={busy} onclick={resendVerification}>{t('pro.login.resendVerification')}</Button>
      <Button type="button" variant="ghost" size="sm" class="{LINK} !p-0" onclick={() => switchMode('login')}>{t('pro.login.backToLogin')}</Button>
    </div>
  {:else}
    <form onsubmit={submit} class="space-y-3">
      {#if mode === 'register'}
        <div>
          <label for="pro-name" class={LABEL}>{t('pro.login.name')}</label>
          <input id="pro-name" type="text" bind:value={name} maxlength="64" autocomplete="name" class={INPUT} />
        </div>
      {/if}
      <div>
        <label for="pro-email" class={LABEL}>{t('pro.login.email')}</label>
        <input id="pro-email" type="email" bind:value={email} required autocomplete="email" class={INPUT} />
      </div>
      {#if mode !== 'forgot'}
        <div>
          <label for="pro-password" class={LABEL}>{t('pro.login.password')}</label>
          <input id="pro-password" type="password" bind:value={password} required minlength="8" autocomplete={mode === 'register' ? 'new-password' : 'current-password'} class={INPUT} />
        </div>
      {/if}
      {#if mode === 'register'}
        <div>
          <label for="pro-confirm" class={LABEL}>{t('pro.login.confirmPassword')}</label>
          <input id="pro-confirm" type="password" bind:value={confirm} required minlength="8" autocomplete="new-password" class={INPUT} />
        </div>
      {/if}

      <Button
        type="submit"
        variant="primary"
        disabled={busy}
        loading={busy}
        class="w-full !py-2.5 !bg-sky-600 hover:!bg-sky-500 disabled:opacity-50 text-white font-medium rounded-lg shadow-sm transition-colors text-sm justify-center"
      >
        {#if busy}
          {t('pro.login.working')}
        {:else if mode === 'register'}
          {t('pro.login.createAccount')}
        {:else if mode === 'forgot'}
          {t('pro.login.sendResetLink')}
        {:else}
          {t('pro.login.signIn')}
        {/if}
      </Button>
    </form>

    <div class="flex items-center justify-between text-xs">
      {#if mode === 'login'}
        <Button type="button" variant="ghost" size="sm" class="{LINK} !p-0" onclick={() => switchMode('register')}>{t('pro.login.noAccount')}</Button>
        <Button type="button" variant="ghost" size="sm" class="{LINK} !p-0" onclick={() => switchMode('forgot')}>{t('pro.login.forgot')}</Button>
      {:else}
        <Button type="button" variant="ghost" size="sm" class="{LINK} !p-0" onclick={() => switchMode('login')}>{t('pro.login.backToLogin')}</Button>
      {/if}
    </div>
  {/if}
</div>
