// Ouvre la page sur le bon profil depuis un lien, par exemple installation.html#ultra.
(() => {
  const viser = () => { const r = document.getElementById(location.hash.slice(1)); if (r?.type === 'radio') r.checked = true; };
  viser();
  addEventListener('hashchange', viser);
  document.querySelector('.choix').addEventListener('change', (e) => history.replaceState(null, '', `#${e.target.id}`));
})();

const empreinte = document.querySelector('[data-empreinte]');
const bouton = empreinte.querySelector('button');
bouton.hidden = false;
bouton.addEventListener('click', async () => {
  try {
    await navigator.clipboard.writeText(empreinte.querySelector('strong').textContent);
    bouton.textContent = 'Copiée';
  } catch {
    bouton.textContent = 'Ctrl+C';
    const selection = window.getSelection();
    selection.selectAllChildren(empreinte.querySelector('strong'));
  }
  setTimeout(() => { bouton.textContent = 'Copier'; }, 2200);
});
