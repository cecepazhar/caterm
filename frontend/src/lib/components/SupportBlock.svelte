<script lang="ts">
  // The support block every Fathforce app shows, in this order: the story of the studio, the
  // sites, the donation note, "Support" (opens SupportDialog) and the founder.
  import donation from '$lib/data/donation.json';
  import { openSupportDialog } from '$lib/stores/support.svelte';
  import { getLocale, t } from '$lib/i18n/index.svelte';

  // donation.json is written in Indonesian; other languages use the translation.
  const about = $derived(getLocale() === 'id' ? donation.about : t('support.about'));
  const note = $derived(getLocale() === 'id' ? donation.note : t('support.note'));
</script>

<div class="text-center space-y-3">
  <p class="text-xs text-neutral-600 dark:text-neutral-300 leading-relaxed">{about}</p>
  <div class="flex flex-wrap justify-center gap-2">
    {#each donation.sites as site (site)}
      <a href={site} target="_blank" rel="noreferrer" class="px-3 py-1.5 rounded-lg border border-neutral-200 dark:border-neutral-700 text-xs text-neutral-700 dark:text-neutral-300 hover:border-sky-500">{new URL(site).host}</a>
    {/each}
  </div>
  <p class="text-[11px] text-neutral-500 dark:text-neutral-400">{note}</p>
  <button type="button" onclick={openSupportDialog} class="inline-flex items-center justify-center px-5 py-2 rounded-lg bg-sky-600 hover:bg-sky-500 text-white text-sm font-semibold">{t('support.button')}</button>
  <div class="flex items-center justify-center gap-2 pt-1">
    <img src="/support/avatar.png" alt="" class="w-10 h-10 rounded-full bg-white object-cover" />
    <p class="text-xs text-neutral-700 dark:text-neutral-300">{donation.founder.name}, {donation.founder.title}</p>
  </div>
</div>
