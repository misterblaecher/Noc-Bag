// Interface du launcher. Aucun texte reçu n'est inséré comme du HTML.
(() => {
  const { core: { invoke }, event: { listen }, window: { getCurrentWindow } } = window.__TAURI__;
  const $ = (s) => document.querySelector(s), tous = (s) => document.querySelectorAll(s);
  const el = (t, props = {}, ...enfants) => { const e = Object.assign(document.createElement(t), props); e.append(...enfants); return e; };
  const fr = (t) => String(t).replace(/ ([:?!;»])/g, '\u00a0$1').replace(/(\d) (Go|Mo|chunks)/g, '$1\u00a0$2');
  const BLOCS = 32, ACTIONS = { installer: 'Installer', mettreAJour: 'Mettre à jour', jouer: 'Jouer' };
  const AIDES = { minecraft: 'Ouvrir minecraft.net', officiel: 'Ouvrir le launcher Minecraft', journaux: 'Ouvrir les journaux' };
  const REGLAGES = { renderDistance: 'distance d’affichage', simulationDistance: 'distance de simulation', renderClouds: 'nuages', graphicsMode: 'graphismes', particles: 'particules' };
  let vue, travail = false, derniere = null, aJour = false;

  /* Écrans */
  function aller(id) {
    for (const s of tous('main > section')) s.hidden = s.id !== id;
    for (const b of tous('.barre nav button')) b.toggleAttribute('aria-current', b.dataset.ecran === id) && b.setAttribute('aria-current', 'page');
    $(`#t-${id}`).focus({ preventScroll: true });
  }
  for (const b of tous('[data-ecran]')) b.addEventListener('click', () => aller(b.dataset.ecran));
  for (const b of tous('[data-fenetre]')) b.addEventListener('click', () => getCurrentWindow()[b.dataset.fenetre]());
  for (const b of tous('[data-ouvrir]')) b.addEventListener('click', () => ouvrir(b.dataset.ouvrir));
  const ouvrir = (cible) => invoke('ouvrir', { cible }).catch((e) => panne(e, () => ouvrir(cible)));

  /* Affichage de l'état */
  function peindre(v) {
    vue = v;
    const p = v.config.profils.find((x) => x.id === v.profil);
    $('#edition').textContent = `Minecraft ${v.config.versions.minecraft} / NeoForge`;
    $('#profil-actif').textContent = p.nom;
    $('#action-texte').textContent = ACTIONS[v.situation];
    $('[data-ouvrir="discord"]').hidden = !v.config.discord;
    if (!travail) window.NOCBAG_FUSEE(v.situation === 'installer' ? 0 : 1);

    $('#pc').textContent = `Ton PC a ${v.memoirePc} Go de mémoire. Le conseil vient de là : le launcher ne connaît pas ta carte graphique.`;
    const cartes = v.config.profils.map((x) => {
      const o = x.options, etiquettes = [`${o.renderDistance} chunks`, `Simulation ${o.simulationDistance}`, `${x.memoire} Go RAM`].map((t) => el('li', { textContent: t }));
      if (x.id === v.conseil) etiquettes.unshift(el('li', { className: 'conseil', textContent: 'Conseillé pour ce PC' }));
      const radio = el('input', { type: 'radio', name: 'profil', value: x.id, checked: x.id === v.profil });
      radio.addEventListener('change', () => modifier('choisir_profil', { id: x.id }));
      return el('label', { className: 'carte' }, el('span', { className: 'haut mono' }, el('span', { textContent: x.usage }), radio), el('span', { className: 'nom', textContent: `${x.nom}.` }), el('p', { textContent: x.texte }), el('ul', { className: 'etiquettes' }, ...etiquettes));
    });
    const focus = document.activeElement?.name === 'profil';
    $('#cartes').replaceChildren(...cartes);
    if (focus) $('#cartes :checked').focus();
    const lourd = v.memoire + 4 > v.memoirePc ? `${v.memoire} Go pour le jeu, c’est beaucoup pour ce PC : Windows a besoin d’environ 4 Go.` : '';
    $('#profil-note').textContent = fr([p.note, lourd].filter(Boolean).join(' '));

    const max = Math.max(2, Math.min(32, v.memoirePc - 2));
    Object.assign($('#memoire'), { max, value: v.memoire });
    $('#memoire-valeur').textContent = `${v.memoire} Go`;
    $('#moins').disabled = v.memoire <= 2; $('#plus').disabled = v.memoire >= max;
    $('#memoire-conseil').disabled = !v.memoireALaMain;
    $('#memoire-texte').textContent = lourd || (v.memoireALaMain ? `Réglée à la main. Le profil ${p.nom} conseille ${p.memoire} Go.` : `Suit le profil ${p.nom}.`);
    $('#dossier').textContent = v.dossier;
    $('#version').replaceChildren(`Launcher ${v.version}. `, ...(v.nouvelleVersion ? [lien(`La version ${v.config.launcher.version} est disponible`, 'version')] : []));

    const date = (d) => { const j = new Date(`${d}T12:00:00`); return isNaN(j) ? d : j.toLocaleDateString('fr-FR', { day: 'numeric', month: 'long', year: 'numeric' }); };
    const vide = (t) => [el('li', {}, el('p', { className: 'vide', textContent: t }))];
    $('#actualites').replaceChildren(...(v.config.actualites.length ? v.config.actualites.map((a) => el('li', {}, el('span', { className: 'mono', textContent: date(a.date) }), el('b', { textContent: fr(a.titre) }), el('p', { textContent: fr(a.texte) }))) : vide('Pas encore d’actualité.')));
    $('#changements').replaceChildren(...(v.config.mods.length ? v.config.mods.map((m) => el('li', {}, el('span', { className: 'mono', textContent: date(m.date) }), ...[['Ajouté', m.ajoutes], ['Mis à jour', m.modifies], ['Retiré', m.retires]].filter(([, l]) => l.length).map(([t, l]) => el('p', {}, el('strong', { textContent: `${t} : ` }), l.join(', '))))) : vide('Aucun changement de mods publié.')));
    $('#fraicheur').textContent = aJour ? 'Informations lues sur le site à l’instant.' : v.connue ? 'Site injoignable. Voici la dernière version reçue.' : 'Site injoignable. Les actualités arriveront avec Internet.';

    const choisis = new Set(p.aVerifier.filter((t) => / coché$/.test(t)));
    $('#groupes').replaceChildren(...p.aVerifier.map((t) => el('li', { textContent: t, className: choisis.has(t) ? 'oui' : '' })));
  }
  const lien = (texte, cible) => { const b = el('button', { type: 'button', className: 'souligne', textContent: texte }); b.addEventListener('click', () => ouvrir(cible)); return b; };

  async function modifier(commande, args = {}) {
    try { peindre(await invoke(commande, args)); return true; }
    catch (e) { peindre(vue); aller('jouer'); panne(e, () => modifier(commande, args)); return false; }
  }

  /* Serveur */
  async function relever() {
    if (document.hidden) return;
    const dire = (t, c, n = '—') => { $('#serveur').textContent = t; $('#voyant').className = `voyant ${c}`; $('#joueurs').textContent = n; };
    if (!vue.connue) return dire('État inconnu, pas d’Internet', '');
    const s = await invoke('etat_serveur');
    if (s.etat === 'ferme') dire('Le serveur n’est pas encore ouvert', '');
    else if (s.etat === 'horsLigne') dire('Hors ligne pour le moment', 'rouge');
    else dire('En ligne', 'vert', `${s.joueurs} sur ${s.max}`);
  }

  /* Bouton principal */
  $('#blocs').append(...Array.from({ length: BLOCS }, () => el('i')));
  function avancer({ numero, total, etape, valeur }) {
    const n = valeur >= 1 ? BLOCS : Math.floor(valeur * BLOCS);
    $('#etape').textContent = etape;
    $('#compte').textContent = `Étape ${numero} sur ${total}`;
    [...$('#blocs').children].forEach((b, i) => b.classList.toggle('plein', i < n));
    $('#blocs').setAttribute('aria-valuenow', Math.round(valeur * 100));
    window.NOCBAG_FUSEE(valeur);
  }
  listen('avancement', (e) => avancer(e.payload));

  function montrer(quoi) {
    for (const id of ['repos', 'travail', 'panne']) $(`#${id}`).hidden = id !== quoi;
  }
  function panne(e, refaire) {
    const x = e?.titre ? e : { titre: 'Imprévu.', quoi: 'Le launcher a rencontré un problème.', action: 'Réessaie. Si ça continue, envoie les journaux à un admin.', aide: 'journaux' };
    $('#panne-titre').textContent = x.titre; $('#panne-quoi').textContent = fr(x.quoi); $('#panne-action').textContent = fr(x.action);
    $('#panne-aide').hidden = !x.aide; $('#panne-aide').textContent = AIDES[x.aide] ?? ''; $('#panne-aide').onclick = () => ouvrir(x.aide);
    derniere = refaire;
    aller('jouer'); montrer('panne'); $('#reessayer').focus();
  }
  $('#reessayer').addEventListener('click', () => { montrer('repos'); derniere?.(); });
  $('#panne-fermer').addEventListener('click', () => { montrer('repos'); peindre(vue); $('#action').focus(); });

  function occuper(oui) {
    travail = oui;
    for (const b of tous('#cartes input, .reglages button:not([data-ouvrir]), #memoire, #action')) b.disabled = oui;
  }
  function garder(g) {
    const l = [...g.options.map((o) => REGLAGES[o] ?? o), ...(g.memoire ? [`mémoire (${g.memoire} Go)`] : []), ...(g.groupes ? ['groupes AutoModpack'] : [])];
    $('#note').hidden = !l.length;
    $('#note').textContent = l.length ? `Tu avais changé : ${l.join(', ')}. Le launcher n’y a pas touché.` : '';
  }

  async function lancer(complet = false) {
    if (travail) return;
    const premiere = vue.situation === 'installer', installe = complet || vue.situation !== 'jouer';
    aller('jouer'); $('#note').hidden = true;
    occuper(true);
    if (installe) { avancer({ numero: 1, total: 7, etape: 'Vérification du PC', valeur: 0 }); montrer('travail'); }
    else $('#action-texte').textContent = 'Ouverture…';
    try {
      const g = await invoke(installe ? 'installer' : 'jouer', installe ? { complet } : {});
      occuper(false); peindre(await invoke('vue')); montrer('repos'); garder(g); relever();
      if (complet) { $('#note').hidden = false; $('#note').textContent = `Tout est en ordre. ${$('#note').textContent}`; }
      if (premiere && !complet) $('#guide').showModal(); else $('#action').focus();
    } catch (e) {
      occuper(false); peindre(await invoke('vue')); panne(e, () => lancer(complet));
    }
  }
  $('#action').addEventListener('click', () => lancer());
  $('#guide-fermer').addEventListener('click', () => $('#guide').close());

  /* Réglages */
  const memoire = (go) => modifier('choisir_memoire', { go });
  $('#moins').addEventListener('click', () => memoire(vue.memoire - 1));
  $('#plus').addEventListener('click', () => memoire(vue.memoire + 1));
  $('#memoire').addEventListener('input', (e) => { $('#memoire-valeur').textContent = `${e.target.value} Go`; });
  $('#memoire').addEventListener('change', (e) => memoire(Number(e.target.value)));
  $('#memoire-conseil').addEventListener('click', () => memoire(null));
  $('#reparer').addEventListener('click', () => lancer(true));
  const avis = (t) => { $('#reglages-note').hidden = false; $('#reglages-note').textContent = t; };
  $('#changer-dossier').addEventListener('click', async () => {
    const avant = vue.dossier, installe = vue.situation !== 'installer';
    if (await modifier('choisir_dossier') && vue.dossier !== avant) avis(installe ? `Nouveau dossier choisi. Lance l’installation depuis Jouer. Tes anciens mondes restent dans ${avant}.` : 'Nouveau dossier choisi.');
  });
  $('#desinstaller').addEventListener('click', () => { $('#tout').checked = false; $('#confirmer').showModal(); $('#confirmer-non').focus(); });
  $('#confirmer-non').addEventListener('click', () => $('#confirmer').close());
  $('#confirmer-oui').addEventListener('click', async () => {
    $('#confirmer').close();
    const tout = $('#tout').checked, dossier = vue.dossier;
    occuper(true); avis('Désinstallation en cours…');
    try {
      const reste = await invoke('desinstaller', { tout });
      occuper(false); peindre(await invoke('vue'));
      avis(`C’est désinstallé.${reste ? ` Tes fichiers personnels sont restés dans ${dossier}.` : ''} Pour retirer aussi ce launcher, passe par les Applications de Windows.`);
    } catch (e) { occuper(false); $('#reglages-note').hidden = true; panne(e, () => $('#desinstaller').click()); }
  });

  /* Départ : d'abord ce qu'on sait déjà, puis le site */
  (async () => {
    peindre(await invoke('vue'));
    relever();
    const actualiser = async () => { if (travail) return; aJour = await invoke('rafraichir'); if (travail) return; peindre(await invoke('vue')); relever(); };
    await actualiser();
    setInterval(relever, 60000);
    setInterval(actualiser, 600000);
    addEventListener('online', actualiser);
    document.addEventListener('visibilitychange', relever);
  })();
})();
