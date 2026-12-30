#!/usr/bin/env node
// Dessine la carte du site et la publie.
//   node outils/carte.mjs                       monde du serveur en cours, sans publier
//   node outils/carte.mjs --publier             même chose, puis envoi sur le site
//   node outils/carte.mjs "chemin/sauvegarde.zip"   depuis une sauvegarde ou un autre dossier monde
//   node outils/carte.mjs --mesurer             donne seulement le carré exploré
// La carte est un carré centré sur le point d'apparition. Son bord passe par le point le plus
// éloigné où un joueur est allé. Seules les régions modifiées sont redessinées.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import zlib from 'node:zlib';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { Zip } from './lib/zip.mjs';
import { lireNbt, extraire } from './lib/nbt.mjs';
import { encoder, decoder } from './lib/png.mjs';
import { faireCouleur, melange, EAU } from './lib/couleurs.mjs';

const ici = path.dirname(fileURLToPath(import.meta.url));
const lireJson = (f, d) => { try { return JSON.parse(fs.readFileSync(f, 'utf8')); } catch { return d; } };
const config = lireJson(path.join(ici, 'config.json'));
const couleur = faireCouleur(lireJson(path.join(ici, 'couleurs-mods.json'), {}));
const COTE = 512, VERSION = 3;
const options = new Set(process.argv.slice(2).filter((a) => a.startsWith('--')));
const depot = path.resolve(config.dossierCarte), sortie = path.join(depot, 'carte');
try { os.setPriority(os.constants.priority.PRIORITY_BELOW_NORMAL); } catch { /* priorité inchangée */ }

function trouverSource() {
  const donne = process.argv.slice(2).find((a) => !a.startsWith('--'));
  const source = path.resolve(donne ?? path.join(config.serveur, 'world'));
  if (!fs.existsSync(source)) { console.error(`Monde introuvable : ${source}`); process.exit(1); }
  return source;
}

/** Donne la liste des fichiers de région, qu'ils soient dans un zip ou un dossier. */
function ouvrir(source) {
  if (fs.statSync(source).isDirectory()) {
    if (!fs.existsSync(path.join(source, 'level.dat'))) throw new Error(`Pas de level.dat dans ${source}`);
    const f = fs.readdirSync(source, { recursive: true }).map((x) => x.replaceAll('\\', '/')).filter((x) => x.endsWith('.mca'));
    return {
      regions: f, octets: (n) => fs.readFileSync(path.join(source, n)),
      empreinte: (n) => { const s = fs.statSync(path.join(source, n)); return `${s.size}-${Math.round(s.mtimeMs)}`; },
    };
  }
  const z = new Zip(source);
  const racine = z.noms().filter((n) => /(^|\/)level\.dat$/.test(n)).sort((a, b) => a.length - b.length)[0];
  if (racine === undefined) throw new Error(`Aucun monde dans ${source}`);
  const pre = racine.slice(0, -'level.dat'.length);
  return {
    regions: z.noms().filter((n) => n.startsWith(pre) && n.endsWith('.mca')).map((n) => n.slice(pre.length)),
    octets: (n) => z.octets(pre + n), empreinte: (n) => { const e = z.entrees.get(pre + n); return `${e.taille}-${e.crc}`; },
  };
}

function dimensionDe(f) {
  const m = f.match(/^(?:(DIM-1|DIM1)\/|dimensions\/([^/]+)\/(.+)\/)?region\/r\.(-?\d+)\.(-?\d+)\.mca$/);
  if (!m) return null;
  const id = m[2] ? `${m[2]}:${m[3]}` : { 'DIM-1': 'minecraft:the_nether', DIM1: 'minecraft:the_end' }[m[1]] ?? 'minecraft:overworld';
  return { id, x: +m[4], z: +m[5] };
}

const COMPLET = /(features|initialize_light|light|spawn|full)$/;

/** Rectangle des chunks où un joueur est passé (InhabitedTime > 0), ou null. */
function explorer(b, rx, rz) {
  let r = null;
  for (let c = 0; c < 1024 && b.length >= 8192; c++) {
    const o = b.readUIntBE(c * 4, 3) * 4096;
    if (!o || o + 5 > b.length) continue;
    const type = b[o + 4], n = b.readUInt32BE(o);
    if (!DECOMPRESSER[type] || o + 4 + n > b.length) continue;
    try {
      const d = DECOMPRESSER[type](b.subarray(o + 5, o + 4 + n)), k = d.indexOf('InhabitedTime');
      if (k < 0 || d.readBigInt64BE(k + 13) <= 0n) continue;
    } catch { continue; }
    const x = rx * 32 + (c & 31), z = rz * 32 + (c >> 5);
    r = r ? [Math.min(r[0], x), Math.min(r[1], z), Math.max(r[2], x + 1), Math.max(r[3], z + 1)] : [x, z, x + 1, z + 1];
  }
  return r;
}

