// Raw wasm-pack `--target web` output: `init()` fetches the `_bg.wasm` by relative URL, so this
// works under a plain static server. Served from the repo root, so paths are absolute.
// Query params: ?capture=...&manifest=...&checksum=...&username=...&pw=...&maxFrames=...
import init, { run_web_bench_stream } from '/crates/ironvnc-web/pkg/ironvnc_web.js';

const q = new URLSearchParams(location.search);
const capture = q.get('capture') || '/bench-corpus/yt2k.vnc';
const requireManifest = q.get('manifestRequired') === '1';
const requireChecksum = q.get('checksumRequired') === '1';
const allowUnanchored = q.get('allowUnanchored') === '1';
const manifestUrl = q.get('manifest') || (requireManifest ? replaceExtension(capture, '.json') : null);
const checksumUrl = q.get('checksum') || (requireChecksum ? replaceExtension(capture, '.checksum.json') : null);
const username = q.get('username') || '';
const password = q.get('pw') || 'vncpass1';
const maxFrames = parseInt(q.get('maxFrames') || '0', 10); // 0 = unlimited

const statusEl = document.getElementById('status');
const resultEl = document.getElementById('result');
const canvasEl = document.getElementById('render');

function replaceExtension(path, ext) {
  const query = path.indexOf('?');
  const hash = path.indexOf('#');
  const end = Math.min(
    query === -1 ? path.length : query,
    hash === -1 ? path.length : hash,
  );
  const stem = path.slice(0, end);
  const suffix = path.slice(end);
  const slash = stem.lastIndexOf('/');
  const dot = stem.lastIndexOf('.');
  return (dot > slash ? stem.slice(0, dot) : stem) + ext + suffix;
}

async function fetchJson(url, { required, kind }) {
  if (!url) return null;
  const resp = await fetch(url, { cache: 'no-store' });
  if (resp.status === 404 && !required) return null;
  if (!resp.ok) throw new Error(`fetch ${kind} ${url} -> ${resp.status}`);
  const text = await resp.text();
  try {
    return JSON.parse(text);
  } catch (e) {
    throw new Error(`${kind} ${url} is not valid JSON: ${e && e.message ? e.message : e}`);
  }
}

function validateDimension(value, field) {
  if (value === undefined || value === null) return;
  if (!Number.isInteger(value) || value < 0 || value > 65535) {
    throw new Error(`manifest ${field} must be an integer in 0..65535, got ${value}`);
  }
}

function validateManifest(manifest, url) {
  if (manifest === null || typeof manifest !== 'object' || Array.isArray(manifest)) {
    throw new Error(`manifest ${url} must be a JSON object`);
  }
  if (manifest.replayable === false) {
    throw new Error(`${url}: capture is marked replayable=false; record a plaintext VNC capture`);
  }
  if (manifest.source_pixel_format_requested === true) {
    throw new Error(`${url}: capture requested a custom source pixel format; web bench cannot replay that faithfully`);
  }
  validateDimension(manifest.framebuffer_width, 'framebuffer_width');
  validateDimension(manifest.framebuffer_height, 'framebuffer_height');
  if (manifest.enabled_encodings !== undefined && !Array.isArray(manifest.enabled_encodings)) {
    throw new Error(`${url}: enabled_encodings must be an array when present`);
  }
}

function summarizeManifest(manifest, url) {
  const encodings = Array.isArray(manifest.enabled_encodings) ? manifest.enabled_encodings : [];
  return {
    url,
    protocolVersion: manifest.protocol_version ?? null,
    serverName: manifest.server_name ?? null,
    framebuffer: {
      width: manifest.framebuffer_width ?? null,
      height: manifest.framebuffer_height ?? null,
    },
    pixelFormat: manifest.pixel_format ?? null,
    sourcePixelFormatRequested: manifest.source_pixel_format_requested === true,
    allowSettingPixelFormat: manifest.allow_setting_pixel_format === true,
    resolutionQuality: manifest.resolution_quality ?? null,
    enabledEncodings: encodings.map((e) => ({
      id: e && Number.isInteger(e.id) ? e.id : null,
      name: e && typeof e.name === 'string' ? e.name : null,
    })),
  };
}

