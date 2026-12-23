<script lang="ts">
  import { Button, Input, Modal } from '@cecepazhar/caui';
  import { vaultReprompt } from '$lib/api/vaultItems';
  import { t } from '$lib/i18n/index.svelte';

  // Asks for the master password again. `ask(scope)` resolves to whether it was confirmed.
  let open = $state(false);
  let scope = '';
  let password = $state('');
  let error = $state('');
  let checking = $state(false);
  let done: ((confirmed: boolean) => void) | null = null;

  export function ask(forScope: string): Promise<boolean> {
    finish(false);
    scope = forScope;
    open = true;
    return new Promise((resolve) => (done = resolve));
  }

  function finish(confirmed: boolean) {
    open = false;
    password = '';
    error = '';
    done?.(confirmed);
    done = null;
  }

  async function submit(e: Event) {
    e.preventDefault();
    if (!password || checking) return;
    checking = true;
    error = '';
    try {
      await vaultReprompt(scope, password);
      finish(true);
    } catch {
      error = t('vaultItems.wrongMaster');
      password = '';
    } finally {
      checking = false;
    }
  }
</script>

<Modal bind:open title={t('vaultItems.repromptTitle')} size="sm" onclose={() => finish(false)}>
  <form id="master-password-form" onsubmit={submit} class="space-y-3 text-xs">
    <p class="text-neutral-600 dark:text-neutral-400">{t('vaultItems.repromptBody')}</p>
    <Input
      id="reprompt-password"
      type="password"
      label={t('lock.masterPassword')}
      bind:value={password}
      {error}
      autofocus
    />
  </form>
  {#snippet footer()}
    <Button variant="secondary" size="sm" onclick={() => finish(false)}>{t('common.cancel')}</Button>
    <Button variant="info" size="sm" type="submit" form="master-password-form" loading={checking} disabled={!password || checking}>
      {t('vaultItems.unlock')}
    </Button>
  {/snippet}
</Modal>
