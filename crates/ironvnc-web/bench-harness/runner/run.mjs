import { chromium } from 'playwright-core';
import { existsSync, readdirSync, statSync } from 'node:fs';
import { basename, dirname, extname, isAbsolute, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const scriptDir = dirname(fileURLToPath(import.meta.url));
const defaultRoot = resolve(scriptDir, '..', '..', '..', '..');

function usage() {
  console.error([
    'usage:',
    '  node run.mjs <url>',
    '  node run.mjs <recording-dir-or-capture.vnc> [--root <served-root>] [--origin <url>] [--username <name>] [--pw <password>] [--maxFrames N] [--allow-unanchored]',
    '',
    'local recording mode expects:',
    '  <base>.vnc',
    '  <base>.json',
    '  <base>.checksum.json unless --allow-unanchored is passed',
    '',
    'set IRONVNC_BENCH_CHROME to a Chrome/Chromium binary, else the system "chrome" channel is used',
  ].join('\n'));
}

function fail(message) {
  console.error(message);
  usage();
  process.exit(2);
}

let target = null;
let root = defaultRoot;
let origin = 'http://127.0.0.1:8088';
let username = null;
let password = null;
let maxFrames = null;
let allowUnanchored = false;

const argv = process.argv.slice(2);
for (let i = 0; i < argv.length; i++) {
  const arg = argv[i];
  const requireValue = (flag) => {
    if (i + 1 >= argv.length) fail(`${flag} requires a value`);
    return argv[++i];
  };

  switch (arg) {
    case '--root':
      root = resolve(requireValue(arg));
      break;
    case '--origin':
      origin = requireValue(arg);
      break;
    case '--pw':
    case '--password':
      password = requireValue(arg);
      break;
    case '--username':
      username = requireValue(arg);
      break;
    case '--maxFrames':
      maxFrames = requireValue(arg);
      break;
    case '--allow-unanchored':
      allowUnanchored = true;
      break;
    default:
      if (arg.startsWith('--')) fail(`unknown argument: ${arg}`);
      if (target !== null) fail(`unexpected extra argument: ${arg}`);
      target = arg;
      break;
  }
}

if (target === null) fail('missing URL or recording path');

function isHttpUrl(value) {
  return /^https?:\/\//i.test(value);
}

function findCapturePath(recordingPath) {
  const resolved = resolve(recordingPath);
  let st;
  try {
    st = statSync(resolved);
  } catch {
    throw new Error(`recording path not found: ${resolved}`);
  }

  if (st.isDirectory()) {
    const captures = readdirSync(resolved)
      .filter((name) => name.toLowerCase().endsWith('.vnc'))
      .map((name) => join(resolved, name));
    if (captures.length !== 1) {
      throw new Error(`expected exactly one .vnc file in ${resolved}, found ${captures.length}`);
    }
    return captures[0];
  }

  if (st.isFile() && extname(resolved).toLowerCase() === '.vnc') {
    return resolved;
  }

  throw new Error(`recording path must be a directory or .vnc file: ${resolved}`);
}

function changeExtension(filePath, newExtension) {
  return join(dirname(filePath), basename(filePath, extname(filePath)) + newExtension);
}

function servedPath(rootDir, filePath) {
  const absRoot = resolve(rootDir);
  const absFile = resolve(filePath);
  const rel = relative(absRoot, absFile);
  const parts = rel.split(/[\\/]+/);
  if (rel === '' || parts[0] === '..' || isAbsolute(rel)) {
    throw new Error(`${absFile} is outside served root ${absRoot}`);
  }
  return '/' + parts.map((part) => encodeURIComponent(part)).join('/');
}

function pageUrlFromLocalPath(recordingPath) {
  const capturePath = findCapturePath(recordingPath);
  const manifestPath = changeExtension(capturePath, '.json');
  const checksumPath = changeExtension(capturePath, '.checksum.json');

  if (!existsSync(manifestPath)) {
    throw new Error(`expected manifest sidecar next to capture: ${manifestPath}`);
  }

  const checksumExists = existsSync(checksumPath);
  if (!checksumExists && !allowUnanchored) {
    throw new Error(`expected checksum sidecar next to capture: ${checksumPath}`);
  }

  const page = new URL('/crates/ironvnc-web/bench-harness/index.html', origin);
  page.searchParams.set('capture', servedPath(root, capturePath));
  page.searchParams.set('manifest', servedPath(root, manifestPath));
  page.searchParams.set('manifestRequired', '1');
  page.searchParams.set('checksumRequired', checksumExists ? '1' : '0');
  if (checksumExists) page.searchParams.set('checksum', servedPath(root, checksumPath));
  if (allowUnanchored) page.searchParams.set('allowUnanchored', '1');
  page.searchParams.set('username', username ?? process.env.IRONVNC_BENCH_USERNAME ?? 'irving');
  page.searchParams.set('pw', password ?? process.env.IRONVNC_BENCH_PASSWORD ?? 'vncpass1');
  page.searchParams.set('maxFrames', maxFrames ?? '0');

  console.error(`[bench] capture=${capturePath}`);
  console.error(`[bench] manifest=${manifestPath}`);
  console.error(`[bench] checksum=${checksumExists ? checksumPath : '(unanchored)'}`);
  return page.href;
}

function pageUrlFromExplicitUrl(rawUrl) {
  const page = new URL(rawUrl);
  if (username !== null) page.searchParams.set('username', username);
  if (password !== null) page.searchParams.set('pw', password);
  if (maxFrames !== null) page.searchParams.set('maxFrames', maxFrames);
  if (allowUnanchored) page.searchParams.set('allowUnanchored', '1');
  return page.href;
}

let url;
try {
  url = isHttpUrl(target) ? pageUrlFromExplicitUrl(target) : pageUrlFromLocalPath(target);
} catch (e) {
  fail(e && e.message ? e.message : String(e));
}

// Chrome/Chromium binary: prefer an explicit path (e.g. a cached playwright chromium), else let
// playwright-core locate an installed Chrome via the "chrome" channel.
const launchOpts = {
  headless: true,
  args: [
    '--no-sandbox',
    '--enable-features=WebAssemblySimd',
    // Anti-throttling / determinism (do NOT affect the performance.now() clamp — that needs COI).
    '--disable-background-timer-throttling',
    '--disable-backgrounding-occluded-windows',
    '--disable-renderer-backgrounding',
    '--disable-background-networking',
    // Software-rasterized 2D canvas → deterministic putImageData blit (no GPU upload variance).
    '--disable-gpu',
  ],
};
if (process.env.IRONVNC_BENCH_CHROME) {
  launchOpts.executablePath = process.env.IRONVNC_BENCH_CHROME;
} else {
  launchOpts.channel = 'chrome';
}

const browser = await chromium.launch(launchOpts);
const page = await browser.newPage();

let resultLine = null;
let errorLine = null;
page.on('console', (msg) => {
  const t = msg.text();
  if (t.startsWith('BENCH_RESULT ')) resultLine = t.slice('BENCH_RESULT '.length);
  else if (t.startsWith('BENCH_ERROR ')) errorLine = t.slice('BENCH_ERROR '.length);
  else console.error('[page]', t);
});
page.on('pageerror', (e) => { errorLine = errorLine || ('pageerror: ' + e.message); console.error('[pageerror]', e.message); });

await page.goto(url, { waitUntil: 'load', timeout: 60000 });

// Streaming a full or multi-GB capture can take a while. Poll up to 40 min.
const deadline = Date.now() + 2400000;
while (Date.now() < deadline && resultLine === null && errorLine === null) {
  await page.waitForTimeout(500);
}

await browser.close();

if (resultLine !== null) {
  console.log('RESULT_JSON ' + resultLine);
  process.exit(0);
} else {
  console.error('NO_RESULT ' + (errorLine || 'timed out'));
  process.exit(1);
}
