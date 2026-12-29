// Lecture et écriture de PNG sans dépendance.
import zlib from 'node:zlib';

const TABLE = Uint32Array.from({ length: 256 }, (_, n) => {
  for (let k = 0; k < 8; k++) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1;
  return n >>> 0;
});
const crc = (b) => {
  let c = 0xffffffff;
  for (const o of b) c = TABLE[(c ^ o) & 255] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
};
const bloc = (type, data) => {
  const b = Buffer.alloc(12 + data.length);
  b.writeUInt32BE(data.length, 0);
  b.write(type, 4, 'latin1');
  data.copy(b, 8);
  b.writeUInt32BE(crc(b.subarray(4, 8 + data.length)), 8 + data.length);
  return b;
};

/** Encode des pixels RGBA ; passe en palette quand 256 couleurs suffisent. */
export function encoder(rgba, l, h) {
  const px = new Uint32Array(rgba.buffer, rgba.byteOffset, l * h);
  const palette = new Map();
  const index = Buffer.alloc((l + 1) * h);
  let indexe = true;
  for (let y = 0, i = 0; y < h && indexe; y++) {
    for (let x = 0; x < l; x++, i++) {
      let n = palette.get(px[i]);
      if (n === undefined) {
        if (palette.size === 256) { indexe = false; break; }
        palette.set(px[i], n = palette.size);
      }
      index[y * (l + 1) + 1 + x] = n;
    }
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(l, 0); ihdr.writeUInt32BE(h, 4);
  ihdr[8] = 8; ihdr[9] = indexe ? 3 : 6;
  const blocs = [Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), bloc('IHDR', ihdr)];
  let lignes = index;
  if (indexe) {
    const plte = Buffer.alloc(palette.size * 3), trns = Buffer.alloc(palette.size);
    for (const [c, n] of palette) {
      plte[n * 3] = c & 255; plte[n * 3 + 1] = (c >> 8) & 255; plte[n * 3 + 2] = (c >> 16) & 255;
      trns[n] = c >>> 24;
    }
    blocs.push(bloc('PLTE', plte), bloc('tRNS', trns));
  } else {
    lignes = Buffer.alloc((l * 4 + 1) * h);
    for (let y = 0; y < h; y++) Buffer.from(rgba.buffer, rgba.byteOffset + y * l * 4, l * 4).copy(lignes, y * (l * 4 + 1) + 1);
  }
  blocs.push(bloc('IDAT', zlib.deflateSync(lignes, { level: 9 })), bloc('IEND', Buffer.alloc(0)));
  return Buffer.concat(blocs);
}

/** Décode un PNG non entrelacé en RGBA. */
export function decoder(b) {
  let p = 8, l, h, prof, type, plte, trns;
  const idat = [];
  while (p < b.length) {
    const n = b.readUInt32BE(p), t = b.toString('latin1', p + 4, p + 8), d = b.subarray(p + 8, p + 8 + n);
    if (t === 'IHDR') {
      l = d.readUInt32BE(0); h = d.readUInt32BE(4); prof = d[8]; type = d[9];
      if (d[12]) throw new Error('PNG entrelacé');
    } else if (t === 'PLTE') plte = d;
    else if (t === 'tRNS') trns = d;
    else if (t === 'IDAT') idat.push(d);
    p += 12 + n;
  }
  const canaux = { 0: 1, 2: 3, 3: 1, 4: 2, 6: 4 }[type];
  const pas = Math.max(1, (canaux * prof) >> 3), large = Math.ceil((l * canaux * prof) / 8);
  const s = zlib.inflateSync(Buffer.concat(idat));
  const out = new Uint8Array(l * h * 4);
  let av = Buffer.alloc(large);
  for (let y = 0; y < h; y++) {
    const f = s[y * (large + 1)], li = s.subarray(y * (large + 1) + 1, (y + 1) * (large + 1));
    for (let i = 0; i < large; i++) {
      const a = i >= pas ? li[i - pas] : 0, u = av[i], c = i >= pas ? av[i - pas] : 0;
      if (f === 1) li[i] += a;
      else if (f === 2) li[i] += u;
      else if (f === 3) li[i] += (a + u) >> 1;
      else if (f === 4) {
        const q = a + u - c, pa = Math.abs(q - a), pb = Math.abs(q - u), pc = Math.abs(q - c);
        li[i] += pa <= pb && pa <= pc ? a : pb <= pc ? u : c;
      }
    }
    const val = (n) => {
      if (prof === 8) return li[n];
      if (prof === 16) return li[n * 2];
      return (li[(n * prof) >> 3] >> (8 - prof - ((n * prof) & 7))) & ((1 << prof) - 1);
    };
    const ech = prof < 8 ? 255 / ((1 << prof) - 1) : 1;
    for (let x = 0; x < l; x++) {
      const o = (y * l + x) * 4, i = x * canaux;
      if (type === 3) {
        const n = val(x);
        out[o] = plte[n * 3]; out[o + 1] = plte[n * 3 + 1]; out[o + 2] = plte[n * 3 + 2]; out[o + 3] = trns && n < trns.length ? trns[n] : 255;
      } else if (type === 0 || type === 4) {
        out[o] = out[o + 1] = out[o + 2] = val(i) * ech; out[o + 3] = type === 4 ? val(i + 1) : 255;
      } else {
        out[o] = val(i); out[o + 1] = val(i + 1); out[o + 2] = val(i + 2); out[o + 3] = type === 6 ? val(i + 3) : 255;
      }
    }
    av = li;
  }
  return { l, h, rgba: out };
}