const DECOMPRESSER = { 1: zlib.gunzipSync, 2: zlib.inflateSync, 3: (b) => b };

function dessinerRegion(b, rx, rz, carre) {
  const rgba = new Uint8Array(COTE * COTE * 4), haut = new Int16Array(COTE * COTE).fill(-32768);
  const teinte = new Int32Array(COTE * COTE).fill(-1), fond = new Uint8Array(COTE * COTE);
  let vus = 0;
  for (let c = 0; c < 1024 && b.length >= 8192; c++) {
    const o = b.readUIntBE(c * 4, 3) * 4096;
    if (!o || o + 5 > b.length) continue;
    const mx = (rx * 32 + (c & 31)) * 16, mz = (rz * 32 + (c >> 5)) * 16;
    if (mx < carre[0] || mz < carre[1] || mx >= carre[2] || mz >= carre[3]) continue;
    const n = b.readUInt32BE(o), type = b[o + 4];
    if (!DECOMPRESSER[type] || o + 4 + n > b.length) continue;
    let t;
    try { t = lireNbt(DECOMPRESSER[type](b.subarray(o + 5, o + 4 + n))); } catch { continue; }
    const surface = t.Heightmaps?.WORLD_SURFACE;
    if (!surface || (t.Status && !COMPLET.test(t.Status))) continue;
    const longs = surface.length / 8, bas = t.yPos * 16;
    const bits = { 32: 8, 37: 9, 43: 10, 52: 12 }[longs] ?? 9;
    const ocean = t.Heightmaps.OCEAN_FLOOR, sections = new Map();
    for (const s of t.sections ?? []) {
      const pal = s.block_states?.palette;
      if (!pal) continue;
      sections.set(s.Y, { pal: pal.map((p) => p.Name), data: s.block_states.data, bits: Math.max(4, 32 - Math.clz32(pal.length - 1)) });
    }
    const bloc = (x, y, z) => {
      const s = sections.get(y >> 4);
      if (!s) return 'minecraft:air';
      return s.pal[s.data ? extraire(s.data, ((y & 15) << 8) | (z << 4) | x, s.bits) : 0];
    };
    const cx = (c & 31) * 16, cz = (c >> 5) * 16;
    vus++;
    for (let z = 0; z < 16; z++) for (let x = 0; x < 16; x++) {
      const i = (cz + z) * COTE + cx + x, k = z * 16 + x;
      let y = extraire(surface, k, bits) - 1 + bas, v = null;
      for (let e = 0; e < 24 && y >= bas; e++, y--) if ((v = couleur(bloc(x, y, z))) !== null) break;
      if (v === null) continue;
      haut[i] = y;
      if (v === EAU) {
        const prof = ocean ? y + 1 - (extraire(ocean, k, bits) + bas) : 4;
        fond[i] = 1;
        teinte[i] = melange(0x4f8fd6, 0x1b3f86, Math.min(4, Math.floor(prof / 4)) / 4);
      } else teinte[i] = v;
    }
  }
  if (!vus) return null;
  // Relief à la façon des cartes du jeu : un bloc plus haut que son voisin nord est éclairé, plus bas, ombré.
  for (let z = 0, i = 0; z < COTE; z++) for (let x = 0; x < COTE; x++, i++) {
    if (teinte[i] < 0) continue;
    const nord = z ? haut[i - COTE] : haut[i];
    const d = fond[i] || nord === -32768 ? 0 : haut[i] - nord;
    const f = d > 0 ? 1.1 : d < 0 ? 0.8 : 0.96, o = i * 4;
    rgba[o] = Math.min(255, ((teinte[i] >> 16) & 255) * f);
    rgba[o + 1] = Math.min(255, ((teinte[i] >> 8) & 255) * f);
    rgba[o + 2] = Math.min(255, (teinte[i] & 255) * f);
    rgba[o + 3] = 255;
  }
  return rgba;
}

