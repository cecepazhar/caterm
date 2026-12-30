#!/usr/bin/env node
// Rilis lokal tanpa GitHub Actions. Panduan: scripts/RILIS.md
//   node scripts/rilis.mjs v1.2.3 [--upload] [--bundles deb,appimage] [--target <triple>] [--cek]
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import os from 'node:os';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const argv = process.argv.slice(2);
const flag = (n) => argv.includes(n);
const opt = (n) => (argv.includes(n) ? argv[argv.indexOf(n) + 1] : undefined);
const tag = argv[0];
const die = (m) => { console.error(`GAGAL: ${m}`); process.exit(1); };
const win = process.platform === 'win32';
const run = (cmd, args, cwd = root) => {
  console.log(`> ${cmd} ${args.join(' ')}  (${path.basename(cwd)})`);
  // npm di Windows adalah .cmd, jadi harus lewat shell
  execFileSync(cmd, args, { cwd, stdio: 'inherit', shell: win && cmd === 'npm' });
};
const out = (cmd, args, cwd = root) =>
  execFileSync(cmd, args, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26 }).trim();
const tryOut = (...a) => { try { return out(...a); } catch { return null; } };
// `npm ci` butuh package-lock.json; tanpa lock (atau tanpa pin) pakai `npm install`
const npmPasang = (dir, ketat = true, extra = []) => run('npm', [ketat && fs.existsSync(path.join(dir, 'package-lock.json')) ? 'ci' : 'install', '--no-audit', '--no-fund', ...extra], dir);
const read = (p) => (fs.existsSync(p) ? fs.readFileSync(p, 'utf8') : '');

if (!tag || !/^v\d/.test(tag)) die('beri tag versi, contoh: node scripts/rilis.mjs v1.2.3');

// --- 1. Kenali proyek
const crates = path.join(root, 'crates');
const appDir = fs.readdirSync(crates).map((d) => path.join(crates, d))
  .find((d) => fs.existsSync(path.join(d, 'tauri.conf.json')));
const conf = appDir ? JSON.parse(read(path.join(appDir, 'tauri.conf.json'))) : null;
const version = conf?.version ?? read(path.join(root, 'Cargo.toml')).match(/^version\s*=\s*"([^"]+)"/m)?.[1];
if (tag !== `v${version}`) die(`tag ${tag} tidak sama dengan versi proyek v${version}`);
const updater = Boolean(conf?.bundle?.createUpdaterArtifacts);
if (updater && !process.env.TAURI_SIGNING_PRIVATE_KEY && !flag('--cek'))
  die('TAURI_SIGNING_PRIVATE_KEY belum di-set. Tanpa itu auto-update tidak jalan.');

// --- 2. CAUI (design system di folder sebelah), hanya kalau frontend memakainya
const needsCaui = read(path.join(root, 'frontend', 'package.json')).includes('file:../../caui');
const pin = read(path.join(root, 'scripts', 'setup-caui.sh')).match(/^CAUI_COMMIT=(\w+)/m)?.[1]
  ?? read(path.join(root, '.github', 'workflows', 'release.yml')).match(/CAUI_REF:\s*(\w+)/)?.[1];
const caui = path.resolve(root, '..', 'caui');
let cauiBeda = false;
if (needsCaui && fs.existsSync(caui) && pin) {
  const head = tryOut('git', ['rev-parse', 'HEAD'], caui);
  cauiBeda = head !== pin;
  if (cauiBeda) console.warn(`PERINGATAN: ../caui ada di ${head?.slice(0, 7)}, proyek ini mem-pin ${pin.slice(0, 7)}`);
}

console.log(`Proyek: ${path.basename(root)} ${version} | ${appDir ? 'aplikasi Tauri' : 'biner CLI'} | updater: ${updater} | CAUI: ${needsCaui ? pin?.slice(0, 7) ?? 'terbaru' : 'tidak dipakai'}`);
if (flag('--cek')) process.exit(0);

if (flag('--upload')) {
  if (out('git', ['status', '--porcelain', '--untracked-files=no'])) die('ada perubahan belum di-commit');
  if (!out('git', ['branch', '-r', '--contains', 'HEAD'])) die('commit ini belum di-push');
  if (cauiBeda && !flag('--caui-apa-adanya')) die('versi CAUI beda dari pin (lewati dengan --caui-apa-adanya)');
  if (!tryOut('gh', ['auth', 'status'])) die('gh belum login: jalankan `gh auth login`');
}

// --- 3. Build
const target = opt('--target');
const targetDir = JSON.parse(out('cargo', ['metadata', '--no-deps', '--format-version', '1'])).target_directory;
const releaseDir = path.join(targetDir, ...(target ? [target] : []), 'release');
const dist = path.join(root, 'dist', 'rilis', tag);
fs.rmSync(dist, { recursive: true, force: true });
fs.mkdirSync(dist, { recursive: true });
const files = [];
const take = (src, name = path.basename(src)) => {
  fs.copyFileSync(src, path.join(dist, name));
  files.push(name);
};

