<script lang="ts">
  import { onMount } from 'svelte';
  import { PageHeader, Badge, Button, Input, Modal, SearchInput, Select, Textarea } from '@cecepazhar/caui';
  import MasterPasswordPrompt from '$lib/components/MasterPasswordPrompt.svelte';
  import { listGroups, type GroupRecord } from '$lib/api/groups';
  import {
    copyVaultSecret,
    deleteVaultItem,
    getVaultItem,
    listVaultItems,
    needsReprompt,
    revealVaultSecret,
    saveVaultItem,
    type VaultFieldKind,
    type VaultItemDetail,
    type VaultItemKind,
    type VaultItemSummary
  } from '$lib/api/vaultItems';
  import { showToast, confirmModal } from '$lib/stores/uiNotifications.svelte';
  import { copyText } from '$lib/utils/clipboard';
  import { generatePassword } from '$lib/utils/password';
  import { openExternalUrl } from '$lib/utils/url';
  import { intlLocale, t } from '$lib/i18n/index.svelte';

  const VAULT_ICON = 'M5 4h14a1 1 0 011 1v13a1 1 0 01-1 1H5a1 1 0 01-1-1V5a1 1 0 011-1zm2 15v2m10-2v2M12 8.5a3 3 0 100 6 3 3 0 000-6zm0 0V7m0 9v-1.5m3-3h1.5M7.5 11.5H9';
  const KINDS: { id: VaultItemKind; path: string }[] = [
    { id: 'login', path: 'M16 7a4 4 0 11-8 0 4 4 0 018 0zM12 14a7 7 0 00-7 7h14a7 7 0 00-7-7z' },
    { id: 'api_key', path: 'M15 7a2 2 0 012 2m4 0a6 6 0 01-7.743 5.743L11 17H9v2H7v2H4a1 1 0 01-1-1v-2.586a1 1 0 01.293-.707l5.964-5.964A6 6 0 1121 9z' },
    { id: 'server', path: 'M5 12h14M5 12a2 2 0 01-2-2V6a2 2 0 012-2h14a2 2 0 012 2v4a2 2 0 01-2 2M5 12a2 2 0 00-2 2v4a2 2 0 002 2h14a2 2 0 002-2v-4a2 2 0 00-2-2m-2-4h.01M17 16h.01' },
    { id: 'note', path: 'M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z' }
  ];
  const FIELD_KINDS: VaultFieldKind[] = ['text', 'secret', 'url', 'date'];
  const EXPIRY_WARNING_DAYS = 14;
  /** A revealed secret hides itself again after this long. */
  const REVEAL_MS = 30_000;
  const NO_GROUP = 'none';

  interface FormField {
    key: number;
    id?: string;
    name: string;
    kind: VaultFieldKind;
    value: string;
    /** A stored secret that stays as it is unless something is typed. */
    stored: boolean;
  }

  let items = $state<VaultItemSummary[]>([]);
  let groups = $state<GroupRecord[]>([]);
  let loadError = $state('');
  let loaded = $state(false);

  let query = $state('');
  let kindFilter = $state<'all' | 'favorite' | VaultItemKind>('all');
  let groupFilter = $state('all');

  let prompt = $state<MasterPasswordPrompt>();
  let detail = $state<VaultItemDetail | null>(null);
  let detailOpen = $state(false);
  let revealed = $state<Record<string, string>>({});
  let revealTimers: Record<string, ReturnType<typeof setTimeout>> = {};

  let formOpen = $state(false);
  let saving = $state(false);
  let formError = $state('');
  let editing = $state<VaultItemDetail | null>(null);
  let form = $state(emptyForm());
  let formFields = $state<FormField[]>([]);
  let showPassword = $state(false);
  let genLength = $state('20');
  let genSymbols = $state(true);
  let nextKey = 0;

  function emptyForm() {
    return {
      kind: 'login' as VaultItemKind,
      title: '',
      username: '',
      url: '',
      groupId: NO_GROUP,
      tags: '',
      favorite: false,
      reprompt: false,
      expiresOn: '',
      password: '',
      notes: ''
    };
  }

  const groupById = $derived(new Map(groups.map((g) => [g.id, g])));
  const groupOptions = $derived(groups.map((g) => ({ value: g.id, label: g.name })));

  const visible = $derived.by(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    return items.filter((item) => {
      if (kindFilter === 'favorite' ? !item.favorite : kindFilter !== 'all' && item.kind !== kindFilter) return false;
      if (groupFilter === NO_GROUP ? item.groupId : groupFilter !== 'all' && item.groupId !== groupFilter) return false;
      if (words.length === 0) return true;
      const text = [
        item.title,
        item.username,
        item.url,
        groupById.get(item.groupId ?? '')?.name ?? '',
        t(`vaultItems.kinds.${item.kind}`),
        ...item.tags,
        ...item.fieldNames
      ]
        .join('\n')
        .toLowerCase();
      return words.every((word) => text.includes(word));
    });
  });

  onMount(() => {
    void refresh();
    return hideAll;
  });

  function errorText(err: any): string {
    return typeof err === 'string' ? err : err?.message || t('vaultItems.failed');
  }

  async function refresh() {
    try {
      [items, groups] = await Promise.all([listVaultItems(), listGroups()]);
      loadError = '';
    } catch (err) {
      loadError = errorText(err);
    } finally {
      loaded = true;
    }
  }

  /** Runs `action`; when the item is protected, asks for the master password and tries again. */
  async function guarded<T>(id: string, action: () => Promise<T>): Promise<T | undefined> {
    try {
      return await action();
    } catch (err) {
      if (!needsReprompt(err)) throw err;
      return (await prompt?.ask(id)) ? await action() : undefined;
    }
  }

  function daysLeft(date: string): number {
    const [y, m, d] = date.split('-').map(Number);
    const now = new Date();
    return Math.round((Date.UTC(y, m - 1, d) - Date.UTC(now.getFullYear(), now.getMonth(), now.getDate())) / 86_400_000);
  }

  function expiryBadge(item: VaultItemSummary): { variant: 'danger' | 'warning'; text: string } | null {
    if (!item.expiresOn) return null;
    const days = daysLeft(item.expiresOn);
    if (days < 0) return { variant: 'danger', text: t('vaultItems.expired') };
    if (days === 0) return { variant: 'danger', text: t('vaultItems.expiresToday') };
    if (days <= EXPIRY_WARNING_DAYS) return { variant: 'warning', text: t('vaultItems.expiresIn', { n: days }) };
    return null;
  }

  function dateTime(seconds: number): string {
    return new Date(seconds * 1000).toLocaleString(intlLocale(), { dateStyle: 'medium', timeStyle: 'short' });
  }

  const kindPath = (kind: VaultItemKind) => KINDS.find((k) => k.id === kind)?.path ?? VAULT_ICON;
  const secretLabel = (kind: VaultItemKind) => t(kind === 'api_key' ? 'vaultItems.apiKey' : 'vaultItems.password');

  // ---- Detail ----

  async function openDetail(id: string) {
    try {
      const item = await guarded(id, () => getVaultItem(id));
      if (!item) return;
      hideAll();
      detail = item;
      detailOpen = true;
    } catch (err) {
      showToast(errorText(err), 'error');
    }
  }

  function closeDetail() {
    detailOpen = false;
    detail = null;
    hideAll();
  }

  function hide(slot: string) {
    clearTimeout(revealTimers[slot]);
    delete revealTimers[slot];
    delete revealed[slot];
  }

  function hideAll() {
    Object.values(revealTimers).forEach(clearTimeout);
    revealTimers = {};
    revealed = {};
  }

  async function toggleReveal(id: string, slot: string) {
    if (slot in revealed) return hide(slot);
    try {
      const value = await guarded(id, () => revealVaultSecret(id, slot));
      if (value === undefined || detail?.id !== id) return;
      revealed[slot] = value;
      revealTimers[slot] = setTimeout(() => hide(slot), REVEAL_MS);
    } catch (err) {
      showToast(errorText(err), 'error');
    }
  }

  async function copySecret(id: string, slot: string) {
    try {
      const copied = await guarded(id, () => copyVaultSecret(id, slot));
      if (copied === undefined) return;
      showToast(t(copied ? 'vaultItems.secretCopied' : 'vaultItems.copyFailed'), copied ? 'success' : 'error');
    } catch (err) {
      showToast(errorText(err), 'error');
    }
  }

  async function copyPlain(value: string) {
    const copied = await copyText(value);
    showToast(t(copied ? 'vaultItems.copied' : 'vaultItems.copyFailed'), copied ? 'success' : 'error');
  }

  const isWebUrl = (url: string) => /^https?:\/\//i.test(url);

  async function remove(item: VaultItemDetail) {
    const confirmed = await confirmModal(
      t('vaultItems.deleteConfirm', { title: item.title }),
      t('vaultItems.deleteTitle'),
      true,
      t('common.delete'),
      t('common.cancel')
    );
    if (!confirmed) return;
    try {
      const done = await guarded(item.id, async () => {
        await deleteVaultItem(item.id);
        return true;
      });
      if (!done) return;
      closeDetail();
      showToast(t('vaultItems.deleted', { title: item.title }), 'success');
      await refresh();
    } catch (err) {
      showToast(errorText(err), 'error');
    }
  }

  // ---- Form ----

  function openForm(item: VaultItemDetail | null) {
    editing = item;
    form = item
      ? {
          kind: item.kind,
          title: item.title,
          username: item.username,
          url: item.url,
          groupId: item.groupId ?? NO_GROUP,
          tags: item.tags.join(', '),
          favorite: item.favorite,
          reprompt: item.reprompt,
          expiresOn: item.expiresOn ?? '',
          password: '',
          notes: item.notes
        }
      : { ...emptyForm(), groupId: groupById.has(groupFilter) ? groupFilter : NO_GROUP };
    formFields = (item?.fields ?? []).map((f) => ({
      key: nextKey++,
      id: f.id,
      name: f.name,
      kind: f.kind,
      value: f.value ?? '',
      stored: f.value === null
    }));
    showPassword = false;
    formError = '';
    closeDetail();
    formOpen = true;
  }

  function closeForm() {
    formOpen = false;
    editing = null;
    form = emptyForm();
    formFields = [];
  }

  function addField() {
    formFields.push({ key: nextKey++, name: '', kind: 'text', value: '', stored: false });
  }

  function fillGenerated() {
    form.password = generatePassword(Number(genLength), genSymbols);
    showPassword = true;
  }

  async function save(e: Event) {
    e.preventDefault();
    if (saving) return;
    if (!form.title.trim()) {
      formError = t('vaultItems.titleRequired');
      return;
    }
    if (formFields.some((f) => !f.name.trim())) {
      formError = t('vaultItems.fieldNameRequired');
      return;
    }
    saving = true;
    formError = '';
    const input = {
      id: editing?.id,
      kind: form.kind,
      title: form.title,
      username: form.username,
      url: form.url,
      groupId: form.groupId === NO_GROUP ? null : form.groupId,
      tags: form.tags.split(','),
      favorite: form.favorite,
      reprompt: form.reprompt,
      expiresOn: form.expiresOn || null,
      password: editing && !form.password ? null : form.password,
      notes: form.notes,
      fields: formFields.map((f) => ({
        id: f.id,
        name: f.name,
        kind: f.kind,
        value: f.stored && !f.value ? null : f.value
      }))
    };
    try {
      const saved = await guarded(editing?.id ?? '', () => saveVaultItem(input));
      if (!saved) return;
      closeForm();
      showToast(t('vaultItems.saved', { title: saved.title }), 'success');
      await refresh();
    } catch (err) {
      formError = errorText(err);
    } finally {
      saving = false;
    }
  }
