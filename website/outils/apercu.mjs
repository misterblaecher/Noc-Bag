#!/usr/bin/env node
// Petit serveur local pour regarder le site avant de le publier : http://localhost:4173
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const racine = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const carteWeb = path.resolve(JSON.parse(fs.readFileSync(path.join(racine, 'outils/config.json'), 'utf8')).dossierCarte);
const TYPES = { html: 'text/html; charset=utf-8', css: 'text/css', js: 'text/javascript', json: 'application/json', svg: 'image/svg+xml', png: 'image/png', webp: 'image/webp', woff2: 'font/woff2' };
const port = Number(process.argv[2] ?? 4173);
http.createServer((q, r) => {
  let p = decodeURIComponent(new URL(q.url, 'http://x').pathname);
  if (p.endsWith('/')) p += 'index.html';
  // La carte générée vit hors du dépôt ; lieux.json reste dans website/carte.
  const rendue = p.startsWith('/carte/') && path.join(carteWeb, path.normalize(p));
  const f = rendue && rendue.startsWith(path.join(carteWeb, 'carte') + path.sep) && fs.existsSync(rendue) ? rendue : path.join(racine, path.normalize(p));
  if (!(f.startsWith(racine + path.sep) || f === rendue) || !fs.existsSync(f) || !fs.statSync(f).isFile()) { r.writeHead(404); return r.end('Introuvable'); }
  r.writeHead(200, { 'content-type': TYPES[f.split('.').pop()] ?? 'application/octet-stream', 'cache-control': 'no-store' });
  fs.createReadStream(f).pipe(r);
}).listen(port, '127.0.0.1', () => console.log(`Site visible sur http://localhost:${port}  (Ctrl+C pour arrêter)`));