function validateChecksumSidecar(sidecar, url) {
  const crc32 = sidecar && typeof sidecar.crc32 === 'string' ? sidecar.crc32.toLowerCase() : '';
  if (!/^[0-9a-f]{8}$/.test(crc32)) {
    throw new Error(`checksum sidecar ${url}: invalid crc32 '${sidecar && sidecar.crc32}'`);
  }
  return { url, crc32 };
}

function attachSidecarMetadata(result, manifest, checksum) {
  result.input = {
    captureUrl: capture,
    manifestUrl,
    checksumUrl,
    manifestRequired: requireManifest,
    checksumRequired: requireChecksum,
    maxFrames,
  };
  if (manifest) result.manifest = summarizeManifest(manifest, manifestUrl);

  const correctness = result.correctness || {};
  if (checksum) {
    correctness.checksumUrl = checksum.url;
    correctness.expectedChecksum = checksum.crc32;
    if (maxFrames === 0) {
      const actual = typeof correctness.canonicalChecksum === 'string'
        ? correctness.canonicalChecksum.toLowerCase()
        : '';
      correctness.anchored = true;
      correctness.matchesBaseline = actual === checksum.crc32;
      if (!correctness.matchesBaseline) {
        throw new Error(`checksum mismatch: expected ${checksum.crc32}, got ${actual || '(missing)'}`);
      }
    } else {
      correctness.anchored = false;
      correctness.matchesBaseline = null;
      correctness.note = 'checksum sidecar was not compared because maxFrames limits the replay';
    }
  } else {
    correctness.anchored = false;
    correctness.expectedChecksum = null;
    correctness.matchesBaseline = false;
  }
  result.correctness = correctness;
}

async function main() {
  await init();
  if (Number.isNaN(maxFrames) || maxFrames < 0) throw new Error(`invalid maxFrames '${q.get('maxFrames')}'`);
  if (requireChecksum && maxFrames !== 0 && !allowUnanchored) {
    throw new Error('checksum sidecar validation requires maxFrames=0; pass allowUnanchored=1 to run a truncated replay');
  }

  statusEl.textContent = `loading sidecars · manifest=${manifestUrl || 'none'} · checksum=${checksumUrl || 'none'} …`;
  const manifest = await fetchJson(manifestUrl, { required: requireManifest, kind: 'manifest' });
  if (manifest) validateManifest(manifest, manifestUrl);
  const checksumJson = await fetchJson(checksumUrl, { required: requireChecksum, kind: 'checksum sidecar' });
  const checksum = checksumJson ? validateChecksumSidecar(checksumJson, checksumUrl) : null;

  // Stream the capture chunk-by-chunk so multi-GB files fit (wasm32 4 GB cap). Single direct pass.
  statusEl.textContent = `streaming ${capture} · maxFrames=${maxFrames || '∞'} · COI=${self.crossOriginIsolated} …`;
  const resp = await fetch(capture);
  if (!resp.ok) throw new Error(`fetch ${capture} -> ${resp.status}`);
  if (!resp.body) throw new Error(`fetch ${capture} did not provide a readable body`);
  const reader = resp.body.getReader();
  const result = await run_web_bench_stream(canvasEl, reader, username, password, maxFrames);
  attachSidecarMetadata(result, manifest, checksum);
  const resultJson = JSON.stringify(result);
  resultEl.textContent = JSON.stringify(result, null, 2);
  statusEl.textContent = 'done';
  // Marker line for the headless runner to scrape from the console.
  console.log('BENCH_RESULT ' + resultJson);
}

main().catch((e) => {
  resultEl.className = 'err';
  resultEl.textContent = 'ERROR: ' + (e && e.message ? e.message : e);
  statusEl.textContent = 'error';
  console.error('BENCH_ERROR ' + (e && e.message ? e.message : e));
});