/** Réduit quatre images en une, pour les vues éloignées. */
function assembler(dossier, niveau, x, z) {
  const out = new Uint8Array(COTE * COTE * 4), demi = COTE / 2;
  for (let q = 0; q < 4; q++) {
    const f = path.join(dossier, String(niveau - 1), `${x * 2 + (q & 1)}_${z * 2 + (q >> 1)}.png`);
    if (!fs.existsSync(f)) continue;
    const { rgba } = decoder(fs.readFileSync(f));
    for (let v = 0; v < demi; v++) for (let u = 0; u < demi; u++) {
      let r = 0, g = 0, b = 0, n = 0;
      for (const p of [0, 4, COTE * 4, COTE * 4 + 4]) {
        const o = (v * 2 * COTE + u * 2) * 4 + p;
        if (rgba[o + 3]) { r += rgba[o]; g += rgba[o + 1]; b += rgba[o + 2]; n++; }
      }
      if (n < 2) continue;
      const o = ((v + (q >> 1) * demi) * COTE + u + (q & 1) * demi) * 4;
      out[o] = r / n; out[o + 1] = g / n; out[o + 2] = b / n; out[o + 3] = 255;
    }
  }
  return out;
}

const source = trouverSource(), debut = Date.now(), monde = ouvrir(source);
const niveau = lireNbt(zlib.gunzipSync(monde.octets('level.dat'))).Data;
const fEtat = path.join(depot, 'etat.json');
let etat = lireJson(fEtat, {});
if (etat.version !== VERSION) etat = { version: VERSION, explore: {}, regions: {} };

// 1. Jusqu'où les joueurs sont-ils allés, dans chaque dimension ?
const dims = new Map();
for (const f of monde.regions) {
  const d = dimensionDe(f);
  if (!d || !(d.id in config.dimensions)) continue;
  const marque = monde.empreinte(f);
  if (etat.explore[f]?.[0] !== marque) {
    let octets;
    try { octets = monde.octets(f); } catch { continue; } // fichier occupé : on garde le relevé précédent
    etat.explore[f] = [marque, explorer(octets, d.x, d.z)];
  }
  if (!dims.has(d.id)) dims.set(d.id, { fichiers: [], vu: null });
  const e = dims.get(d.id), r = etat.explore[f][1];
  e.fichiers.push({ f, d });
  if (r) e.vu = e.vu ? [Math.min(e.vu[0], r[0]), Math.min(e.vu[1], r[1]), Math.max(e.vu[2], r[2]), Math.max(e.vu[3], r[3])] : r;
}

/** Carré en blocs, aligné sur les chunks. Hors du monde principal, il est centré sur la zone visitée. */
function carreDe(id, vu) {
  const [a, b, c, d] = vu.map((v) => v * 16);
  const [x, z] = id === 'minecraft:overworld' ? [niveau.SpawnX, niveau.SpawnZ] : [(a + c) / 2, (b + d) / 2];
  const r = Math.max(x - a, c - x, z - b, d - z);
  const bas = (v) => Math.floor(v / 16) * 16, haut = (v) => Math.ceil(v / 16) * 16;
  return { centre: [Math.round(x), Math.round(z)], rayon: Math.ceil(r), carre: [bas(x - r), bas(z - r), haut(x + r), haut(z + r)] };
}

if (options.has('--mesurer')) {
  const vu = dims.get('minecraft:overworld')?.vu;
  if (!vu) { console.error('Aucun joueur n’a encore exploré ce monde.'); process.exit(1); }
  const { centre, rayon } = carreDe('minecraft:overworld', vu);
  console.log(`CARRE ${centre[0]} ${centre[1]} ${rayon}`);
  process.exit(0);
}

