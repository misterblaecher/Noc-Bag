# Profils Noc-Bag pour NeoForge 1.21.1

| Profil | Sélection AutoModpack | Distance de rendu conseillée | Simulation |
|---|---|---|---|
| Léger | Désactiver Normal et Ultra | 6 chunks | 5 chunks |
| Normal | Normal, sélectionné par défaut | 10 chunks | 6 chunks |
| Ultra | Ultra, qui inclut Normal | 16 chunks | 8 chunks |

Le groupe principal conserve les mods de jeu du serveur et les optimisations. Normal ajoute Distant Horizons. Ultra fournit Complementary Unbound dans shaderpacks. Les distances sont des réglages client indicatifs.

**Shaders en attente.** Les archives NeoForge d’Iris vérifiées déclarent une plage Minecraft qui exclut 1.21.1. Le profil Ultra fournit le shader, mais il faut un chargeur compatible pour l’activer.

## Installation sur AutoModpack 5.0.0-rc.3

1. Arrêter le serveur et sauvegarder automodpack/server.conf.
2. Remplacer uniquement le bloc modpack de server.conf par le contenu de modpack.conf.
3. Copier le contenu de host-modpack dans automodpack/host-modpack. Le dossier local est ignoré par Git. Il contient Sodium 0.8.15 et Complementary Unbound r5.10.1.
4. Redémarrer le serveur pour régénérer le pack. Vérifier la sélection des groupes côté client.

Sable 2.0.7 refuse Sodium 0.8.13. Le groupe principal exclut Sodium 0.8.13 du dossier mods du serveur et utilise la version 0.8.15 préparée dans host-modpack/main/mods.


## Dossiers client

Les dossiers Leger, Normal et Ultra contiennent les fichiers graphiques de chaque profil et les réglages vidéo proposés. Ils complètent le pack de base. Choisir un seul profil. Les archives locales sont ignorées par Git. Pour la distribution via AutoModpack, utiliser le dossier host-modpack et le bloc modpack.conf.
