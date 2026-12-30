# Launcher : guide de l'admin

## Changer l'adresse, le Discord, une version ou une actualité

Tout est dans `website/launcher.json`. Modifie, commit, push : les launchers le relisent à l'ouverture, puis toutes les dix minutes. Rien à republier.

L'adresse et le Discord sont aussi dans `website/assets/js/config.js`, pour le site. **Change les deux.**

| Champ | Rôle |
|---|---|
| `serveur.adresse` | `hôte:port`. Vide : « Le serveur n'est pas encore ouvert » |
| `serveur.empreinte` | Certificat du serveur, donné par `/automodpack host fingerprint` |
| `serveur.pack` | Identifiant du pack AutoModpack. Vide : le joueur coche ses groupes lui-même |
| `discord` | Lien `https://discord.gg/…`. Vide : bouton masqué |
| `versions.neoforge` | Version de NeoForge |
| `versions.neoforgeSha256` | Facultatif. Vide : l'empreinte est lue sur le dépôt officiel |
| `versions.automodpack` et `automodpackSha512` | À changer ensemble. L'empreinte est sur Modrinth, page de la version |
| `versions.espaceDisqueMo` | Place demandée avant une première installation |
| `profils` | Mémoire, réglages vidéo, groupes à cocher et textes de chaque profil |
| `launcher.version` | Dernière version du launcher. Plus haute que celle du joueur : un lien s'affiche dans Réglages |
| `actualites`, `mods` | Écran Journal, du plus récent au plus ancien, dates en `AAAA-MM-JJ` |

Un fichier invalide est refusé et les joueurs gardent la dernière bonne version. Pour vérifier avant de publier : `cargo test -p noyau launcher_json`.

Ne mets **jamais** ici le contenu de `host bootstrap install` : il contient un secret. Le fichier est public.

### Si tu changes…

- **l'adresse** : les joueurs voient METTRE À JOUR, l'entrée est remplacée dans leur liste ;
- **le certificat du serveur** : mets la nouvelle empreinte le jour même, sinon AutoModpack bloque la connexion ;
- **les groupes dans `server.conf`** : reporte leurs noms dans `profils[].groupes` et `aVerifier` ;
- **la version de Minecraft** : adapte aussi `VERSION_DONNEES` dans `noyau/src/options.rs` et republie.

## Compiler

**Avec GitHub, sans rien installer.** Onglet Actions, Launcher, Run workflow. L'installateur est en bas de la page une fois terminé. Les tests passent d'abord, dont une vraie installation dans un faux `.minecraft`.

**Sur ton PC.** Il faut [Rust](https://rustup.rs), les outils C++ de Visual Studio et [Node.js](https://nodejs.org).

```
cd launcher
cargo test -p noyau
npx @tauri-apps/cli@2.13.1 build --bundles nsis
```

Le résultat est dans `launcher/target/release/bundle/nsis/`.

## Publier une version

1. Change le numéro dans `src-tauri/Cargo.toml`, puis lance un `cargo build` pour mettre `Cargo.lock` à jour.
2. Commit et push.
3. Crée l'étiquette : `git tag launcher-v1.0.1`, puis `git push origin launcher-v1.0.1`. L'installateur arrive dans Releases.
4. Mets `launcher.version` à jour dans `website/launcher.json`.

## Où sont les fichiers chez le joueur

| Quoi | Où |
|---|---|
| Jeu, mods, mondes | `%APPDATA%\.noc-bag`, ou le dossier choisi |
| État, journaux, Java, sauvegardes des profils | `%LOCALAPPDATA%\Noc-Bag` |
| NeoForge | `%APPDATA%\.minecraft\versions` et `libraries` |

`sauvegardes\launcher_profiles.origine.json` est la toute première copie, jamais remplacée.

## Comment c'est fait

- `noyau/` : le moteur, sans interface. Un fichier par sujet, tests dans `noyau/tests/`.
- `src-tauri/` : l'application et ses permissions.
- `interface/` : HTML, CSS et JavaScript. `blocs3d.js` vient du site, réduit à la fusée.
- `launcher-secours.json` : valeurs embarquées avant le premier contact avec le site.

Les téléchargements viennent seulement de NeoForge, Modrinth et Adoptium. Cette liste est dans `noyau/src/env.rs` : `launcher.json` ne peut pas l'élargir.
