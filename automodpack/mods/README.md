# Mods de Noc-Bag

Dépose ici les fichiers `.jar` compatibles avec Minecraft 1.21.1 et NeoForge. Le dépôt est public. Vérifie que la licence de chaque mod autorise sa redistribution.

Lance le serveur avec run.bat. Avant le démarrage de Java, le script récupère la branche main et synchronise les fichiers .jar placés directement dans ce dossier. AutoModpack régénère ensuite le pack.

Les fichiers ajoutés par cette synchronisation sont suivis lors des prochains lancements. Pour changer de version, remplace le fichier et retire l’ancienne version dans le même commit. Pour retirer un mod suivi, supprime son fichier dans main. Les mods installés manuellement restent locaux. Un conflit de nom ou d’identifiant avec un mod local bloque la synchronisation.

Si GitHub est inaccessible, le serveur démarre avec les fichiers locaux. Réserve les droits de modification de main aux personnes de confiance, car les fichiers .jar exécutent du code sur le serveur.