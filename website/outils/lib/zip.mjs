// Lecture d'archives .zip et .jar sans dépendance (Zip64 compris, pour les grosses sauvegardes).
import fs from 'node:fs';
import zlib from 'node:zlib';

export class Zip {
  constructor(source) {
    if (Buffer.isBuffer(source)) {
      this.taille = source.length;
      this.lire = (pos, n) => source.subarray(pos, pos + n);
      this.fermer = () => {};
    } else {
      const fd = fs.openSync(source, 'r');
      this.taille = fs.fstatSync(fd).size;
      this.lire = (pos, n) => {
        const b = Buffer.alloc(n);
        const lu = fs.readSync(fd, b, 0, n, pos);
        return b.subarray(0, lu);
      };
      this.fermer = () => fs.closeSync(fd);
    }
    this.entrees = new Map();
    this.#index();
  }

  #index() {
    const n = Math.min(this.taille, 65557);
    const base = this.taille - n;
    const fin = this.lire(base, n);
    let i = fin.length - 22;
    while (i >= 0 && fin.readUInt32LE(i) !== 0x06054b50) i--;
    if (i < 0) throw new Error('Archive illisible ou incomplète');
    let nb = fin.readUInt16LE(i + 10);
    let taille = fin.readUInt32LE(i + 12);
    let debut = fin.readUInt32LE(i + 16);
    if (nb === 0xffff || taille === 0xffffffff || debut === 0xffffffff) {
      const loc = this.lire(base + i - 20, 20);
      if (loc.length === 20 && loc.readUInt32LE(0) === 0x07064b50) {
        const e = this.lire(Number(loc.readBigUInt64LE(8)), 56);
        nb = Number(e.readBigUInt64LE(32));
        taille = Number(e.readBigUInt64LE(40));
        debut = Number(e.readBigUInt64LE(48));
      }
    }
    const c = this.lire(debut, taille);
    for (let p = 0, k = 0; k < nb && p + 46 <= c.length; k++) {
      if (c.readUInt32LE(p) !== 0x02014b50) break;
      const ln = c.readUInt16LE(p + 28), lx = c.readUInt16LE(p + 30), lc = c.readUInt16LE(p + 32);
      const e = {
        nom: c.toString('utf8', p + 46, p + 46 + ln).replaceAll('\\', '/'),
        methode: c.readUInt16LE(p + 10),
        crc: c.readUInt32LE(p + 16),
        comprime: c.readUInt32LE(p + 20),
        taille: c.readUInt32LE(p + 24),
        pos: c.readUInt32LE(p + 42),
      };
      for (let x = p + 46 + ln, bout = x + lx; x + 4 <= bout;) {
        const id = c.readUInt16LE(x), l = c.readUInt16LE(x + 2);
        if (id === 1) {
          let q = x + 4;
          for (const champ of ['taille', 'comprime', 'pos']) {
            if (e[champ] === 0xffffffff) { e[champ] = Number(c.readBigUInt64LE(q)); q += 8; }
          }
        }
        x += 4 + l;
      }
      this.entrees.set(e.nom, e);
      p += 46 + ln + lx + lc;
    }
  }

  noms() { return [...this.entrees.keys()]; }
  a(nom) { return this.entrees.has(nom); }

  octets(nom) {
    const e = this.entrees.get(nom);
    if (!e) return null;
    const h = this.lire(e.pos, 30);
    const brut = this.lire(e.pos + 30 + h.readUInt16LE(26) + h.readUInt16LE(28), e.comprime);
    if (e.methode === 0) return brut;
    if (e.methode === 8) return zlib.inflateRawSync(brut);
    throw new Error(`Compression ${e.methode} non prise en charge : ${nom}`);
  }

  texte(nom) { return this.octets(nom)?.toString('utf8').replace(/^\uFEFF/, '') ?? null; }
  json(nom) { const t = this.texte(nom); try { return t && JSON.parse(t); } catch { return null; } }
}
