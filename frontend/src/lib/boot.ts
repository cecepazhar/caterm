import { invoke } from '@tauri-apps/api/core';

// Drives the boot splash. In desktop window mode the card lives in a separate native
// splash window (caterm-app/src/splash.rs, ported from CAFramework): steps are forwarded
// over IPC and Rust decides when to reveal the main window. Otherwise the in-page
// overlay in app.html remains the fallback. Kept for at least MIN_MS, never past MAX_MS.

const MIN_MS = 900;
const MAX_MS = 3000;

type SplashMode = 'window' | 'overlay';
type BootApi = {
  start: number;
  lang?: string;
  config?: { mode: SplashMode; minMs: number; maxMs: number; enabled: boolean };
  step: (text: string, pct?: number) => void;
  done: () => void;
};

// The splash runs before i18n is loaded, so its few lines are kept here.
const STEPS = {
  en: { vault: 'Opening vault…', ui: 'Preparing workspace…', fonts: 'Loading fonts…', ready: 'Ready' },
  id: { vault: 'Membuka vault…', ui: 'Menyiapkan workspace…', fonts: 'Memuat font…', ready: 'Siap' }
};
const api = (): BootApi | undefined => (typeof window !== 'undefined' ? (window as any).__catermBoot : undefined);

// rAF never fires while the window is hidden/occluded, so cap the wait.
const frame = () =>
  Promise.race([
    new Promise<void>((r) => requestAnimationFrame(() => requestAnimationFrame(() => r()))),
    new Promise<void>((r) => setTimeout(r, 120))
  ]);
const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
const settle = (p: Promise<unknown>) => p.then(() => undefined, () => undefined);

/** Warm-up work that makes the first screen ready; each step is best-effort. */
async function warmUp(step: BootApi['step'], lang?: string) {
  const s = lang === 'id' ? STEPS.id : STEPS.en;

  step(s.vault, 35);
  // The lock screen's first question: is there a vault yet? Asking now warms the IPC bridge
  // and the backend's data dir, so the lock screen renders its final form immediately.
  await settle(import('$lib/api/vault').then((m) => m.isVaultInitialized()));

  step(s.ui, 60);
  // Svelte has mounted by now; give the lock screen / shell one frame to lay out.
  await frame();

  step(s.fonts, 80);
  if (document.fonts?.ready) await Promise.race([settle(document.fonts.ready), sleep(400)]);

  step(s.ready, 95);
  await frame(); // let the real UI paint underneath before the splash fades
}

let finished = false;

export async function finishBoot(): Promise<void> {
  const boot = api();
  if (!boot || finished) return;
  finished = true;

  const cfg = boot.config ?? {
    mode: 'overlay' as SplashMode,
    minMs: MIN_MS,
    maxMs: MAX_MS,
    enabled: true
  };
  const windowMode = cfg.mode === 'window' && cfg.enabled;

  // Rangkai panggilan splash secara berurutan supaya teks langkah tidak tertukar.
  let chain: Promise<unknown> = Promise.resolve();
  const step: BootApi['step'] = (text, pct) => {
    if (windowMode) {
      chain = chain.then(() => invoke('splash_step', { text, pct: pct ?? null })).catch(() => {});
    } else {
      boot.step(text, pct);
    }
  };

  await Promise.race([warmUp(step, boot.lang), sleep(cfg.maxMs)]);

  if (windowMode) {
    // Rust yang menahan splash sampai min_ms lalu menampilkan jendela utama.
    boot.done();
    await chain;
    await invoke('splash_ready').catch(() => {});
    return;
  }
  const elapsed = performance.now() - boot.start;
  if (cfg.enabled && elapsed < cfg.minMs) await sleep(cfg.minMs - elapsed);
  boot.done();
}
