# Site web de Noc-Bag

Site statique, sans framework ni étape de compilation. Direction artistique brutaliste : rouge, crème, noir, et des illustrations en blocs que l'on fait tourner (`assets/js/blocs3d.js`).

## Au quotidien (Windows)

| Je veux… | Je fais |
|---|---|
| Voir le site avant de le publier | Double-clic sur `Apercu.bat` |
| Publier l'adresse du serveur ou le lien Discord | Modifier `assets/js/config.js` |
| Mettre la carte du site à jour | `/carte` en jeu ou `carte` dans la console du serveur (sinon `Mettre-a-jour-carte.bat`) |
| Actualiser l'encyclopédie après un changement de mods | Double-clic sur `Mettre-a-jour-mods.bat` |
| Mettre le site en ligne | Commit puis Push dans GitHub Desktop |

Les fichiers `.bat` ont besoin de [Node.js](https://nodejs.org) (version LTS, 20 ou plus).

## Ajouter des bases sur la carte

Modifier `carte/lieux.json`. `couleur` et `dimension` sont facultatifs.

```json
[
  { "nom": "Gare centrale", "x": 120, "z": -340 },
  { "nom": "Base lunaire", "x": 0, "z": 64, "dimension": "northstar:moon", "couleur": "#e9b949" }
]
```

Le site est public : toute personne qui l'ouvre voit ces coordonnées.

## Outils

- `outils/config.json` : chemins du serveur et des sauvegardes, dimensions à dessiner.
- `outils/carte.mjs` : dessine un carré centré sur le point d'apparition, dont le bord passe par le point le plus éloigné atteint par un joueur, puis l'envoie sur la branche `carte` (un seul commit, remplacé à chaque fois). La branche relance la publication du site.
- `outils/mod-carte` : code source du mod serveur `nocbag-carte`, qui ajoute `/carte` et `/carte remplir`. Ses réglages sont dans `config/nocbag-carte.properties` sur le serveur.
- `outils/mods.mjs` : lit les `.jar` du serveur (versions, blocs, recettes, dépendances) et la couleur des blocs pour la carte.
- `outils/fiches.json` : textes français de l'encyclopédie. L'outil signale les mods qui n'ont pas encore de description.

## Services externes

L'état du serveur vient de `api.mcsrvstat.us`, interrogé par le navigateur du visiteur dès qu'une adresse est renseignée. Rien d'autre n'est chargé depuis l'extérieur. Polices Archivo et JetBrains Mono sous licence OFL (`assets/fonts/LICENCES.txt`).
