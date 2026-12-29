// Ouvre la page sur le bon profil depuis un lien, par exemple installation.html#ultra.
(() => {
  const viser = () => { const r = document.getElementById(location.hash.slice(1)); if (r?.type === 'radio') r.checked = true; };
  viser();
  addEventListener('hashchange', viser);
  document.querySelector('.choix').addEventListener('change', (e) => history.replaceState(null, '', `#${e.target.id}`));
})();
