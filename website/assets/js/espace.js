// Valeurs lues dans les données de Northstar Redux 0.6.6 (planet et planet_dimension).
(() => {
  const ASTRES = {
    lune: { nom: 'La Lune', texte: 'La première étape. Assez proche pour se passer de navigateur interplanétaire, et sans atmosphère à traverser à l’arrivée.', g: 1.6, temp: '−183 °C', air: 'Aucune', diam: 3474.8, an: null, nav: false },
    mars: { nom: 'Mars', texte: 'Froide et presque sans air, mais c’est la planète la plus abordable. Des tempêtes s’y lèvent par mauvais temps.', g: 3.71, temp: '−100 °C', air: '610 Pa', diam: 6779, an: 687, nav: true },
    venus: { nom: 'Vénus', texte: 'Une fournaise sous une atmosphère écrasante. Prévois une grosse protection thermique avant d’y descendre.', g: 8.87, temp: '464 °C', air: '92 bars', diam: 12104, an: 225, nav: true },
    mercure: { nom: 'Mercure', texte: 'Aucun air et un écart brutal entre le jour et la nuit : l’heure d’arrivée compte autant que l’équipement.', g: 3.7, temp: 'De −200 à 434 °C', air: 'Aucune', diam: 4879.4, an: 88, nav: true },
  };
  const fiche = document.querySelector('#astre'), boutons = document.querySelectorAll('.astre[data-astre]');
  const fr = (n) => n.toLocaleString('fr-FR', { maximumFractionDigits: 2 });
  function choisir(cle) {
    const a = ASTRES[cle];
    for (const b of boutons) b.setAttribute('aria-pressed', String(b.dataset.astre === cle));
    fiche.querySelector('h2').textContent = a.nom;
    fiche.querySelector('p').textContent = a.texte;
    const lignes = [['Gravité', `${fr(a.g)} m/s²`], ['Par rapport à la Terre', `${Math.round((a.g / 9.81) * 100)} %`], ['Température', a.temp], ['Atmosphère', a.air], ['Diamètre', `${Math.round(a.diam).toLocaleString('fr-FR')} km`], ...(a.an ? [['Année', `${a.an} jours`]] : []), ['Navigateur interplanétaire', a.nav ? 'Obligatoire' : 'Pas nécessaire']];
    fiche.querySelector('dl').replaceChildren(...lignes.map(([t, v]) => {
      const d = document.createElement('div'), dt = document.createElement('dt'), dd = document.createElement('dd');
      dt.textContent = t; dd.textContent = v; d.append(dt, dd);
      return d;
    }));
  }
  for (const b of boutons) b.addEventListener('click', () => { choisir(b.dataset.astre); history.replaceState(null, '', `#${b.dataset.astre}`); });
  choisir(location.hash.slice(1) in ASTRES ? location.hash.slice(1) : 'lune');
})();
