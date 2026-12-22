import { t } from '$lib/i18n/index.svelte';

/** A measured value with its unit, or "not measured". Never show a number for a null value. */
export function measured(value: number | string | null | undefined, unit = ''): string {
  if (value === null || value === undefined) return t('common.notMeasured');
  return unit ? `${value} ${unit}` : `${value}`;
}
