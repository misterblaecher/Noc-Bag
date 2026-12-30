//! Java 21 : sert seulement à l'installateur de NeoForge. Le jeu utilise le Java du launcher officiel.
use crate::{
    env::Env,
    erreur::{Erreur, Resultat},
    fichiers,
    telechargement::{self, Empreinte},
};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

/// Commande sans fenêtre noire qui apparaît à l'écran.
pub fn commande(p: &Path) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(p);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    c
}

pub fn version(java: &Path) -> Option<u32> {
    let s = commande(java).arg("-version").output().ok()?;
    let t = String::from_utf8_lossy(&s.stderr).into_owned() + &String::from_utf8_lossy(&s.stdout);
    t.split("version \"").nth(1)?.split(['.', '"', '-']).next()?.parse().ok()
}

pub fn trouver(env: &Env) -> Option<PathBuf> {
    env.javas.iter().find(|j| j.is_file() && version(j).is_some_and(|v| v >= 21)).cloned()
}

/// Trouve Java 21, ou installe une version portable dans les données du launcher.
pub fn obtenir(env: &Env, suivi: &mut dyn FnMut(f64)) -> Resultat<PathBuf> {
    if let Some(j) = trouver(env) {
        return Ok(j);
    }
    let quoi = "Java 21";
    let url = format!("{}/assets/latest/21/hotspot?architecture=x64&image_type=jre&os=windows&vendor=eclipse", env.urls.adoptium);
    let rep = telechargement::texte(&url, quoi)?;
    let v: serde_json::Value = serde_json::from_str(&rep).map_err(|e| Erreur::reseau(quoi, e))?;
    let p = &v[0]["binary"]["package"];
    let (Some(lien), Some(somme)) = (p["link"].as_str(), p["checksum"].as_str()) else {
        return Err(Erreur::reseau(quoi, "réponse Adoptium inattendue"));
    };
    let archive = env.donnees.join("telechargements").join("java-21.zip");
    telechargement::fichier(env, lien, &archive, &Empreinte::Sha256(somme), quoi, &mut |x| suivi(x * 0.8))?;

    let (temp, final_) = (env.donnees.join("java.nouveau"), env.donnees.join("java"));
    for d in [&temp, &final_] {
        if d.exists() {
            std::fs::remove_dir_all(d).map_err(|e| Erreur::disque(d, e))?;
        }
    }
    extraire(&archive, &temp)?;
    suivi(0.95);
    std::fs::rename(&temp, &final_).map_err(|e| Erreur::disque(&final_, e))?;
    let _ = std::fs::remove_file(&archive);
    let exe = final_.join("bin").join(if cfg!(windows) { "java.exe" } else { "java" });
    if version(&exe).is_none_or(|v| v < 21) {
        return Err(Erreur::new(
            "java",
            "Java ne démarre pas.",
            "Java 21 est installé, mais Windows refuse de le lancer.",
            "Vérifie que ton antivirus ne bloque pas Noc-Bag, puis réessaie.",
        )
        .aide("journaux")
        .detail(exe.display()));
    }
    Ok(exe)
}

/// Décompresse en retirant le dossier de tête, sans jamais sortir de la destination.
fn extraire(archive: &Path, vers: &Path) -> Resultat<()> {
    let abime = |d: String| Erreur::empreinte("Java 21", d);
    let f = std::fs::File::open(archive).map_err(|e| Erreur::disque(archive, e))?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| abime(e.to_string()))?;
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| abime(e.to_string()))?;
        let Some(chemin) = e.enclosed_name() else { continue };
        let relatif: PathBuf = chemin.components().skip(1).collect();
        if relatif.as_os_str().is_empty() {
            continue;
        }
        let cible = vers.join(relatif);
        if e.is_dir() {
            fichiers::creer(&cible)?;
            continue;
        }
        fichiers::creer(cible.parent().unwrap())?;
        let mut s = std::fs::File::create(&cible).map_err(|e| Erreur::disque(&cible, e))?;
        std::io::copy(&mut e, &mut s).map_err(|e| Erreur::disque(&cible, e))?;
        #[cfg(unix)]
        if let Some(m) = e.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&cible, std::fs::Permissions::from_mode(m));
        }
    }
    Ok(())
}
