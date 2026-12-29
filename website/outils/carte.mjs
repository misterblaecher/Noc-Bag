#!/usr/bin/env node
// Dessine la carte du site à partir de la dernière sauvegarde du monde.
//   node outils/carte.mjs                     dernière sauvegarde FTB Backups
//   node outils/carte.mjs "chemin/vers.zip"   une sauvegarde précise
//   node outils/carte.mjs "chemin/world"      un dossier monde (serveur éteint)
// Seules les régions modifiées depuis le dernier passage sont redessinées.
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { Zip } from './lib/zip.mjs';
import { lireNbt, extraire } from './lib/nbt.mjs';
import { encoder, decoder } from './lib/png.mjs';
import { faireCouleur, melange, EAU } from './lib/couleurs.mjs';

const ici = path.dirname(fileURLToPath(import.meta.url));
const sortie = path.join(path.dirname(ici), 'carte');
const lireJson = (f, d) => { try { return JSON.parse(fs.readFileSync(f, 'utf8')); } catch { return d; } };
const config = lireJson(path.join(ici, 'config.json'));
const couleur = faireCouleur(lireJson(path.join(ici, 'couleurs-mods.json'), {}));
const COTE = 512, VERSION = 2;

function trouverSource() {
  if (process.argv[2]) return path.resolve(process.argv[2]);
  const zips = [];
  const visiter = (d) => {
    for (const e of fs.existsSync(d) ? fs.readdirSync(d, { withFileTypes: true }) : []) {
      const f = path.join(d, e.name);
      if (e.isDirectory()) visiter(f);
      else if (e.name.endsWith('.zip')) zips.push([fs.statSync(f).mtimeMs, f]);
    }
  };
  visiter(config.sauvegardes);
  if (!zips.length) {
    console.error(`Aucune sauvegarde trouvée dans ${config.sauvegardes}.\nLance le serveur, joue un peu et attends la première sauvegarde, ou donne le chemin d'un monde.`);
    process.exit(1);
  }
  return zips.sort((a, b) => b[0] - a[0])[0][1];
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

const DECOMPRESSER = { 1: zlib.gunzipSync, 2: zlib.inflateSync, 3: (b) => b };

function dessinerRegion(b) {
  const rgba = new Uint8Array(COTE * COTE * 4), haut = new Int16Array(COTE * COTE).fill(-32768);
  const teinte = new Int32Array(COTE * COTE).fill(-1), fond = new Uint8Array(COTE * COTE);
  let vus = 0;
  for (let c = 0; c < 1024 && b.length >= 8192; c++) {
    const o = b.readUIntBE(c * 4, 3) * 4096;
    if (!o || o + 5 > b.length) continue;
    const n = b.readUInt32BE(o), type = b[o + 4];
    if (!DECOMPRESSER[type] || o + 4 + n > b.length) continue;
    let t;
    try { t = lireNbt(DECOMPRESSER[type](b.subarray(o + 5, o + 4 + n))); } catch { continue; }
    const surface = t.Heightmaps?.WORLD_SURFACE;
    if (!surface || (t.Status && !/full$/.test(t.Status))) continue;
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

/** Rectangle réellement dessiné d'une région, en coordonnées du monde. */
function cadrer(rgba, x, z) {
  let a = COTE, b = COTE, c = 0, d = 0;
  for (let v = 0, o = 3; v < COTE; v++) for (let u = 0; u < COTE; u++, o += 4) if (rgba[o]) { a = Math.min(a, u); c = Math.max(c, u + 1); b = Math.min(b, v); d = Math.max(d, v + 1); }
  return [x * COTE + a, z * COTE + b, x * COTE + c, z * COTE + d];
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

const source = trouverSource(), debut = Date.now();
console.log(`Source : ${source}`);
const monde = ouvrir(source);
const fEtat = path.join(ici, '.etat-carte.json');
let etat = lireJson(fEtat, {});
if (etat.version !== VERSION || !fs.existsSync(path.join(sortie, 'index.json'))) etat = { version: VERSION, regions: {}, cadres: {} };

const dims = new Map(), touches = new Map();
let faites = 0, gardees = 0;
const aFaire = monde.regions.map((f) => ({ f, d: dimensionDe(f) })).filter((r) => r.d && r.d.id in config.dimensions);
for (const { f, d } of aFaire) {
  const nomDim = d.id.replace(/[:/]/g, '_'), dossier = path.join(sortie, nomDim), cle = `${d.x},${d.z}`;
  const fichier = path.join(dossier, '0', `${d.x}_${d.z}.png`), marque = monde.empreinte(f);
  if (!dims.has(d.id)) { dims.set(d.id, { dossier: nomDim, tuiles: [], cadres: [] }); touches.set(d.id, new Set()); }
  if (etat.regions[f] === marque) {
    if (fs.existsSync(fichier)) { dims.get(d.id).tuiles.push(cle); dims.get(d.id).cadres.push(etat.cadres[f]); gardees++; }
    continue;
  }
  const rgba = dessinerRegion(monde.octets(f));
  etat.regions[f] = marque;
  if (!rgba) continue;
  fs.mkdirSync(path.dirname(fichier), { recursive: true });
  fs.writeFileSync(fichier, encoder(rgba, COTE, COTE));
  dims.get(d.id).tuiles.push(cle);
  dims.get(d.id).cadres.push(etat.cadres[f] = cadrer(rgba, d.x, d.z));
  touches.get(d.id).add(cle);
  if (++faites % 10 === 0) console.log(`  ${faites + gardees} régions sur ${aFaire.length}`);
}

const index = { rendu: new Date(fs.statSync(source).mtimeMs).toISOString(), cote: COTE, dimensions: [] };
for (const [id, nom] of Object.entries(config.dimensions)) {
  const d = dims.get(id);
  if (!d?.tuiles.length) continue;
  const niveaux = [d.tuiles.sort()];
  let modif = touches.get(id);
  while (niveaux.at(-1).length > 1 && niveaux.length < 6) {
    const parent = (t) => t.split(',').map((v) => Math.floor(v / 2)).join(',');
    const n = niveaux.length, liste = [...new Set(niveaux.at(-1).map(parent))].sort();
    if (liste.length === niveaux.at(-1).length) break;
    modif = new Set([...modif].map(parent));
    fs.mkdirSync(path.join(sortie, d.dossier, String(n)), { recursive: true });
    for (const t of liste) {
      const [x, z] = t.split(',').map(Number), f = path.join(sortie, d.dossier, String(n), `${x}_${z}.png`);
      if (modif.has(t) || !fs.existsSync(f)) fs.writeFileSync(f, encoder(assembler(path.join(sortie, d.dossier), n, x, z), COTE, COTE));
    }
    niveaux.push(liste);
  }
  index.dimensions.push({ id, nom, dossier: d.dossier, bornes: d.cadres.reduce((m, c) => [Math.min(m[0], c[0]), Math.min(m[1], c[1]), Math.max(m[2], c[2]), Math.max(m[3], c[3])]), niveaux });
}
if (!index.dimensions.length) { console.error('Aucune région exploitable dans cette sauvegarde.'); process.exit(1); }
fs.mkdirSync(sortie, { recursive: true });
fs.writeFileSync(path.join(sortie, 'index.json'), JSON.stringify(index));
fs.writeFileSync(fEtat, JSON.stringify(etat));
console.log(`${faites} régions dessinées, ${gardees} inchangées, en ${((Date.now() - debut) / 1000).toFixed(1)} s.\nPublie le dossier « carte » avec GitHub Desktop pour mettre le site à jour.`);
