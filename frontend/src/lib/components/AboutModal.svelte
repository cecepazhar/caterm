<script lang="ts">
  import { Modal } from '@cecepazhar/caui';
  import { t } from '$lib/i18n/index.svelte';
  import Logo from './Logo.svelte';
  import SupportBlock from './SupportBlock.svelte';
  import { getPro } from '$lib/stores/pro.svelte';
  import { APP_VERSION, REPO_URL, WEBSITE_URL, AUTHOR_URL } from '$lib/appInfo';

  let { onClose }: { onClose: () => void } = $props();

  const pro = getPro();

  let open = $state(true);

  function handleClose() {
    open = false;
    onClose();
  }
</script>

<Modal
  bind:open={open}
  onclose={handleClose}
  title="CATerm"
  size="sm"
>
  <div class="text-center">
    <div class="flex justify-center mb-3">
      <Logo size={48} mode="brand" />
    </div>
    <p class="text-sm font-semibold text-neutral-900 dark:text-white">{t('support.madeBy')}</p>
    <p class="text-xs font-mono text-sky-600 dark:text-sky-400">v{APP_VERSION}</p>
    <p class="mt-3 text-sm text-neutral-500 dark:text-neutral-400">
      {t('about.tagline')}
    </p>

    <dl class="mt-5 text-xs text-left divide-y divide-neutral-100 dark:divide-neutral-800 border-y border-neutral-100 dark:border-neutral-800">
      <div class="flex justify-between py-2">
        <dt class="text-neutral-500">{t('about.license')}</dt>
        <dd class="text-neutral-900 dark:text-neutral-200 font-medium">{pro.isCommunityEdition ? 'MIT' : t('about.licensePro')}</dd>
      </div>
      <div class="flex justify-between py-2">
        <dt class="text-neutral-500">{t('about.website')}</dt>
        <dd>
          <a href={WEBSITE_URL} target="_blank" rel="noreferrer" class="text-sky-600 dark:text-sky-400 hover:underline font-mono">caterm.fathforce.com</a>
        </dd>
      </div>
      <div class="flex justify-between py-2">
        <dt class="text-neutral-500">{t('about.source')}</dt>
        <dd>
          <a href={REPO_URL} target="_blank" rel="noreferrer" class="text-sky-600 dark:text-sky-400 hover:underline font-mono">cecepazhar/caterm</a>
        </dd>
      </div>
      <div class="flex justify-between py-2">
        <dt class="text-neutral-500">{t('about.builtBy')}</dt>
        <dd>
          <a href={AUTHOR_URL} target="_blank" rel="noreferrer" class="text-sky-600 dark:text-sky-400 hover:underline font-medium">Cecep Azhar</a>
        </dd>
      </div>
    </dl>

    <div class="mt-4">
      <SupportBlock />
    </div>

    <!-- Dedication Card -->
    <div class="mt-4 p-3 rounded-xl bg-sky-500/5 dark:bg-sky-500/10 border border-sky-500/20 dark:border-sky-500/30 text-left">
      <div class="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-sky-600 dark:text-sky-400 mb-1">
        <svg class="w-3 h-3 text-sky-500 shrink-0" fill="currentColor" viewBox="0 0 24 24">
          <path d="M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z"/>
        </svg>
        <span>{t('about.dedication')}</span>
      </div>
      <p class="text-xs text-neutral-600 dark:text-neutral-300 italic leading-relaxed">
        {t('about.dedicationText')}
      </p>
    </div>

    <div class="mt-4 text-[11px] text-neutral-500 dark:text-neutral-400 flex flex-col items-center justify-center gap-1">
      <div>
        {t('about.copyright')} <a href={AUTHOR_URL} target="_blank" rel="noreferrer" class="text-neutral-700 dark:text-neutral-300 hover:text-sky-600 dark:hover:text-sky-400 hover:underline font-medium">Cecep Azhar</a>
      </div>
      <div class="flex items-center gap-1.5 text-neutral-400 dark:text-neutral-500">
        <span>{t('about.builtWithLove')}</span>
        <svg class="w-3 h-3 text-rose-500 fill-rose-500 inline-block shrink-0" viewBox="0 0 24 24" aria-label={t('about.love')}>
          <path d="M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z"/>
        </svg>
        <span>{t('about.fromIndonesia')}</span>
        <span class="inline-flex items-center justify-center overflow-hidden rounded-sm border border-neutral-300 dark:border-neutral-700 w-4 h-2.5 shrink-0" title="Indonesia">
          <svg viewBox="0 0 3 2" class="w-full h-full">
            <rect width="3" height="1" fill="#e70011"/>
            <rect y="1" width="3" height="1" fill="#ffffff"/>
          </svg>
        </span>
      </div>
    </div>
  </div>
</Modal>