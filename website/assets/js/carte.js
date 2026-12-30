(async () => {
  const $ = (s) => document.querySelector(s);
  const toile = $('canvas'), ctx = toile.getContext('2d'), salle = $('.salle'), releve = $('.releve');
  const lire = async (u) => { try { const r = await fetch(u, { cache: 'no-cache' }); return r.ok ? await r.json() : null; } catch { return null; } };
  const [index, lieux] = await Promise.all([lire('carte/index.json'), lire('carte/lieux.json')]);
  const COTE = index?.cote ?? 512, dims = index?.dimensions ?? [];
  let dim = dims[0] ?? null, vue = { x: 0, z: 0, e: 1 }, demande = 0;
  const images = new Map();

  const ici = () => (lieux ?? []).filter((l) => (l.dimension ?? 'minecraft:overworld') === (dim?.id ?? 'minecraft:overworld'));
  const dessiner = () => { demande ||= requestAnimationFrame(() => { demande = 0; peindre(); }); };

  function tuile(n, x, z) {
    const u = `carte/${dim.dossier}/${n}/${x}_${z}.png?v=${Date.parse(index.rendu)}`;
    let i = images.get(u);
    if (!i) { i = new Image(); i.onload = dessiner; i.src = u; images.set(u, i); }
    return i.complete && i.naturalWidth ? i : null;
  }

  function peindre() {
    const r = devicePixelRatio || 1, l = toile.clientWidth, h = toile.clientHeight;
    if (toile.width !== Math.round(l * r) || toile.height !== Math.round(h * r)) { toile.width = Math.round(l * r); toile.height = Math.round(h * r); }
    ctx.setTransform(r, 0, 0, r, 0, 0);
    ctx.fillStyle = '#100f0e';
    ctx.fillRect(0, 0, l, h);
    const X = (x) => l / 2 + (x - vue.x) * vue.e, Z = (z) => h / 2 + (z - vue.z) * vue.e;
    // Quadrillage : pas adapté au zoom, en puissances de deux de chunks.
    let pas = 16;
    while (pas * vue.e < 70) pas *= 2;
    ctx.lineWidth = 1;
    ctx.strokeStyle = 'rgb(241 231 210 / .16)';
    ctx.beginPath();
    for (let x = Math.ceil((vue.x - l / 2 / vue.e) / pas) * pas; X(x) < l; x += pas) { ctx.moveTo(Math.round(X(x)) + .5, 0); ctx.lineTo(Math.round(X(x)) + .5, h); }
    for (let z = Math.ceil((vue.z - h / 2 / vue.e) / pas) * pas; Z(z) < h; z += pas) { ctx.moveTo(0, Math.round(Z(z)) + .5); ctx.lineTo(l, Math.round(Z(z)) + .5); }
    ctx.stroke();
    if (dim) {
      const n = Math.max(0, Math.min(dim.niveaux.length - 1, Math.floor(Math.log2(1 / (vue.e * r)) + .001)));
      const t = COTE * 2 ** n, w = t * vue.e;
      ctx.imageSmoothingEnabled = vue.e * r * 2 ** n < 1;
      dim.presentes ??= dim.niveaux.map((x) => new Set(x));
      for (let x = Math.floor((vue.x - l / 2 / vue.e) / t); X(x * t) < l; x++) for (let z = Math.floor((vue.z - h / 2 / vue.e) / t); Z(z * t) < h; z++) {
        if (!dim.presentes[n].has(`${x},${z}`)) continue;
        const i = tuile(n, x, z), gx = Math.round(X(x * t)), gz = Math.round(Z(z * t));
        if (i) ctx.drawImage(i, gx, gz, Math.round(gx + w) - gx, Math.round(gz + w) - gz);
      }
    }
    ctx.strokeStyle = '#f1e7d2';
    ctx.lineWidth = 2;
    if (dim) ctx.strokeRect(X(dim.bornes[0]), Z(dim.bornes[1]), (dim.bornes[2] - dim.bornes[0]) * vue.e, (dim.bornes[3] - dim.bornes[1]) * vue.e);
    ctx.beginPath();
    const ox = X(0), oz = Z(0);
    ctx.moveTo(ox - 11, oz); ctx.lineTo(ox + 11, oz); ctx.moveTo(ox, oz - 11); ctx.lineTo(ox, oz + 11);
    ctx.stroke();
    ctx.font = '800 14px Archivo, Arial, sans-serif';
    ctx.textBaseline = 'middle';
    for (const p of ici()) {
      const x = X(p.x), z = Z(p.z);
      if (x < -200 || z < -40 || x > l + 40 || z > h + 40) continue;
      ctx.beginPath(); ctx.rect(x - 7, z - 7, 14, 14); ctx.fillStyle = p.couleur ?? '#cf171b'; ctx.fill(); ctx.strokeStyle = '#171614'; ctx.lineWidth = 3; ctx.stroke();
      const w = ctx.measureText(p.nom).width;
      ctx.fillStyle = '#171614'; ctx.beginPath(); ctx.rect(x + 12, z - 13, w + 16, 26); ctx.fill();
      ctx.fillStyle = '#f1e7d2'; ctx.fillText(p.nom, x + 21, z + 1);
    }
  }

  const borner = (e) => Math.min(8, Math.max(1 / 64, e));
  function zoomer(k, cx = toile.clientWidth / 2, cz = toile.clientHeight / 2) {
    const e = borner(vue.e * k), dx = cx - toile.clientWidth / 2, dz = cz - toile.clientHeight / 2;
    vue = { x: vue.x + dx / vue.e - dx / e, z: vue.z + dz / vue.e - dz / e, e };
    dessiner(); noter();
  }
  function cadrer() {
    if (!dim) { vue = { x: 0, z: 0, e: 1 }; } else {
      const [a, b, c, d] = dim.bornes;
      vue = { x: (a + c) / 2, z: (b + d) / 2, e: borner(Math.min(toile.clientWidth / (c - a), toile.clientHeight / (d - b)) * .92) };
    }
    dessiner(); noter();
  }
  let minuteur;
  const noter = () => { clearTimeout(minuteur); minuteur = setTimeout(() => history.replaceState(null, '', `#${dim?.id ?? 'minecraft:overworld'}/${Math.round(vue.x)}/${Math.round(vue.z)}/${+vue.e.toFixed(4)}`), 250); };
  const relever = (x, z) => { releve.textContent = `X ${Math.floor(x)}   Z ${Math.floor(z)}`; };

  const doigts = new Map();
  let ecart = 0;
  toile.addEventListener('pointerdown', (e) => { toile.setPointerCapture(e.pointerId); doigts.set(e.pointerId, e); ecart = 0; });
  const lacher = (e) => { doigts.delete(e.pointerId); ecart = 0; };
  toile.addEventListener('pointerup', lacher);
  toile.addEventListener('pointercancel', lacher);
  toile.addEventListener('pointermove', (e) => {
    const b = toile.getBoundingClientRect();
    relever(vue.x + (e.clientX - b.left - b.width / 2) / vue.e, vue.z + (e.clientY - b.top - b.height / 2) / vue.e);
    const av = doigts.get(e.pointerId);
    if (!av) return;
    const n = doigts.size;
    vue.x -= (e.clientX - av.clientX) / vue.e / n; vue.z -= (e.clientY - av.clientY) / vue.e / n;
    doigts.set(e.pointerId, e);
    if (n === 2) {
      const [p, q] = [...doigts.values()], d = Math.hypot(p.clientX - q.clientX, p.clientY - q.clientY);
      if (ecart) zoomer(d / ecart, (p.clientX + q.clientX) / 2 - b.left, (p.clientY + q.clientY) / 2 - b.top);
      ecart = d;
    }
    dessiner(); noter();
  });
  toile.addEventListener('wheel', (e) => { e.preventDefault(); const b = toile.getBoundingClientRect(); zoomer(Math.exp(-e.deltaY * (e.deltaMode ? .05 : .0016)), e.clientX - b.left, e.clientY - b.top); }, { passive: false });
  toile.addEventListener('keydown', (e) => {
    const p = 90 / vue.e, d = { ArrowLeft: [-p, 0], ArrowRight: [p, 0], ArrowUp: [0, -p], ArrowDown: [0, p] }[e.key];
    if (d) { vue.x += d[0]; vue.z += d[1]; relever(vue.x, vue.z); dessiner(); noter(); } else if (e.key === '+' || e.key === '=') zoomer(1.5); else if (e.key === '-') zoomer(1 / 1.5); else return;
    e.preventDefault();
  });
  $('#plus').addEventListener('click', () => zoomer(1.6));
  $('#moins').addEventListener('click', () => zoomer(1 / 1.6));
  $('#tout').addEventListener('click', cadrer);

  function lister() {
    const l = ici();
    $('#lieux').hidden = !l.length;
    $('#lieux ul').replaceChildren(...l.map((p) => {
      const li = document.createElement('li'), b = document.createElement('button'), s = document.createElement('span');
      b.type = 'button'; b.append(p.nom); s.textContent = `${p.x}, ${p.z}`; b.append(s);
      b.addEventListener('click', () => { vue = { x: p.x, z: p.z, e: Math.max(vue.e, 2) }; relever(p.x, p.z); dessiner(); noter(); });
      li.append(b);
      return li;
    }));
    $('.tiroir').hidden = dims.length < 2 && !l.length;
  }
  const choix = $('#dimension');
  choix.replaceChildren(...dims.map((d) => new Option(d.nom, d.id)));
  $('#choix').hidden = dims.length < 2;
  choix.addEventListener('change', () => { dim = dims.find((d) => d.id === choix.value); lister(); cadrer(); });

  $('.vide').hidden = Boolean(dim);
  if (dim) $('#date').textContent = `Relevé du ${new Date(index.rendu).toLocaleDateString('fr-FR', { day: 'numeric', month: 'long', year: 'numeric' })}`;
  const m = decodeURIComponent(location.hash).match(/^#(.+)\/(-?\d+)\/(-?\d+)\/([\d.]+)$/);
  const visee = m && dims.find((d) => d.id === m[1]);
  if (visee) { dim = visee; choix.value = dim.id; }
  lister();
  if (visee && +m[4]) { vue = { x: +m[2], z: +m[3], e: borner(+m[4]) }; dessiner(); } else cadrer();
  relever(vue.x, vue.z);
  new ResizeObserver(dessiner).observe(salle);
  document.fonts.ready.then(dessiner);
})();