</script>

<svelte:head>
  <title>{t('vaultItems.title')} · CATerm</title>
</svelte:head>

{#snippet icon(path: string, cls = 'w-4 h-4')}
  <svg class="{cls} shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={path} /></svg>
{/snippet}

{#snippet copyButton(label: string, onclick: () => void)}
  <Button variant="ghost" size="icon" title={t('vaultItems.copy', { label })} aria-label={t('vaultItems.copy', { label })} {onclick}>
    {@render icon('M8 16H6a2 2 0 01-2-2V6a2 2 0 012-2h8a2 2 0 012 2v2m-6 12h8a2 2 0 002-2v-8a2 2 0 00-2-2h-8a2 2 0 00-2 2v8a2 2 0 002 2z')}
  </Button>
{/snippet}

{#snippet plainRow(label: string, value: string, link = false)}
  <div class="flex items-center gap-2 px-3 py-2">
    <div class="min-w-0 flex-1">
      <div class="text-[11px] text-neutral-500">{label}</div>
      <div class="text-neutral-900 dark:text-white break-words select-text">{value || '—'}</div>
    </div>
    {#if link && isWebUrl(value)}
      <Button variant="ghost" size="icon" title={t('vaultItems.openUrl')} aria-label={t('vaultItems.openUrl')} onclick={() => openExternalUrl(value)}>
        {@render icon('M10 6H6a2 2 0 00-2 2v10a2 2 0 002 2h10a2 2 0 002-2v-4M14 4h6m0 0v6m0-6L10 14')}
      </Button>
    {/if}
    {#if value}{@render copyButton(label, () => copyPlain(value))}{/if}
  </div>
{/snippet}

{#snippet secretRow(id: string, label: string, slot: string)}
  {@const shown = slot in revealed}
  <div class="flex items-center gap-2 px-3 py-2">
    <div class="min-w-0 flex-1">
      <div class="text-[11px] text-neutral-500">{label}</div>
      <div class="font-mono text-neutral-900 dark:text-white break-all {shown ? 'select-text' : 'select-none'}">
        {shown ? revealed[slot] || '—' : '••••••••••••'}
      </div>
    </div>
    <Button
      variant="ghost"
      size="icon"
      title={t(shown ? 'vaultItems.hide' : 'vaultItems.show', { label })}
      aria-label={t(shown ? 'vaultItems.hide' : 'vaultItems.show', { label })}
      onclick={() => toggleReveal(id, slot)}
    >
      {@render icon(
        shown
          ? 'M3 3l18 18M10.584 10.587a2 2 0 002.828 2.83M9.363 5.365A9.466 9.466 0 0112 5c4.478 0 8.268 2.943 9.542 7a10.05 10.05 0 01-2.046 3.368M6.228 6.228A10.05 10.05 0 002.458 12c1.274 4.057 5.064 7 9.542 7a9.96 9.96 0 004.772-1.228'
          : 'M15 12a3 3 0 11-6 0 3 3 0 016 0zM2.458 12C3.732 7.943 7.523 5 12 5s8.268 2.943 9.542 7c-1.274 4.057-5.065 7-9.542 7S3.732 16.057 2.458 12z'
      )}
    </Button>
    {@render copyButton(label, () => copySecret(id, slot))}
  </div>
{/snippet}

<div class="max-w-5xl mx-auto space-y-6">
  <PageHeader icon={[VAULT_ICON]} accent="neutral" title={t('vaultItems.title')} subtitle={t('vaultItems.subtitle')}>
    {#snippet actions()}
      <Button variant="primary" class="h-9 px-3.5 rounded-xl shrink-0 shadow-xs" onclick={() => openForm(null)}>
        {@render icon('M12 5v14m7-7H5')}
        {t('vaultItems.add')}
      </Button>
    {/snippet}
  </PageHeader>

  <div class="space-y-3">
    <div class="flex flex-col sm:flex-row gap-3">
      <div class="flex-1"><SearchInput bind:value={query} placeholder={t('vaultItems.search')} size="md" /></div>
      <Select
        class="sm:w-56"
        bind:value={groupFilter}
        options={[
          { value: 'all', label: t('vaultItems.allGroups') },
          { value: NO_GROUP, label: t('vaultItems.noGroup') },
          ...groupOptions
        ]}
      />
    </div>
    <div class="flex items-center gap-1.5 overflow-x-auto pb-1">
      {#each ['all', 'favorite', ...KINDS.map((k) => k.id)] as const as filter}
        <Button
          variant={kindFilter === filter ? 'info' : 'ghost'}
          size="sm"
          class="shrink-0"
          aria-pressed={kindFilter === filter}
          onclick={() => (kindFilter = filter)}
        >
          {t(`vaultItems.kinds.${filter}`)}
        </Button>
      {/each}
      <span class="ml-auto pl-3 text-xs text-neutral-500 shrink-0">{t('vaultItems.count', { count: visible.length })}</span>
    </div>
  </div>

  {#if loadError}
    <p class="text-xs text-rose-600 dark:text-rose-400" role="alert">{loadError}</p>
  {:else if loaded && visible.length === 0}
    <div class="text-center py-16 px-4 bg-white dark:bg-neutral-900/40 rounded-2xl border border-neutral-200 dark:border-neutral-800 space-y-3">
      <div class="w-12 h-12 rounded-full bg-neutral-100 dark:bg-neutral-800 text-neutral-600 dark:text-neutral-400 flex items-center justify-center mx-auto">
        {@render icon(VAULT_ICON, 'w-6 h-6')}
      </div>
      <h3 class="text-sm font-semibold text-neutral-900 dark:text-white">
        {t(items.length ? 'vaultItems.noMatchTitle' : 'vaultItems.emptyTitle')}
      </h3>
      <p class="text-xs text-neutral-500 max-w-sm mx-auto">
        {t(items.length ? 'vaultItems.noMatchBody' : 'vaultItems.emptyBody')}
      </p>
      {#if !items.length}
        <Button variant="secondary" size="sm" onclick={() => openForm(null)}>{t('vaultItems.addFirst')}</Button>
      {/if}
    </div>
  {:else}
    <ul class="grid grid-cols-1 lg:grid-cols-2 gap-3">
      {#each visible as item (item.id)}
        {@const group = groupById.get(item.groupId ?? '')}
        {@const expiry = expiryBadge(item)}
        <li class="flex items-center gap-1 pr-2 bg-white dark:bg-neutral-900 border border-neutral-200 dark:border-neutral-800 rounded-2xl hover:border-neutral-300 dark:hover:border-neutral-700 transition-colors">
          <button type="button" class="flex-1 min-w-0 flex items-center gap-3 p-4 text-left cursor-pointer rounded-2xl" onclick={() => openDetail(item.id)}>
            <span class="w-9 h-9 rounded-xl bg-neutral-100 dark:bg-neutral-800 text-neutral-600 dark:text-neutral-300 flex items-center justify-center shrink-0">
              {@render icon(kindPath(item.kind))}
            </span>
            <span class="min-w-0 flex-1">
              <span class="flex items-center gap-1.5">
                <span class="font-semibold text-sm text-neutral-900 dark:text-white truncate">{item.title}</span>
                {#if item.favorite}<span class="text-amber-500 text-xs" title={t('vaultItems.favorite')}>★</span>{/if}
                {#if item.reprompt}
                  <span class="text-neutral-400" title={t('vaultItems.protected')}>
                    {@render icon('M12 15v2m-6 4h12a2 2 0 002-2v-6a2 2 0 00-2-2H6a2 2 0 00-2 2v6a2 2 0 002 2zm10-10V7a4 4 0 00-8 0v4h8z', 'w-3.5 h-3.5')}
                  </span>
                {/if}
              </span>
              <span class="block text-xs text-neutral-500 truncate">{item.username || item.url || t(`vaultItems.kinds.${item.kind}`)}</span>
              {#if group || expiry || item.tags.length}
                <span class="flex flex-wrap items-center gap-1 mt-1.5">
                  {#if expiry}<Badge variant={expiry.variant} size="xs">{expiry.text}</Badge>{/if}
                  {#if group}
                    <Badge variant="neutral" size="xs">
                      <span class="w-2 h-2 rounded-full" style="background-color: {group.color}"></span>{group.name}
                    </Badge>
                  {/if}
                  {#each item.tags as tag}<Badge variant="neutral" size="xs">#{tag}</Badge>{/each}
                </span>
              {/if}
            </span>
          </button>
          {#if item.kind !== 'note'}
            {@render copyButton(`${secretLabel(item.kind)} ${item.title}`, () => copySecret(item.id, 'password'))}
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</div>

<!-- Detail -->
<Modal bind:open={detailOpen} title={detail?.title ?? ''} size="lg" onclose={closeDetail}>
  {#if detail}
    {@const item = detail}
    <div class="space-y-4 text-xs">
      <div class="divide-y divide-neutral-200 dark:divide-neutral-800 border border-neutral-200 dark:border-neutral-800 rounded-xl">
        {#if item.username}{@render plainRow(t('vaultItems.username'), item.username)}{/if}
        {#if item.hasPassword}{@render secretRow(item.id, secretLabel(item.kind), 'password')}{/if}
        {#if item.url}{@render plainRow(t('vaultItems.url'), item.url, true)}{/if}
        {#each item.fields as field (field.id)}
          {#if field.kind === 'secret'}
            {@render secretRow(item.id, field.name, field.id)}
          {:else}
            {@render plainRow(field.name, field.value ?? '', field.kind === 'url')}
          {/if}
        {/each}
        {#if item.expiresOn}{@render plainRow(t('vaultItems.expiresOn'), item.expiresOn)}{/if}
        {@render plainRow(t('vaultItems.group'), groupById.get(item.groupId ?? '')?.name ?? '')}
      </div>
      {#if item.notes}
        <div>
          <div class="text-[11px] text-neutral-500 mb-1">{t('vaultItems.notes')}</div>
          <p class="whitespace-pre-wrap break-words select-text p-3 rounded-xl bg-neutral-50 dark:bg-neutral-950/60 text-neutral-800 dark:text-neutral-200">{item.notes}</p>
        </div>
      {/if}
      {#if item.history.length}
        <details>
          <summary class="cursor-pointer text-neutral-600 dark:text-neutral-400">{t('vaultItems.history', { count: item.history.length })}</summary>
          <div class="mt-2 divide-y divide-neutral-200 dark:divide-neutral-800 border border-neutral-200 dark:border-neutral-800 rounded-xl">
            {#each item.history as replacedAt, i}
              {@render secretRow(item.id, t('vaultItems.replacedAt', { date: dateTime(replacedAt) }), `history:${i}`)}
            {/each}
          </div>
        </details>
      {/if}
    </div>
  {/if}
  {#snippet footer()}
    {#if detail}
      {@const item = detail}
      <Button variant="danger" size="sm" class="mr-auto" onclick={() => remove(item)}>{t('common.delete')}</Button>
      <Button variant="secondary" size="sm" onclick={closeDetail}>{t('vaultItems.close')}</Button>
      <Button variant="info" size="sm" onclick={() => openForm(item)}>{t('common.edit')}</Button>
    {/if}
  {/snippet}
</Modal>

<!-- Add / edit. A click outside does not close it, so typed values are not lost. -->
<Modal bind:open={formOpen} title={t(editing ? 'vaultItems.editTitle' : 'vaultItems.newTitle')} size="lg" closeOnBackdrop={false} onclose={closeForm}>
  <form id="vault-item-form" onsubmit={save} class="space-y-4 text-xs" autocomplete="off">
    {#if formError}
      <div role="alert" class="p-2.5 rounded-lg bg-rose-500/10 border border-rose-500/30 text-rose-600 dark:text-rose-400">{formError}</div>
    {/if}

    <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
      <Select id="vault-kind" size="sm" label={t('vaultItems.kind')} bind:value={form.kind} options={KINDS.map((k) => ({ value: k.id, label: t(`vaultItems.kinds.${k.id}`) }))} />
      <Select id="vault-group" size="sm" label={t('vaultItems.group')} bind:value={form.groupId} options={[{ value: NO_GROUP, label: t('vaultItems.noGroup') }, ...groupOptions]} />
    </div>
    <Input id="vault-title" size="sm" label={`${t('vaultItems.name')} *`} bind:value={form.title} placeholder={t('vaultItems.namePlaceholder')} />

    {#if form.kind !== 'note'}
      <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
        <Input id="vault-username" size="sm" label={t('vaultItems.username')} bind:value={form.username} />
        <Input id="vault-url" size="sm" label={t('vaultItems.url')} bind:value={form.url} placeholder="https://" />
      </div>
      <div class="space-y-2">
        <Input
          id="vault-password"
          size="sm"
          type={showPassword ? 'text' : 'password'}
          class="font-mono"
          label={secretLabel(form.kind)}
          bind:value={form.password}
          placeholder={editing?.hasPassword ? t('vaultItems.keepStored') : ''}
        />
        <div class="flex flex-wrap items-center gap-2 text-neutral-600 dark:text-neutral-400">
          <Button variant="secondary" size="sm" onclick={() => (showPassword = !showPassword)}>{t(showPassword ? 'lock.hidePassword' : 'lock.showPassword')}</Button>
          <Button variant="secondary" size="sm" onclick={fillGenerated}>{t('vaultItems.generate')}</Button>
          <Select class="!w-32" size="sm" bind:value={genLength} options={['12', '16', '20', '32', '64'].map((n) => ({ value: n, label: t('vaultItems.characters', { n }) }))} />
          <label class="flex items-center gap-1.5 cursor-pointer"><input type="checkbox" bind:checked={genSymbols} />{t('vaultItems.symbols')}</label>
        </div>
      </div>
    {/if}

    <fieldset class="space-y-2">
      <legend class="font-medium text-neutral-700 dark:text-neutral-300 mb-1">{t('vaultItems.customFields')}</legend>
      {#each formFields as field, i (field.key)}
        <div class="flex flex-wrap sm:flex-nowrap items-center gap-2">
          <Input size="sm" class="sm:!w-36" bind:value={field.name} placeholder={t('vaultItems.fieldName')} ariaLabel={t('vaultItems.fieldName')} />
          <Select class="!w-28 shrink-0" size="sm" bind:value={field.kind} options={FIELD_KINDS.map((k) => ({ value: k, label: t(`vaultItems.fieldKinds.${k}`) }))} />
          <Input
            size="sm"
            class="flex-1"
            type={field.kind === 'secret' ? 'password' : field.kind === 'date' ? 'date' : 'text'}
            bind:value={field.value}
            placeholder={field.stored ? t('vaultItems.keepStored') : t('vaultItems.fieldValue')}
            ariaLabel={t('vaultItems.fieldValue')}
          />
          <Button variant="ghost" size="icon" title={t('vaultItems.removeField')} aria-label={t('vaultItems.removeField')} onclick={() => formFields.splice(i, 1)}>
            {@render icon('M6 18L18 6M6 6l12 12')}
          </Button>
        </div>
      {/each}
      <Button variant="secondary" size="sm" onclick={addField}>{t('vaultItems.addField')}</Button>
    </fieldset>

    <Textarea id="vault-notes" size="sm" rows={form.kind === 'note' ? 8 : 3} label={t('vaultItems.notes')} bind:value={form.notes} />

    <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
      <Input id="vault-tags" size="sm" label={t('vaultItems.tags')} bind:value={form.tags} placeholder={t('vaultItems.tagsPlaceholder')} />
      <Input id="vault-expires" size="sm" type="date" label={t('vaultItems.expiresOn')} bind:value={form.expiresOn} />
    </div>

    <label class="flex items-center gap-2 cursor-pointer text-neutral-800 dark:text-neutral-200">
      <input type="checkbox" bind:checked={form.favorite} />{t('vaultItems.favorite')}
    </label>
    <label class="flex items-start gap-2 cursor-pointer text-neutral-800 dark:text-neutral-200">
      <input type="checkbox" class="mt-0.5" bind:checked={form.reprompt} />
      <span>{t('vaultItems.reprompt')}<span class="block text-[11px] text-neutral-500">{t('vaultItems.repromptHint')}</span></span>
    </label>
  </form>
  {#snippet footer()}
    <Button variant="secondary" size="sm" onclick={closeForm}>{t('common.cancel')}</Button>
    <Button variant="info" size="sm" type="submit" form="vault-item-form" loading={saving} disabled={saving}>{t('common.save')}</Button>
  {/snippet}
</Modal>

<MasterPasswordPrompt bind:this={prompt} />