// 2. Dessin des régions qui touchent le carré.
const index = { rendu: (fs.statSync(source).isDirectory() ? new Date() : fs.statSync(source).mtime).toISOString(), cote: COTE, dimensions: [] };
let faites = 0, gardees = 0;
for (const [id, nom] of Object.entries(config.dimensions)) {
  const dim = dims.get(id);
  if (!dim?.vu) continue;
  const { centre, rayon, carre } = carreDe(id, dim.vu), nomDim = id.replace(/[:/]/g, '_'), dossier = path.join(sortie, nomDim);
  console.log(`» ${nom} : carré de ${(carre[2] - carre[0]).toLocaleString('fr-FR')} blocs de côté.`);
  const tuiles = [];
  let modif = new Set();
  for (const { f, d } of dim.fichiers) {
    const zone = [d.x * COTE, d.z * COTE, (d.x + 1) * COTE, (d.z + 1) * COTE];
    const coupe = [Math.max(zone[0], carre[0]), Math.max(zone[1], carre[1]), Math.min(zone[2], carre[2]), Math.min(zone[3], carre[3])];
    if (coupe[0] >= coupe[2] || coupe[1] >= coupe[3]) continue;
    const cle = `${d.x},${d.z}`, fichier = path.join(dossier, '0', `${d.x}_${d.z}.png`), marque = `${monde.empreinte(f)}|${coupe}`;
    const deja = etat.regions[f];
    if (deja?.[0] === marque && (!deja[1] || fs.existsSync(fichier))) { if (deja[1]) { tuiles.push(cle); gardees++; } continue; }
    let rgba;
    try { rgba = dessinerRegion(monde.octets(f), d.x, d.z, carre); } catch { if (fs.existsSync(fichier)) tuiles.push(cle); continue; }
    etat.regions[f] = [marque, Boolean(rgba)];
    if (!rgba) continue;
    fs.mkdirSync(path.dirname(fichier), { recursive: true });
    fs.writeFileSync(fichier, encoder(rgba, COTE, COTE));
    tuiles.push(cle); modif.add(cle); faites++;
  }
  if (!tuiles.length) continue;
  const niveaux = [tuiles.sort()];
  while (niveaux.at(-1).length > 1 && niveaux.length < 7) {
    const parent = (t) => t.split(',').map((v) => Math.floor(v / 2)).join(',');
    const n = niveaux.length, liste = [...new Set(niveaux.at(-1).map(parent))].sort();
    if (liste.length === niveaux.at(-1).length) break;
    modif = new Set([...modif].map(parent));
    fs.mkdirSync(path.join(dossier, String(n)), { recursive: true });
    for (const t of liste) {
      const [x, z] = t.split(',').map(Number), f = path.join(dossier, String(n), `${x}_${z}.png`);
      if (modif.has(t) || !fs.existsSync(f)) fs.writeFileSync(f, encoder(assembler(dossier, n, x, z), COTE, COTE));
    }
    niveaux.push(liste);
  }
  index.dimensions.push({ id, nom, dossier: nomDim, centre, rayon, bornes: carre, niveaux });
}
if (!index.dimensions.length) { console.error('Aucun joueur n’a encore exploré ce monde.'); process.exit(1); }
fs.writeFileSync(path.join(sortie, 'index.json'), JSON.stringify(index));
fs.writeFileSync(fEtat, JSON.stringify(etat));
console.log(`» ${faites} régions dessinées, ${gardees} inchangées, en ${((Date.now() - debut) / 1000).toFixed(1).replace('.', ',')} s.`);

// 3. Envoi sur la branche « carte » : un seul commit, remplacé à chaque fois, pour ne pas alourdir le dépôt.
if (options.has('--publier')) {
  const git = (...a) => execFileSync('git', ['-C', depot, '-c', 'user.name=Carte Noc-Bag', '-c', 'user.email=carte@noc-bag.invalid', '-c', 'core.autocrlf=false', ...a], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], timeout: 15 * 60000 }).trim();
  try {
    if (!fs.existsSync(path.join(depot, '.git'))) git('init', '--quiet');
    fs.mkdirSync(path.join(depot, '.github', 'workflows'), { recursive: true });
    fs.copyFileSync(path.join(ici, 'publier-carte.yml'), path.join(depot, '.github', 'workflows', 'publier-carte.yml'));
    git('add', '-A', 'carte', '.github');
    const arbre = git('write-tree'), commit = git('commit-tree', arbre, '-m', `Carte du ${new Date(index.rendu).toLocaleString('fr-FR')}`);
    git('update-ref', `refs/heads/${config.brancheCarte}`, commit);
    console.log('» Envoi vers GitHub…');
    git('push', '--force', '--quiet', config.depot, `${commit}:refs/heads/${config.brancheCarte}`);
    git('update-ref', `refs/remotes/origin/${config.brancheCarte}`, commit);
    console.log('» Carte envoyée. Le site est à jour dans une à deux minutes.');
  } catch (e) {
    console.error(`» Envoi impossible : ${String(e.stderr || e.message).trim().split('\n').at(-1)}`);
    process.exit(2);
  }
}
