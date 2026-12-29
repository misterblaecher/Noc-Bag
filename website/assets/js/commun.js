// Menu, adresse du serveur, état en direct et liens Discord.
(() => {
  const menu = document.querySelector('.menu'), nav = document.querySelector('.barre nav');
  menu.addEventListener('click', () => menu.setAttribute('aria-expanded', String(nav.classList.toggle('ouvert'))));

  const { adresse, discord } = window.NOCBAG;
  for (const e of document.querySelectorAll('[data-discord]')) {
    if (discord) { e.hidden = false; const a = e.matches('a') ? e : e.querySelector('a'); if (a) a.href = discord; }
  }
  for (const e of document.querySelectorAll('[data-sans-discord]')) e.hidden = Boolean(discord);

  for (const e of document.querySelectorAll('[data-adresse]')) {
    const texte = e.querySelector('strong'), bouton = e.querySelector('button');
    if (!adresse) { texte.textContent = 'Adresse bientôt disponible'; continue; }
    texte.textContent = adresse;
    bouton.hidden = false;
    bouton.addEventListener('click', async () => {
      try { await navigator.clipboard.writeText(adresse); bouton.textContent = 'Copiée'; }
      catch { getSelection().selectAllChildren(texte); bouton.textContent = 'Sélectionnée'; }
      setTimeout(() => { bouton.textContent = 'Copier'; }, 2200);
    });
  }

  const compte = document.querySelector('[data-nb-mods]');
  if (compte) fetch('assets/data/mods.json').then((r) => r.json()).then((d) => { compte.textContent = d.mods.length; }).catch(() => {});

  const etat = document.querySelector('[data-etat]');
  if (!etat) return;
  const voyant = etat.querySelector('.voyant'), message = etat.querySelector('[role="status"]');
  const dire = (t, c = '') => { message.textContent = t; voyant.className = `voyant ${c}`; };
  if (!adresse) return dire('Le serveur n’est pas encore ouvert.');
  const relever = async () => {
    if (document.hidden) return;
    try {
      const r = await fetch(`https://api.mcsrvstat.us/3/${encodeURIComponent(adresse)}`, { signal: AbortSignal.timeout(9000) });
      const s = await r.json();
      if (!s.online) return dire('Serveur hors ligne pour le moment.', 'rouge');
      const n = s.players?.online ?? 0;
      dire(n ? `En ligne, ${n} joueur${n > 1 ? 's' : ''} sur ${s.players.max}` : 'En ligne, personne pour l’instant.', 'vert');
    } catch { dire('État du serveur indisponible. Essaie directement en jeu.'); }
  };
  relever();
  setInterval(relever, 120000);
})();
