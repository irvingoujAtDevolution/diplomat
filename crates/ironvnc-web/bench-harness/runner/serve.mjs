// Minimal static server that adds COOP/COEP/CORP headers so the page becomes `crossOriginIsolated`
// (→ performance.now() resolution drops from ~100µs to ~5µs in Chrome) and serves .wasm with the
// correct MIME type. Serves the repo root. Usage: node serve.mjs <rootDir> <port>
import http from 'node:http';
import { createReadStream, statSync } from 'node:fs';
import { join, normalize, extname } from 'node:path';

const root = process.argv[2] || process.cwd();
const port = parseInt(process.argv[3] || '8088', 10);

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.wasm': 'application/wasm',
  '.json': 'application/json; charset=utf-8',
  '.vnc': 'application/octet-stream',
};

const server = http.createServer((req, res) => {
  // COOP/COEP on the document + CORP on every sub-resource → cross-origin isolation.
  res.setHeader('Cross-Origin-Opener-Policy', 'same-origin');
  res.setHeader('Cross-Origin-Embedder-Policy', 'require-corp');
  res.setHeader('Cross-Origin-Resource-Policy', 'same-origin');

  let urlPath = decodeURIComponent((req.url || '/').split('?')[0]);
  if (urlPath.endsWith('/')) urlPath += 'index.html';
  // Contain within root.
  const filePath = normalize(join(root, urlPath));
  if (!filePath.startsWith(normalize(root))) {
    res.statusCode = 403;
    res.end('forbidden');
    return;
  }

  let st;
  try {
    st = statSync(filePath);
  } catch {
    res.statusCode = 404;
    res.end('not found');
    return;
  }
  if (st.isDirectory()) {
    res.statusCode = 404;
    res.end('not found');
    return;
  }

  res.setHeader('Content-Type', MIME[extname(filePath).toLowerCase()] || 'application/octet-stream');
  res.setHeader('Content-Length', st.size);
  res.setHeader('Cache-Control', 'no-store');
  if (req.method === 'HEAD') {
    res.end();
    return;
  }
  createReadStream(filePath).pipe(res);
});

server.listen(port, '127.0.0.1', () => {
  console.log(`serving ${root} at http://127.0.0.1:${port} (COOP/COEP enabled)`);
});
