#!/usr/bin/env node
// Met à jour l'encyclopédie à partir des .jar du serveur.
//   node outils/mods.mjs "A:/MinecraftServers/Noc-Bag/mods"
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { Zip } from './lib/zip.mjs';
import { decoder } from './lib/png.mjs';

const ici = path.dirname(fileURLToPath(import.meta.url));
const site = path.dirname(ici);
const config = JSON.parse(fs.readFileSync(path.join(ici, 'config.json'), 'utf8'));
const dossier = process.argv[2] ?? path.join(config.serveur, 'mods');
const fiches = JSON.parse(fs.readFileSync(path.join(ici, 'fiches.json'), 'utf8'));
const IGNORER = new Set(['minecraft', 'neoforge', 'java']);

/** Lit la partie utile d'un neoforge.mods.toml : mods, dépendances et licence. */
function lireToml(t) {
  const r = { mods: [], deps: {}, licence: '' };
  let cible = r;
  const re = /^[ \t]*(?:\[\[?\s*([^\]#]+?)\s*\]?\]|"?([\w-]+)"?\s*=\s*(?:'''([\s\S]*?)'''|"""([\s\S]*?)"""|"((?:[^"\\]|\\.)*)"|'([^']*)'|([^\r\n#]+)))/gm;
  for (const m of t.replace(/^\s*#.*$/gm, '').matchAll(re)) {
    if (m[1]) {
      const n = m[1].replaceAll('"', '');
      if (n === 'mods') r.mods.push(cible = {});
      else if (n.startsWith('dependencies')) (r.deps[n.split('.')[1] ?? ''] ??= []).push(cible = {});
      else cible = {};
    } else {
      const v = (m[3] ?? m[4] ?? m[5] ?? m[6] ?? m[7] ?? '').trim();
      if (cible === r) { if (m[2] === 'license') r.licence = v; } else cible[m[2]] = v;
    }
  }
  return r;
}

const compter = (noms, re) => noms.reduce((n, x) => n + re.test(x), 0);
const lisible = (id) => id.split(':').pop().replaceAll('_', ' ');

function couleursDe(z, noms, sortie) {
  const modele = (id, vus = 0) => {
    if (!id || vus > 6) return {};
    const [ns, p] = id.includes(':') ? id.split(':') : ['minecraft', id];
    const j = z.json(`assets/${ns}/models/${p}.json`);
    return j ? { ...modele(j.parent, vus + 1), ...j.textures } : {};
  };
  const moyenne = new Map();
  const teinte = (ref, tx) => {
    for (let k = 0; k < 6 && typeof ref === 'string' && ref.startsWith('#'); k++) ref = tx[ref.slice(1)];
    if (typeof ref !== 'string' || ref.startsWith('#')) return undefined;
    const [ns, p] = ref.includes(':') ? ref.split(':') : ['minecraft', ref];
    const f = `assets/${ns}/textures/${p}.png`;
    if (!z.a(f)) return undefined;
    if (!moyenne.has(f)) {
      try {
        const { l, h, rgba } = decoder(z.octets(f));
        const n = l * Math.min(l, h);
        let r = 0, v = 0, b = 0, a = 0;
        for (let i = 0; i < n * 4; i += 4) if (rgba[i + 3] > 128) { r += rgba[i]; v += rgba[i + 1]; b += rgba[i + 2]; a++; }
        moyenne.set(f, a < n * 0.35 ? null : [r, v, b].map((c) => Math.round(c / a).toString(16).padStart(2, '0')).join(''));
      } catch { moyenne.set(f, undefined); }
    }
    return moyenne.get(f);
  };
  for (const n of noms) {
    const m = n.match(/^assets\/([^/]+)\/blockstates\/(.+)\.json$/);
    if (!m || m[1] === 'minecraft') continue;
    const j = z.json(n);
    let v = j?.variants ? Object.values(j.variants)[0] : j?.multipart?.[0]?.apply;
    if (Array.isArray(v)) v = v[0];
    const tx = modele(v?.model);
    for (const cle of ['top', 'up', 'end', 'all', 'texture', 'side', 'particle', ...Object.keys(tx)]) {
      if (!(cle in tx)) continue;
      const c = teinte(tx[cle], tx);
      if (c !== undefined) { sortie[`${m[1]}:${m[2]}`] = c; break; }
    }
  }
}

const mods = [], blocs = {}, couleurs = {};
for (const f of fs.readdirSync(dossier).filter((x) => x.endsWith('.jar')).sort()) {
  const chemin = path.join(dossier, f);
  const racine = new Zip(chemin);
  const archives = [racine];
  for (const n of racine.noms()) if (/^META-INF\/jarjar\/.+\.jar$/.test(n)) { try { archives.push(new Zip(racine.octets(n))); } catch { /* archive imbriquée illisible */ } }

  const lus = archives.map((z) => ({ z, t: z.texte('META-INF/neoforge.mods.toml') })).map(({ z, t }) => ({ z, t: t && lireToml(t) }));
  const tete = lus.find((x) => x.t?.mods.length);
  if (!tete) { console.warn(`  ignoré (pas de fiche NeoForge) : ${f}`); continue; }
  const m = tete.t.mods[0], fiche = fiches.mods[m.modId] ?? {};
  // Un paquet groupé (jar imbriqué qui porte le contenu) compte avec ses modules.
  const modules = lus.filter((x) => x !== tete && x.t?.mods.length && (fiche.modules ?? []).includes(x.t.mods[0].modId));
  const deps = new Set(fiche.deps);
  let nbBlocs = 0, nbRecettes = 0, nbDemos = 0;
  const noms = new Set();
  for (const { z, t } of [tete, ...modules]) {
    const l = z.noms();
    nbBlocs += compter(l, /^assets\/(?!minecraft\/)[^/]+\/blockstates\/.+\.json$/);
    nbRecettes += compter(l, /^data\/[^/]+\/recipe\/.+\.json$/);
    nbDemos += compter(l, /^assets\/[^/]+\/ponder\/.+\.nbt$/);
    for (const mod of t.mods) for (const d of t.deps[mod.modId] ?? []) {
      if (d.modId && (d.type ?? 'required').toLowerCase() === 'required' && d.mandatory !== 'false' && !IGNORER.has(d.modId)) deps.add(d.modId);
    }
    for (const n of l) {
      const g = n.match(/^assets\/([^/]+)\/lang\/en_us\.json$/);
      if (!g || g[1] === 'minecraft') continue;
      const langue = { ...z.json(n), ...z.json(n.replace('en_us', 'fr_fr')) };
      for (const [k, v] of Object.entries(langue)) if (/^(block|item)\.[^.]+\.[^.]+$/.test(k) && typeof v === 'string' && v.length < 60) noms.add(v.replace(/§./g, ''));
    }
    couleursDe(z, l, couleurs);
  }
  const fournis = lus.flatMap((x) => x.t?.mods.map((y) => y.modId) ?? []);
  let version = m.version ?? '';
  if (version.includes('$')) version = racine.texte('META-INF/MANIFEST.MF')?.match(/Implementation-Version:\s*(\S+)/)?.[1] ?? f.match(/(\d[\w.+-]*)\.jar$/)?.[1] ?? '';
  mods.push({
    id: m.modId, nom: fiche.nom ?? m.displayName, version, fichier: f, poids: fs.statSync(chemin).size,
    cat: fiche.cat ?? 'divers', role: fiche.role ?? m.description?.replace(/\s+/g, ' ').slice(0, 220) ?? '', essai: fiche.essai,
    cote: fiche.cote ?? 'tous', licence: tete.t.licence, blocs: nbBlocs, recettes: nbRecettes, demos: nbDemos,
    deps: [...deps], modules: modules.map((x) => x.t.mods[0].displayName), fournis,
  });
  if (noms.size) blocs[m.modId] = [...noms].sort((a, b) => a.localeCompare(b, 'fr'));
  if (!fiches.mods[m.modId]) console.warn(`  à décrire dans outils/fiches.json : ${m.modId} (${m.displayName})`);
}

// Une dépendance fournie par une archive imbriquée renvoie vers le mod qui la contient.
const parId = new Map(mods.map((m) => [m.id, m]));
const hote = (id) => (parId.has(id) ? id : mods.find((m) => m.fournis.includes(id) && m.modules.length)?.id ?? null);
const embarque = (id) => mods.some((m) => m.fournis.includes(id));
const manquants = new Set();
for (const m of mods) {
  const r = new Set();
  for (const d of m.deps) {
    if (m.fournis.includes(d)) continue;
    const h = hote(d);
    if (h && h !== m.id) r.add(h); else if (!h && !embarque(d)) manquants.add(`${m.nom} demande ${lisible(d)}`);
  }
  m.deps = [...r];
}
for (const m of mods) delete m.fournis;

const ecrire = (f, o) => fs.writeFileSync(path.join(site, f), JSON.stringify(o));
ecrire('assets/data/mods.json', { categories: fiches.categories, mods });
ecrire('assets/data/blocs.json', blocs);
fs.writeFileSync(path.join(ici, 'couleurs-mods.json'), JSON.stringify(couleurs));
console.log(`${mods.length} mods, ${Object.values(blocs).flat().length} noms de blocs et objets, ${Object.keys(couleurs).length} couleurs.`);
for (const x of manquants) console.warn(`  dépendance absente : ${x}`);
