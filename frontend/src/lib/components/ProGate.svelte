<script lang="ts">
  import type { Snippet } from 'svelte';
  import { Button, ProGate as CaiProGate } from '@cecepazhar/caui';
  import { getPro } from '$lib/stores/pro.svelte';
  import { openExternalUrl } from '$lib/utils/url';
  import { pricingUrl } from '$lib/appInfo';
  import { t } from '$lib/i18n/index.svelte';
  import { PRO_PRICING, serialPrice } from '$lib/pro/pricing';

  interface Props {
    title?: string;
    description?: string;
    children?: Snippet;
  }

  let { title, description, children }: Props = $props();

  const pro = getPro();
  const resolvedTitle = $derived(title ?? t('pro.gate.defaultTitle'));
  const resolvedDesc = $derived(description ?? t('pro.gate.defaultDesc'));
  // One price, paid once (serial-only v2.1.50). HOLD(serial-v1): the monthly subscription price
  // and the trial footnote are gone with the subscription.
  const price = $derived(serialPrice());
  // The Community app does not contain the Pro features: a serial (even a valid one already on
  // this device) opens nothing here, so the gate points to the official app instead.
  const community = $derived(pro.isCommunityEdition);

  function handleUpgrade() {
    openExternalUrl(pricingUrl());
  }
</script>

{#if community || !pro.isPro}
  <div class="relative w-full h-full min-h-[220px] rounded-xl overflow-hidden border border-neutral-200/80 dark:border-neutral-800 bg-neutral-50/50 dark:bg-neutral-900/50">
    <!-- Blurred Background Content Preview -->
    <div class="filter blur-md pointer-events-none select-none opacity-30 p-4 w-full h-full" aria-hidden="true">
      {@render children?.()}
    </div>

    <!-- Dark Overlay with Gold Lock Guard -->
    <div class="absolute inset-0 z-20 flex flex-col items-center justify-center p-6 text-center bg-black/60 backdrop-blur-md">
      <div class="w-14 h-14 rounded-2xl bg-amber-500/10 border border-amber-500/30 flex items-center justify-center text-2xl shadow-lg mb-3 shadow-amber-500/5 animate-pulse">
        <svg class="w-6 h-6 text-amber-400" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="11" width="18" height="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0110 0v4"/></svg>
      </div>

      <h3 class="text-base font-bold text-white tracking-tight mb-1">
        {resolvedTitle}
      </h3>

      <p class="text-xs text-neutral-300 max-w-sm mb-5 leading-relaxed">
        {community ? t('pro.gate.communityDesc') : resolvedDesc}
      </p>

      {#if !community && pro.needsRenewal}
        <p class="text-xs text-amber-300 max-w-sm -mt-2 mb-4 leading-relaxed" role="status">
          {t('pro.renewal.needed')}
        </p>
      {/if}

      <div class="flex items-center gap-3">
        <Button
          type="button"
          variant="primary"
          size="md"
          onclick={handleUpgrade}
          class="bg-gradient-to-r from-amber-500 to-amber-600 hover:from-amber-400 hover:to-amber-500 text-neutral-950 font-semibold tracking-wide border-0 shadow-md transform hover:scale-[1.02] active:scale-[0.98]"
        >
          {community ? t('pro.gate.communityCta') : t('pro.gate.buyCta', { price })}
        </Button>
        {#if !community}
          <a
            href="/settings?tab=subscription"
            class="px-4 py-2 rounded-lg border border-neutral-600 hover:border-neutral-400 text-neutral-300 hover:text-white text-xs font-medium transition-colors"
          >
            {t('pro.gate.enterSerial')}
          </a>
        {/if}
      </div>

      <p class="mt-4 text-[11px] text-neutral-400">
        {t('pro.gate.footnote', { major: PRO_PRICING.serial.updatesMajor })}
      </p>
    </div>
  </div>
{:else}
  <CaiProGate locked={pro && !pro.isPro} featureName={resolvedTitle} onUpgrade={handleUpgrade}>
    {@render children?.()}
  </CaiProGate>
{/if}