if (appDir) {
  if (needsCaui) {
    const baru = !fs.existsSync(caui);
    if (baru) {
      run('git', ['clone', '-c', 'core.autocrlf=false', 'https://github.com/cecepazhar/caui.git', caui]);
      if (pin) run('git', ['checkout', '--detach', pin], caui);
    }
    if (baru || !fs.existsSync(path.join(caui, 'node_modules'))) npmPasang(caui, Boolean(pin), ['--legacy-peer-deps']); // CAUI: peer typescript bentrok
    if (read(path.join(caui, 'package.json')).includes('"package":')) run('npm', ['run', 'package'], caui);
  }
  const fe = path.join(root, 'frontend');
  npmPasang(fe);
  run('npm', ['run', 'build'], fe);
  const bundles = opt('--bundles') ?? { win32: 'nsis', darwin: 'dmg', linux: 'deb,appimage' }[process.platform];
  const bundleDir = path.join(releaseDir, 'bundle');
  // Folder target bisa dipakai bersama proyek lain (CARGO_TARGET_DIR): hapus dan ambil hanya hasil produk ini.
  const produk = conf.productName.toLowerCase();
  const punyaSendiri = (f) => {
    const n = path.basename(f).toLowerCase();
    return n.startsWith(produk) && /^[_\-.]/.test(n.slice(produk.length));
  };
  for (const d of fs.existsSync(bundleDir) ? fs.readdirSync(bundleDir, { withFileTypes: true }) : []) {
    if (!d.isDirectory()) continue;
    const dir = path.join(bundleDir, d.name);
    for (const f of fs.readdirSync(dir).filter(punyaSendiri)) fs.rmSync(path.join(dir, f), { recursive: true, force: true }); // jangan ikutkan hasil build lama
  }
  // macOS: updater butuh target "app", bukan hanya dmg
  const list = process.platform === 'darwin' && updater ? `app,${bundles}` : bundles;
  run(process.execPath, [path.join(fe, 'node_modules', '@tauri-apps', 'cli', 'tauri.js'), 'build',
    '--bundles', list, ...(target ? ['--target', target] : [])], appDir);
  for (const e of fs.readdirSync(bundleDir, { recursive: true })) {
    if (/\.(deb|rpm|AppImage|exe|dmg|app\.tar\.gz)(\.sig)?$/.test(e) && punyaSendiri(e) && fs.statSync(path.join(bundleDir, e)).isFile())
      take(path.join(bundleDir, e), path.basename(e).replaceAll(' ', '.'));
  }
} else {
  const bin = path.basename(root).replace(/-pro$/, '');
  const triple = target ?? out('rustc', ['-vV']).match(/host: (\S+)/)[1];
  run('cargo', ['build', '--release', '--locked', '-p', bin, ...(target ? ['--target', target] : [])]);
  const ext = triple.includes('windows') ? '.exe' : '';
  take(path.join(releaseDir, bin + ext), `${bin}-${triple}${ext}`);
}
if (!files.length) die('build selesai tapi tidak ada file rilis');

const sums = `SHA256SUMS-${{ win32: 'Windows', darwin: 'macOS', linux: 'Linux' }[process.platform]}.txt`;
fs.writeFileSync(path.join(dist, sums), files.filter((f) => !f.endsWith('.sig'))
  .map((f) => `${crypto.createHash('sha256').update(fs.readFileSync(path.join(dist, f))).digest('hex')}  ${f}\n`).join(''));
files.push(sums);

// --- 4. latest.json untuk auto-update, digabung dengan platform yang sudah diunggah
const slug = out('git', ['remote', 'get-url', 'origin']).match(/([^/:]+\/[^/]+?)(\.git)?$/)[1];
if (updater) {
  const json = { version, pub_date: new Date().toISOString(), platforms: {} };
  if (flag('--upload')) {
    const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'rilis-'));
    if (tryOut('gh', ['release', 'download', tag, '-R', slug, '-p', 'latest.json', '-D', tmp]) !== null)
      json.platforms = JSON.parse(read(path.join(tmp, 'latest.json'))).platforms;
  }
  const arch = (target ?? process.arch).match(/aarch64|arm64/) ? 'aarch64' : 'x86_64';
  const kind = { win32: ['windows', /\.exe$/], darwin: ['darwin', /\.app\.tar\.gz$/], linux: ['linux', /\.AppImage$/] }[process.platform];
  const pkg = files.find((f) => kind[1].test(f) && files.includes(`${f}.sig`));
  if (!pkg) die('paket updater atau file .sig tidak ditemukan');
  json.platforms[`${kind[0]}-${arch}`] = {
    signature: read(path.join(dist, `${pkg}.sig`)).trim(),
    url: `https://github.com/${slug}/releases/download/${tag}/${pkg}`,
  };
  fs.writeFileSync(path.join(dist, 'latest.json'), JSON.stringify(json, null, 2));
  files.push('latest.json');
}

console.log(`\nHasil di ${dist}:\n  ${files.join('\n  ')}`);
if (!flag('--upload')) { console.log('\nBelum diunggah. Tambahkan --upload untuk membuat draft release.'); process.exit(0); }

// --- 5. Unggah ke draft release
const draft = tryOut('gh', ['release', 'view', tag, '-R', slug, '--json', 'isDraft', '-q', '.isDraft']);
if (draft === 'false') die(`release ${tag} sudah terbit; naikkan versi, jangan timpa`);
if (draft === null)
  run('gh', ['release', 'create', tag, '-R', slug, '--draft', '--title', tag, '--target', out('git', ['rev-parse', 'HEAD']), '--generate-notes']);
run('gh', ['release', 'upload', tag, '-R', slug, '--clobber', ...files.map((f) => path.join(dist, f))]);
console.log(`\nDraft siap. Uji dulu, baru tekan Publish: https://github.com/${slug}/releases`);
