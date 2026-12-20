// CATerm Pro pricing as shown in the app — serial-only release v2.1.50 (decision of
// 20 Dec 2026): one serial number bought once outside the app, 1 device, free updates for every
// 2.x release, no subscription, no account, no telemetry. Display only: the amounts actually
// charged live at the sales channel and must be changed together with it, never on their own.
//
// HOLD(serial-v1): pricing v5.1 (License Key yearly/monthly, subscription, Founder All-Package,
// trial, Team; mirrored from `0 - Bussines Plan/08-pricing/01-master-pricing-strategy.md`) is
// kept in HELD_PRICING. Only the held ProTeamPanel reads it.
//
// AI is 100% BYOK (Bring Your Own Key): no plan includes an AI request quota.
import { getLocale } from '$lib/i18n/index.svelte';

export type Currency = 'USD' | 'IDR';

export interface PricePoint {
  readonly normal: number;
  readonly promo: number;
}

export type DualPrice = Readonly<Record<Currency, PricePoint>>;

export const PRO_PRICING = {
  /**
   * Whether the promo (struck-through) prices are shown. Keep `false` unless the sales channel
   * is charging the promo amount right now.
   */
  promoActive: false,
  serial: {
    /** 1 serial = 1 device. */
    devices: 1,
    /** Free updates for every release of this major version (3.x is a discounted upgrade). */
    updatesMajor: 2,
    /** Introductory price. */
    lifetime: { USD: { normal: 29, promo: 29 }, IDR: { normal: 299_000, promo: 299_000 } }
  }
} as const satisfies {
  promoActive: boolean;
  serial: { devices: number; updatesMajor: number; lifetime: DualPrice };
};

// ---- HOLD(serial-v1): pricing v5.1, not shown in v2.1.50 -----------------------------------

/** License Key terms (1 device, offline HWID activation). */
export type LicenseTerm = 'lifetime' | 'yearly' | 'monthly';
/** Subscription billing intervals (5 devices, GCC cloud account). */
export type BillingInterval = 'monthly' | 'yearly';

export const HELD_PRICING = {
  license: {
    devices: 1,
    lifetime: { USD: { normal: 9.9, promo: 3.9 } },
    yearly: { USD: { normal: 6.9, promo: 2.9 } },
    monthly: { USD: { normal: 1.9, promo: 0.99 } }
  },
  subscription: {
    devices: 5,
    monthly: { USD: { normal: 10, promo: 4.9 } },
    yearly: { USD: { normal: 120, promo: 79 } },
    /** The monthly promo lasts this many months; from month 13 it returns to the normal price. */
    promoMonths: 12
  },
  /** Founder All-Package: lifetime, 3 apps x 7 devices, 100 slots across all channels. */
  founder: {
    apps: 3,
    devices: 7,
    slots: 100,
    flashSlots: 30,
    flashPrice: 129,
    regularPrice: 139,
    /** Struck-through valuation (master pricing §3.3). */
    anchor: 285
  },
  /** Checkout gateway (Creem, USD only). */
  gateway: { USD: 'Creem' },
  trialDays: 7,
  /** One account covers up to this many people (owner + 6), at no extra cost. */
  maxMembers: 7,
  /** Devices a Pro subscription syncs across. */
  syncDevices: 5
} as const;

export const LICENSE_TERMS: readonly LicenseTerm[] = ['lifetime', 'yearly', 'monthly'];

// ---- Formatting ----------------------------------------------------------------------------

/** `$10`, `$9.9`, `$0.99` — whole dollars without decimals, otherwise at most two decimals. */
export function formatUsd(amount: number): string {
  return `$${Number(amount.toFixed(2))}`;
}

/** `Rp 299.000`. */
export function formatIdr(amount: number): string {
  return `Rp ${new Intl.NumberFormat('id-ID', { maximumFractionDigits: 0 }).format(amount)}`;
}

export function formatPrice(amount: number, currency: Currency = 'USD'): string {
  return currency === 'IDR' ? formatIdr(amount) : formatUsd(amount);
}

/** Rupiah for the Indonesian interface, US dollars otherwise. */
export function defaultCurrency(): Currency {
  return getLocale() === 'id' ? 'IDR' : 'USD';
}

/**
 * The price to display for one entry: `current` is what the customer pays now, `original` is the
 * struck-through normal price while a promo is active (otherwise `null`).
 */
export function displayPrice(
  price: DualPrice,
  currency: Currency,
  promoActive: boolean = PRO_PRICING.promoActive
): { current: string; original: string | null } {
  const { normal, promo } = price[currency];
  return promoActive
    ? { current: formatPrice(promo, currency), original: formatPrice(normal, currency) }
    : { current: formatPrice(normal, currency), original: null };
}

/** The serial's price in the interface's currency, e.g. `$29` or `Rp 299.000`. */
export function serialPrice(currency: Currency = defaultCurrency()): string {
  return displayPrice(PRO_PRICING.serial.lifetime, currency).current;
}
