// Illustrations en blocs, dessinées sur un canvas et orientables à la souris, au doigt ou aux boutons.
// Une seule taille de bloc : trier les blocs par profondeur suffit alors pour un rendu exact.
(() => {
  const TEINTES = { pierre: '#d0c3a9', creme: '#f1e7d0', fer: '#847969', sombre: '#3a3531', noir: '#1b1918', rouge: '#cf171b', bordeaux: '#8e1215' };

  class Volume {
    constructor() { this.v = new Map(); }
    poser(x, y, z, c) { const k = `${x},${y},${z}`; if (c) this.v.set(k, [x, y, z, c]); else this.v.delete(k); return this; }
    boite(x, y, z, l, h, p, c) { for (let i = 0; i < l; i++) for (let j = 0; j < h; j++) for (let k = 0; k < p; k++) this.poser(x + i, y + j, z + k, c); return this; }
    /** Disque plein, axe vertical (y) ou horizontal (z). */
    disque(cx, cy, cz, r, e, c, axe = 'y', trou = 0) {
      const n = Math.ceil(r);
      for (let a = -n; a <= n; a++) for (let b = -n; b <= n; b++) {
        const d = Math.hypot(a, b);
        if (d > r || d < trou) continue;
        for (let k = 0; k < e; k++) axe === 'y' ? this.poser(cx + a, cy + k, cz + b, c) : this.poser(cx + a, cy + b, cz + k, c);
      }
      return this;
    }
    roue(cx, cy, cz, r, e, dents, c, c2) {
      const n = r + 3;
      for (let a = -n; a <= n; a++) for (let b = -n; b <= n; b++) {
        const d = Math.hypot(a, b), t = ((Math.atan2(b, a) / (2 * Math.PI)) * dents + dents) % 1;
        const rayon = ((Math.atan2(b, a) / (2 * Math.PI)) * 6 + 6.5) % 1;
        const dent = d <= r + 2.4 && t > .25 && t < .75;
        if (!(d <= r || dent) || (d > r * .34 && d < r * .72 && Math.abs(rayon - .5) > .17 / (d / r))) continue;
        for (let k = 0; k < e; k++) this.poser(cx + a, cy + b, cz + k, d < r * .34 ? c2 : c);
      }
      return this;
    }
    fusee(cx, y, cz, r, h) {
      for (let j = 0; j < h; j++) this.disque(cx, y + j, cz, r + .3, 1, j < 3 || (j > h * .28 && j < h * .28 + 3) ? 'rouge' : 'creme');
      const n = Math.round(r * 2.2);
      for (let j = 0; j < n; j++) this.disque(cx, y + h + j, cz, (r + .3) * Math.sqrt(1 - j / n), 1, 'rouge');
      this.boite(cx, y + h + n, cz, 1, 3, 1, 'noir');
      for (const [a, b] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) for (let i = 0; i <= r; i++) for (let j = 0; j < r * 2.6 - i * 1.7; j++) this.poser(cx + a * (r + i), y - 2 + j, cz + b * (r + i), i === Math.ceil(r) ? 'bordeaux' : 'rouge');
      this.disque(cx, y - 2, cz, r - .6, 2, 'noir');
      return this;
    }
  }

  const FIGURES = {
    // Pas de tir : l'usine, la voie ferrée et la fusée.
    decollage() {
      const m = new Volume();
      m.boite(-23, -3, -19, 48, 2, 40, 'noir').boite(-22, -1, -18, 46, 1, 38, 'sombre');
      for (let x = -22; x < 24; x += 5) for (let z = -18; z < 20; z += 5) { const v = Math.sin(x * 13 + z * 7); m.boite(x, -1, z, 4, 1, 4, v > .55 ? 'pierre' : v < -.4 ? 'sombre' : 'fer'); }
      // Usine à dalles en porte-à-faux.
      m.boite(-18, 0, -13, 18, 22, 15, 'sombre');
      for (let f = 0; f < 4; f++) {
        const y = 1 + f * 6;
        m.boite(-20, y, -15, 22, 2, 19, f === 3 ? 'creme' : 'pierre');
        if (f < 3) { for (let x = -19; x < 2; x += 4) m.boite(x, y + 2, 2, 1, 4, 1, 'pierre'); for (let z = -14; z < 3; z += 4) m.boite(0, y + 2, z, 1, 4, 1, 'pierre'); }
      }
      m.boite(-16, 21, -12, 11, 4, 9, 'sombre').boite(-17, 25, -13, 13, 1, 11, 'pierre');
      for (const x of [-15, -10]) { m.disque(x, 26, -8, 1.9, 9, 'fer').disque(x, 29, -8, 2.3, 1, 'noir').disque(x, 35, -8, 2.4, 1, 'creme').disque(x, 36, -8, 1.2, 1, 'noir'); }
      m.roue(-10, 11, 4, 5, 2, 10, 'creme', 'rouge');
      // Portique et fusée.
      m.boite(6, 0, -11, 17, 2, 17, 'pierre').boite(8, 2, -9, 13, 1, 13, 'noir');
      for (const [x, z] of [[4, -10], [4, -6]]) m.boite(x, 0, z, 1, 35, 1, 'noir');
      for (let y = 4; y < 35; y += 6) m.boite(4, y, -10, 1, 1, 5, 'fer');
      m.boite(3, 35, -11, 3, 1, 7, 'creme').boite(5, 24, -8, 6, 1, 2, 'noir').boite(5, 12, -8, 5, 1, 2, 'noir');
      m.fusee(14, 5, -3, 4, 20).disque(14, 18, 1, 1.6, 1, 'noir', 'z');
      // Voie et locomotive.
      for (let x = -22; x < 24; x += 2) m.boite(x, 0, 11, 1, 1, 6, 'noir');
      m.boite(-22, 1, 12, 46, 1, 1, 'creme').boite(-22, 1, 15, 46, 1, 1, 'creme');
      m.boite(-15, 2, 11, 21, 2, 6, 'noir').boite(-14, 4, 11, 5, 6, 6, 'sombre').boite(-15, 10, 10, 7, 1, 8, 'creme').boite(-9, 4, 12, 13, 4, 4, 'rouge').boite(1, 8, 13, 2, 3, 2, 'noir').boite(-4, 8, 13, 2, 1, 2, 'creme').boite(4, 5, 13, 1, 2, 2, 'creme');
      for (const x of [-12, -5, 1]) m.disque(x, 2, 17, 1.5, 1, 'fer', 'z');
      return m;
    },
    // Colis Create sur un tapis roulant, sous une grue.
    livraison() {
      const m = new Volume();
      m.boite(-20, -3, -12, 40, 2, 26, 'noir').boite(-19, -1, -11, 38, 1, 24, 'fer');
      m.boite(-19, 0, 0, 38, 4, 10, 'sombre').boite(-19, 4, 1, 38, 1, 8, 'noir');
      for (let x = -18; x < 19; x += 4) m.boite(x, 4, 1, 1, 1, 8, 'fer').boite(x, 1, 10, 2, 2, 1, 'pierre');
      m.boite(-9, 5, 0, 13, 13, 11, 'pierre').boite(-4, 5, -1, 3, 14, 13, 'rouge').boite(-10, 11, -1, 15, 2, 13, 'rouge').boite(-1, 7, 11, 4, 3, 1, 'creme');
      m.boite(9, 5, 2, 7, 7, 7, 'creme').boite(12, 5, 1, 1, 8, 9, 'noir').boite(-17, 5, 3, 5, 5, 5, 'fer').boite(-15, 5, 2, 1, 6, 7, 'noir');
      m.boite(-16, 0, -9, 4, 34, 4, 'creme').boite(-18, 0, -11, 8, 2, 8, 'pierre').boite(-20, 32, -9, 30, 3, 4, 'creme').boite(-22, 30, -10, 5, 6, 6, 'noir').boite(-11, 26, -9, 6, 5, 5, 'rouge');
      for (let y = 4; y < 32; y += 4) m.boite(-16, y, -9, 4, 1, 4, 'fer');
      m.boite(-3, 35, -9, 1, 2, 3, 'noir').boite(-3, 31, -8, 1, 1, 13, 'noir').boite(-3, 19, 4, 1, 13, 1, 'noir').boite(-5, 23, 3, 5, 3, 3, 'noir');
      return m;
    },
    // Train d'engrenages sur son socle.
    engrenages() {
      const m = new Volume();
      m.boite(-24, -3, -8, 48, 3, 18, 'noir').boite(-22, 0, -6, 44, 2, 14, 'pierre').boite(-20, 2, -5, 40, 1, 12, 'fer');
      m.boite(-12, 3, -4, 6, 16, 4, 'sombre').boite(9, 3, -4, 5, 23, 4, 'sombre').boite(-13, 3, -5, 8, 2, 6, 'pierre').boite(8, 3, -5, 7, 2, 6, 'pierre');
      m.roue(-9, 20, 1, 12, 3, 16, 'creme', 'noir').disque(-9, 20, -6, 1.5, 13, 'fer', 'z').disque(-9, 20, 4, 2.6, 2, 'rouge', 'z');
      m.roue(11, 28, 1, 8, 3, 11, 'rouge', 'creme').disque(11, 28, -6, 1.5, 13, 'fer', 'z');
      m.roue(13, 10, 3, 5, 2, 8, 'pierre', 'noir').disque(13, 10, -4, 1.3, 12, 'noir', 'z');
      m.boite(-21, 3, 3, 4, 6, 4, 'rouge').boite(-22, 9, 2, 6, 1, 6, 'creme');
      return m;
    },
    // Fusée posée sur la Lune.
    alunissage() {
      const m = new Volume(), R = 17;
      const crateres = [[9, 10, 11, 5], [-11, 9, 9, 4], [2, 3, 17, 4], [-5, 12, -11, 4], [14, -3, 9, 5], [-15, -2, 6, 4], [-6, -7, 15, 5], [15, 6, -5, 4]];
      for (let x = -R; x <= R; x++) for (let y = -R; y <= R; y++) for (let z = -R; z <= R; z++) {
        const d = Math.hypot(x, y, z);
        if (d > R + .2 || d < R - 3 || y > R - 2) continue;
        const c = crateres.find(([a, b, k, r]) => Math.hypot(x - a, y - b, z - k) < r);
        if (c && d > R - 1.4) continue;
        m.poser(x, y, z, c ? 'fer' : Math.sin(x * 5.1 + y * 3.7 + z * 4.3) > .86 ? 'pierre' : 'creme');
      }
      m.boite(-7, 15, -7, 14, 1, 14, 'sombre');
      m.fusee(0, 19, 0, 3, 13).disque(0, 27, 3, 1.2, 1, 'noir', 'z');
      m.boite(-10, 14, 5, 1, 10, 1, 'noir').boite(-15, 20, 5, 5, 4, 1, 'rouge');
      return m;
    },
    // Le lion de Noc-Bag.
    lion() {
      const m = new Volume();
      m.boite(-16, -14, -7, 32, 9, 14, 'noir').boite(-12, -5, -5, 24, 2, 10, 'noir').boite(-3, -14, 7, 6, 11, 1, 'creme').boite(-1, -14, 8, 2, 9, 1, 'rouge');
      for (let x = -15; x <= 15; x++) for (let y = -6; y <= 26; y++) for (let z = -11; z <= 5; z++) {
        const b = 2 * (Math.abs(Math.sin(Math.round(x / 3) * 7.3 + Math.round(y / 3) * 4.1)) - .5);
        const d = Math.hypot(x / 14, (y - 10) / 15, (z + 3) / 9) + b * .06;
        if (d < 1) m.poser(x, y, z, Math.sin(Math.round(x / 3) * 3.1 + Math.round(y / 3) * 5.7 + Math.round(z / 3)) > .45 ? 'bordeaux' : 'rouge');
      }
      m.boite(-8, 1, 4, 16, 18, 4, 'pierre').boite(-9, 11, 8, 18, 4, 2, 'noir').boite(-10, 13, 0, 1, 2, 9, 'noir').boite(9, 13, 0, 1, 2, 9, 'noir');
      m.boite(-1, 11, 9, 2, 2, 1, null).boite(-7, 13, 10, 2, 1, 1, 'creme').boite(2, 13, 10, 2, 1, 1, 'creme');
      m.boite(-2, 6, 8, 4, 5, 2, 'pierre').boite(-5, 1, 8, 10, 5, 3, 'creme').boite(-2, 5, 10, 4, 2, 2, 'noir').boite(0, 2, 11, 1, 3, 1, 'fer').boite(-4, -1, 6, 8, 2, 4, 'creme');
      for (const x of [-11, 7]) m.boite(x, 21, -3, 4, 4, 3, 'rouge').boite(x + 1, 22, 0, 2, 2, 1, 'creme');
      return m;
    },
  };

  // Six orientations : normale, coin de départ et deux arêtes de la face.
  const FACES = [
    { n: [0, 1, 0], o: [0, 1, 0], u: [1, 0, 0], v: [0, 0, 1], k: 1 }, { n: [0, 0, 1], o: [0, 0, 1], u: [1, 0, 0], v: [0, 1, 0], k: .74 }, { n: [0, 0, -1], o: [0, 0, 0], u: [1, 0, 0], v: [0, 1, 0], k: .62 },
    { n: [1, 0, 0], o: [1, 0, 0], u: [0, 0, 1], v: [0, 1, 0], k: .54 }, { n: [-1, 0, 0], o: [0, 0, 0], u: [0, 0, 1], v: [0, 1, 0], k: .58 },
  ];
  const nuance = (hex, k) => { const n = parseInt(hex.slice(1), 16); return `rgb(${[n >> 16, (n >> 8) & 255, n & 255].map((c) => Math.round(c * k)).join(' ')})`; };

  /** Garde les faces visibles et repère les arêtes à tracer : seulement là où le plan ou la couleur change. */
  function preparer(volume) {
    const { v } = volume, a = (x, y, z) => v.get(`${x},${y},${z}`), blocs = [];
    let bas = Infinity, haut = -Infinity, rayon = 0;
    for (const [x, y, z, c] of v.values()) {
      const faces = [];
      FACES.forEach((f, i) => {
        const [nx, ny, nz] = f.n;
        if (a(x + nx, y + ny, z + nz)) return;
        const suite = (d, s) => { const p = [x + d[0] * s, y + d[1] * s, z + d[2] * s], w = a(...p); return w && w[3] === c && !a(p[0] + nx, p[1] + ny, p[2] + nz); };
        faces.push([i, !suite(f.v, -1), !suite(f.u, 1), !suite(f.v, 1), !suite(f.u, -1)]);
      });
      if (!faces.length) continue;
      blocs.push({ x, y, z, c, faces });
      bas = Math.min(bas, y); haut = Math.max(haut, y + 1); rayon = Math.max(rayon, Math.hypot(x + .5, z + .5));
    }
    return { blocs, bas, haut, rayon };
  }

  function monter(boite) {
    const toile = boite.querySelector('canvas'), ctx = toile.getContext('2d'), { blocs, bas, haut, rayon } = preparer(FIGURES[boite.dataset.figure]());
    const depart = Number(boite.dataset.angle ?? -.62), couche = document.createElement('canvas');
    let angle = depart, prise = null, demande = 0;
    couche.width = couche.height = 96;
    const g = couche.getContext('2d');
    g.fillStyle = 'rgb(15 13 12 / .2)';
    for (let i = 0; i < 150; i++) { const r = Math.sin(i * 12.9898) * 43758.5453, s = Math.sin(i * 78.233) * 12543.123; g.fillRect((r - Math.floor(r)) * 96, (s - Math.floor(s)) * 96, 1.2, 1.2); }

    function dessiner() {
      demande = 0;
      const l = boite.clientWidth, h = boite.clientHeight, dpr = Math.min(devicePixelRatio || 1, 2);
      if (!l || !h) return;
      toile.width = l * dpr; toile.height = h * dpr;
      ctx.scale(dpr, dpr);
      const c = Math.cos(angle), s = Math.sin(angle), ct = Math.cos(.48), st = Math.sin(.48);
      const e = Math.min(l / (rayon * 2.02), h / ((haut - bas) * ct + rayon * 1.9 * st)), cx = l / 2, cy = h / 2 + ((haut + bas) / 2) * ct * e;
      const X = (x, z) => cx + (x * c - z * s) * e, Y = (x, y, z) => cy + ((x * s + z * c) * st - y * ct) * e;
      const vues = FACES.map(({ n: [x, y, z] }) => (x * s + z * c) * ct + y * st > .001);
      const pixels = new Map(Object.entries(TEINTES).map(([nom, t]) => [nom, FACES.map((f) => nuance(t, f.k))]));
      const ordre = blocs.map((b) => [(b.x * s + b.z * c) * ct + b.y * st, b]).sort((a, b) => a[0] - b[0]);
      ctx.lineJoin = 'round';
      for (const [, b] of ordre) for (const [i, ...bords] of b.faces) {
        if (!vues[i]) continue;
        const { o, u, v } = FACES[i], p = [];
        for (const [q, w] of [[0, 0], [1, 0], [1, 1], [0, 1]]) { const x = b.x + o[0] + u[0] * q + v[0] * w, y = b.y + o[1] + u[1] * q + v[1] * w, z = b.z + o[2] + u[2] * q + v[2] * w; p.push(X(x, z), Y(x, y, z)); }
        const teinte = pixels.get(b.c)[i];
        ctx.fillStyle = ctx.strokeStyle = teinte;
        ctx.lineWidth = .7;
        ctx.beginPath(); ctx.moveTo(p[0], p[1]); ctx.lineTo(p[2], p[3]); ctx.lineTo(p[4], p[5]); ctx.lineTo(p[6], p[7]); ctx.closePath(); ctx.fill(); ctx.stroke();
        if (bords.some(Boolean)) {
          ctx.strokeStyle = '#171614'; ctx.lineWidth = 1;
          ctx.beginPath();
          bords.forEach((t, k) => { if (t) { const m = (k * 2 + 2) % 8; ctx.moveTo(p[k * 2], p[k * 2 + 1]); ctx.lineTo(p[m], p[m + 1]); } });
          ctx.stroke();
        }
      }
      ctx.globalCompositeOperation = 'source-atop';
      ctx.fillStyle = ctx.createPattern(couche, 'repeat');
      ctx.fillRect(0, 0, l, h);
      ctx.globalCompositeOperation = 'source-over';
    }
    const planifier = () => { demande ||= requestAnimationFrame(dessiner); };
    new ResizeObserver(planifier).observe(boite);
    toile.addEventListener('pointerdown', (e) => { prise = { x: e.clientX, angle }; toile.setPointerCapture(e.pointerId); });
    toile.addEventListener('pointermove', (e) => { if (prise) { angle = prise.angle - (e.clientX - prise.x) * .009; planifier(); } });
    for (const t of ['pointerup', 'pointercancel', 'lostpointercapture']) toile.addEventListener(t, () => { prise = null; });
    const zone = boite.closest('section, header, .hero') ?? document;
    for (const b of zone.querySelectorAll('[data-tour]')) b.addEventListener('click', () => { angle += Number(b.dataset.tour) * .35; planifier(); });
    zone.querySelector('[data-recentrer]')?.addEventListener('click', () => { angle = depart; planifier(); });
  }
  document.querySelectorAll('[data-figure]').forEach(monter);
})();
