(async () => {
  const $ = (s) => document.querySelector(s);
  const el = (t, props = {}, ...enfants) => { const e = Object.assign(document.createElement(t), props); e.append(...enfants); return e; };
  const { categories, mods } = await (await fetch('assets/data/mods.json')).json();
  let blocs = {};
  const chargeBlocs = fetch('assets/data/blocs.json').then((r) => r.json()).then((b) => { blocs = b; });

  const cles = Object.keys(categories).filter((c) => mods.some((m) => m.cat === c));
  const plat = (s) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
  const nombre = (n) => n.toLocaleString('fr-FR');
  // Référence stable : trois lettres de la catégorie, puis le rang alphabétique.
  for (const c of cles) mods.filter((m) => m.cat === c).sort((a, b) => a.nom.localeCompare(b.nom, 'fr')).forEach((m, i) => { m.ref = `${plat(categories[c]).slice(0, 3).toUpperCase()}-${String(i + 1).padStart(2, '0')}`; });
  const parId = new Map(mods.map((m) => [m.id, m]));
  const COTES = { tous: 'Serveur et joueurs', serveur: 'Serveur seulement', client: 'Joueurs seulement' };

  const params = new URLSearchParams(location.search);
  let cat = cles.includes(params.get('cat')) ? params.get('cat') : null;
  const champ = $('#q'), tri = $('#tri'), liste = $('.registre'), fiche = $('.fiche'), bilan = $('#bilan');

  const lampes = new Map();
  cles.forEach((c, i) => {
    const l = el('span', { className: 'lampes', ariaHidden: 'true' });
    for (const m of mods.filter((x) => x.cat === c)) { const o = el('i'); lampes.set(m.id, o); l.append(o); }
    const b = el('button', { type: 'button', className: `module c${i % 5}` }, l, categories[c]);
    b.dataset.cat = c;
    b.addEventListener('click', () => { cat = cat === c ? null : c; afficher(); });
    $('.pupitre').append(el('li', {}, b));
  });

  function chercher() {
    const mots = plat(champ.value.trim()).split(/\s+/).filter(Boolean);
    const r = [];
    for (const m of mods) {
      const base = plat(`${m.nom} ${m.id} ${m.role} ${m.ref} ${categories[m.cat]} ${m.modules.join(' ')}`);
      if (mots.every((x) => base.includes(x))) { r.push({ m }); continue; }
      const via = blocs[m.id]?.find((b) => { const p = plat(b); return mots.every((x) => p.includes(x)); });
      if (via) r.push({ m, via });
    }
    return r;
  }

  function afficher() {
    const trouves = chercher(), ids = new Set(trouves.map((x) => x.m.id));
    for (const [id, o] of lampes) o.classList.toggle('off', !ids.has(id));
    for (const b of document.querySelectorAll('.module')) b.setAttribute('aria-pressed', String(b.dataset.cat === cat));
    const vus = trouves.filter((x) => !cat || x.m.cat === cat);
    const ordre = { nom: (a, b) => a.m.nom.localeCompare(b.m.nom, 'fr'), blocs: (a, b) => b.m.blocs - a.m.blocs, recettes: (a, b) => b.m.recettes - a.m.recettes }[tri.value];
    vus.sort((a, b) => Boolean(a.via) - Boolean(b.via) || ordre(a, b));
    liste.replaceChildren(...vus.map(({ m, via }) => {
      const a = el('a', { href: `#${m.id}` }, el('span', { className: 'ref', textContent: m.ref }), el('b', { textContent: m.nom }));
      const n = tri.value === 'recettes' ? m.recettes : m.blocs;
      if (n) a.append(el('span', { className: 'nb', textContent: `${nombre(n)} ${tri.value === 'recettes' ? 'recette' : 'bloc'}${n > 1 ? 's' : ''}` }));
      if (via) a.append(el('small', { textContent: `Contient « ${via} »` }));
      return el('li', {}, a);
    }));
    bilan.textContent = vus.length ? `${vus.length} mod${vus.length > 1 ? 's' : ''}${cat ? ` en ${categories[cat].toLowerCase()}` : ''}` : 'Aucun mod ne correspond. Essaie un autre mot, ou retire le filtre de catégorie.';
    marquer();
  }

  function marquer() {
    for (const a of liste.querySelectorAll('a')) a.toggleAttribute('aria-current', a.hash.slice(1) === courant?.id);
  }

  let courant;
  function ouvrir(defiler) {
    const m = parId.get(decodeURIComponent(location.hash.slice(1))) ?? parId.get('create') ?? mods[0];
    courant = m;
    const sert = mods.filter((x) => x.deps.includes(m.id));
    const puces = (l, vide) => el('ul', {}, ...(l.length ? l.map((x) => el('li', {}, el('a', { href: `#${x.id}`, textContent: x.nom }))) : [el('li', {}, el('span', { textContent: vide }))]));
    const mesure = (t, v) => el('div', {}, el('dt', { textContent: t }), el('dd', { textContent: v }));
    const dl = el('dl', { className: 'mesures' }, mesure('Version', m.version));
    if (m.blocs) dl.append(mesure('Blocs', nombre(m.blocs)));
    if (m.recettes) dl.append(mesure('Recettes', nombre(m.recettes)));
    if (m.demos) dl.append(mesure('Démonstrations en jeu', nombre(m.demos)));
    dl.append(mesure('Poids', `${(m.poids / 1048576).toLocaleString('fr-FR', { maximumFractionDigits: m.poids > 1e7 ? 0 : 1 })} Mo`), mesure('Installé chez', COTES[m.cote]), mesure('Licence', /LICENSE/.test(m.licence) ? 'Voir le fichier du mod' : m.licence || 'Non précisée'));
    fiche.replaceChildren(
      el('p', { className: 'ref', textContent: `${m.ref}, ${categories[m.cat].toLowerCase()}` }),
      el('h2', { textContent: m.nom, tabIndex: -1 }),
      el('p', { textContent: m.role }),
      ...(m.essai ? [el('p', { className: 'essai' }, el('b', { textContent: 'À essayer : ' }), m.essai)] : []),
      dl,
      el('section', { className: 'circuit', ariaLabel: 'Dépendances' },
        el('div', {}, el('h3', { textContent: 'A besoin de' }), puces(m.deps.map((d) => parId.get(d)).filter(Boolean), 'Rien, il fonctionne seul.')),
        el('div', { className: 'tuyau' }), el('div', { className: 'noeud', textContent: m.nom }), el('div', { className: 'tuyau' }),
        el('div', {}, el('h3', { textContent: 'Utilisé par' }), puces(sert, 'Aucun autre mod du serveur.'))),
      ...(m.modules.length ? [el('p', { textContent: `Regroupe ${new Intl.ListFormat('fr').format(m.modules)}.` })] : []),
    );
    const poser = () => {
      const noms = blocs[m.id];
      if (!noms || courant !== m || fiche.querySelector('details')) return;
      const q = plat(champ.value.trim());
      fiche.append(el('details', {}, el('summary', { textContent: `Blocs et objets (${nombre(noms.length)})` }),
        el('ul', { className: 'nomenclature' }, ...noms.map((n) => el('li', {}, q && plat(n).includes(q) ? el('mark', { textContent: n }) : n)))));
    };
    poser();
    chargeBlocs.then(poser);
    fiche.scrollTop = 0;
    marquer();
    if (defiler) {
      fiche.querySelector('h2').focus({ preventScroll: true });
      if (matchMedia('(width < 60rem)').matches) fiche.scrollIntoView({ block: 'start' });
    }
  }

  let attente;
  champ.addEventListener('input', () => { clearTimeout(attente); attente = setTimeout(afficher, 90); });
  tri.addEventListener('change', afficher);
  addEventListener('hashchange', () => ouvrir(true));
  ouvrir(false);
  afficher();
  chargeBlocs.then(() => champ.value && afficher());
})();
