//! Le launcher Minecraft officiel : le trouver, savoir s'il tourne, l'ouvrir.
use crate::{
    env::{Env, Officiel},
    erreur::{Erreur, Resultat},
};
use std::{path::Path, process::Command};

pub fn trouver(env: &Env) -> Resultat<Officiel> {
    env.officiels
        .iter()
        .find(|o| match o {
            Officiel::Programme(p) => p.is_file(),
            Officiel::Store { temoin, .. } => temoin.is_dir(),
        })
        .cloned()
        .ok_or_else(|| {
            Erreur::new(
                "officiel-absent",
                "Launcher officiel introuvable.",
                "Le launcher Minecraft officiel n’est pas installé sur ce PC.",
                "Installe-le depuis minecraft.net, ouvre-le une fois et connecte-toi. Puis réessaie.",
            )
            .aide("minecraft")
        })
}

fn processus() -> sysinfo::System {
    use sysinfo::{ProcessRefreshKind, RefreshKind, System, UpdateKind};
    System::new_with_specifics(RefreshKind::nothing().with_processes(ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always)))
}

/// Ouvert, le launcher officiel réécrirait son fichier de profils par-dessus le nôtre.
pub fn exiger_ferme(jeu: &Path) -> Resultat<()> {
    let s = processus();
    let jeu = jeu.to_string_lossy().to_lowercase();
    for p in s.processes().values() {
        let nom = p.name().to_string_lossy().to_lowercase();
        if ["java.exe", "javaw.exe"].contains(&nom.as_str()) && p.cmd().iter().any(|a| a.to_string_lossy().to_lowercase() == jeu) {
            return Err(Erreur::new("jeu-ouvert", "Le jeu est ouvert.", "Noc-Bag tourne déjà sur ce PC.", "Quitte Minecraft, puis réessaie."));
        }
        if ["minecraftlauncher.exe", "minecraft.exe"].contains(&nom.as_str()) {
            return Err(Erreur::new(
                "officiel-ouvert",
                "Launcher officiel ouvert.",
                "Le launcher Minecraft est ouvert. Il effacerait le profil Noc-Bag en se fermant.",
                "Ferme-le complètement, puis réessaie.",
            ));
        }
    }
    Ok(())
}

pub fn ouvrir(o: &Officiel) -> Resultat<()> {
    let r = match o {
        Officiel::Programme(p) => Command::new(p).current_dir(p.parent().unwrap()).spawn(),
        Officiel::Store { id, .. } => Command::new("explorer.exe").arg(format!("shell:AppsFolder\\{id}")).spawn(),
    };
    r.map(drop).map_err(|e| {
        Erreur::new(
            "officiel-lancement",
            "Le launcher officiel ne s’ouvre pas.",
            "Tout est installé, mais Windows n’a pas pu ouvrir le launcher Minecraft.",
            "Ouvre-le depuis le menu Démarrer et choisis le profil Noc-Bag.",
        )
        .detail(e)
    })
}
