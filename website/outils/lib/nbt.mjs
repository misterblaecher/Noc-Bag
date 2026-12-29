// Lecture du format NBT de Minecraft. Les tableaux restent des vues sur le tampon, sans copie.
export function lireNbt(b) {
  let p = 0;
  const chaine = () => { const n = b.readUInt16BE(p); p += 2 + n; return b.toString('utf8', p - n, p); };
  const vue = (octets) => { const n = b.readInt32BE(p); p += 4 + n * octets; return b.subarray(p - n * octets, p); };
  const valeur = (t) => {
    switch (t) {
      case 1: return b.readInt8(p++);
      case 2: p += 2; return b.readInt16BE(p - 2);
      case 3: p += 4; return b.readInt32BE(p - 4);
      case 4: p += 8; return b.readBigInt64BE(p - 8);
      case 5: p += 4; return b.readFloatBE(p - 4);
      case 6: p += 8; return b.readDoubleBE(p - 8);
      case 7: return vue(1);
      case 8: return chaine();
      case 9: {
        const s = b[p++], n = b.readInt32BE(p); p += 4;
        const r = [];
        for (let i = 0; i < n; i++) r.push(valeur(s));
        return r;
      }
      case 10: {
        const o = {};
        for (let s; (s = b[p++]);) { const nom = chaine(); o[nom] = valeur(s); }
        return o;
      }
      case 11: return vue(4);
      case 12: return vue(8);
      default: throw new Error(`Étiquette NBT inconnue : ${t}`);
    }
  };
  if (b[p++] !== 10) throw new Error('NBT inattendu');
  chaine();
  return valeur(10);
}

/** Extrait la valeur n° i d'un tableau de longs compacté (format 1.16 et suivants). */
export function extraire(b, i, bits) {
  const par = Math.floor(64 / bits), o = Math.floor(i / par) * 8, d = (i % par) * bits;
  const haut = b.readUInt32BE(o), bas = b.readUInt32BE(o + 4), masque = (1 << bits) - 1;
  if (d >= 32) return (haut >>> (d - 32)) & masque;
  return ((bas >>> d) | (d ? haut << (32 - d) : 0)) & masque;
}
