<script lang="ts">
  // In-app support dialog, as in CACalm. Every link, number and address comes from donation.json.
  import { Modal } from '@cecepazhar/caui';
  import donation from '$lib/data/donation.json';
  import { closeSupportDialog, getSupport } from '$lib/stores/support.svelte';
  import { openExternalUrl } from '$lib/utils/url';
  import { getLocale, t } from '$lib/i18n/index.svelte';

  const support = getSupport();

  let open = $state(true);
  let showQris = $state(false);
  let showBank = $state(false);
  let copied = $state('');

  // QRIS and the bank number start hidden, and the Modal starts open, every time.
  $effect(() => {
    if (!support.open) {
      open = true;
      showQris = false;
      showBank = false;
    }
  });

  const lang = $derived(getLocale() === 'id' ? 'id' : 'en');
  const named = (text: string) => text.replaceAll('{product}', 'CATerm');

  async function copy(what: 'bank' | 'btc', value: string) {
    await navigator.clipboard.writeText(value);
    copied = what;
    setTimeout(() => (copied = ''), 2000);
  }

  const ROW =
    'w-full flex items-center gap-3 rounded-xl p-3 text-left border border-[var(--ca-border)] hover:border-sky-500/50 transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-sky-500';
  const MUTED = 'text-neutral-500 dark:text-neutral-400';
</script>

{#snippet label(name: string, desc: string)}
  <span class="min-w-0 flex-1">
    <span class="block text-sm font-semibold">{name}</span>
    <span class="block text-xs {MUTED}">{desc}</span>
  </span>
{/snippet}

{#if support.open}
  <Modal bind:open onclose={closeSupportDialog} title={named(donation.dialog.title[lang])} size="xl">
    <div class="grid gap-4 md:grid-cols-[minmax(0,1fr)_230px] md:items-start">
      <div class="space-y-3">
        <div class="flex items-center gap-3">
          <img src="/support/avatar.png" alt="" class="w-16 h-16 shrink-0 rounded-full object-cover bg-white" />
          <div>
            <div class="text-sm font-semibold">{donation.founder.name}</div>
            <div class="text-xs {MUTED}">{donation.founder.title}</div>
          </div>
        </div>
        <p class="text-sm">{named(donation.dialog.intro[lang])}</p>

        {#each donation.links as item (item.id)}
          <button type="button" class={ROW} onclick={() => void openExternalUrl(item.url)}>
            {@render label(item.label, item.desc[lang])}
            <span aria-hidden="true" class={MUTED}>↗</span>
          </button>
        {/each}

        {#if donation.qris.show}
          <button type="button" class={ROW} aria-expanded={showQris} onclick={() => (showQris = !showQris)}>
            {@render label('QRIS', donation.qris.desc[lang])}
            <span class="text-xs {MUTED}">{showQris ? t('support.hide') : t('support.show')}</span>
          </button>
          {#if showQris}
            <img src="/support/qris.png" alt="QRIS {donation.qris.merchant}" class="mx-auto w-full max-w-[260px] rounded-lg bg-white" />
          {/if}
        {/if}

        <button type="button" class={ROW} aria-expanded={showBank} onclick={() => (showBank = !showBank)}>
          {@render label(donation.bank.name, donation.bank.desc[lang])}
          <span class="text-xs {MUTED}">{showBank ? t('support.hide') : t('support.show')}</span>
        </button>
        {#if showBank}
          <div class="rounded-xl border border-[var(--ca-border)] p-3 text-center space-y-1">
            <p class="text-xs {MUTED}">{t('support.bankCode', { code: donation.bank.code })}</p>
            <code class="block text-lg select-all">{donation.bank.number}</code>
            <p class="text-xs {MUTED}">{donation.bank.holder}</p>
            <button type="button" class="rounded-full px-3 py-1.5 text-xs border border-[var(--ca-border)]" onclick={() => void copy('bank', donation.bank.number)}>
              {copied === 'bank' ? t('support.copied') : t('support.copyNumber')}
            </button>
          </div>
        {/if}

        <p class="text-xs {MUTED}">{named(donation.dialog.footer[lang])}</p>
      </div>

      {#if donation.btc.show}
        <figure class="rounded-xl border border-[var(--ca-border)] p-3 text-center">
          <figcaption class="mb-2 text-xs font-semibold">{t('support.btc')}</figcaption>
          <img src="/support/btc.png" alt="QR {donation.btc.address}" class="mx-auto w-full max-w-[180px] rounded-lg bg-white" />
          <code class="mt-2 block break-all text-[11px] select-all {MUTED}">{donation.btc.address}</code>
          <button type="button" class="mt-2 rounded-full px-3 py-1.5 text-xs border border-[var(--ca-border)]" onclick={() => void copy('btc', donation.btc.address)}>
            {copied === 'btc' ? t('support.copied') : t('support.copyAddress')}
          </button>
        </figure>
      {/if}
    </div>
  </Modal>
{/if}
