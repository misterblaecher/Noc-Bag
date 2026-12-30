//! NeoForge s'installe dans un atelier à part, puis ses fichiers sont copiés dans `.minecraft`.
//! Une coupure ne laisse donc jamais une version à moitié installée chez le joueur.
use crate::{
    config::Versions,
    env::Env,
    erreur::{Erreur, Resultat},
    fichiers, java,
    telechargement::{self, Empreinte},
};
use serde::{Deserialize, Serialize};
use std::{
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::Stdio,
    sync::mpsc,
    time::Duration,
};

#[derive(Serialize, Deserialize)]
struct Piece {
    chemin: String,
    taille: u64,
    sha1: String,
}

pub fn version(v: &str) -> String {
    format!("neoforge-{v}")
}
fn inventaire(env: &Env, v: &str) -> PathBuf {
    env.donnees.join("inventaires").join(format!("neoforge-{v}.json"))
}

/// `complet` relit chaque fichier ; sinon seules la présence et la taille comptent.
pub fn en_place(env: &Env, v: &str, complet: bool) -> bool {
    let Ok(t) = std::fs::read(inventaire(env, v)) else { return false };
    let Ok(pieces) = serde_json::from_slice::<Vec<Piece>>(&t) else { return false };
    !pieces.is_empty()
        && pieces.iter().all(|p| {
            let f = env.minecraft.join(&p.chemin);
            std::fs::metadata(&f).is_ok_and(|m| m.len() == p.taille) && (!complet || fichiers::empreinte::<sha1::Sha1>(&f).is_ok_and(|s| s == p.sha1))
        })
}

pub fn installateur(env: &Env, v: &Versions, suivi: &mut dyn FnMut(f64)) -> Resultat<PathBuf> {
    let nom = format!("neoforge-{}-installer.jar", v.neoforge);
    let url = format!("{}/{}/{nom}", env.urls.neoforge, v.neoforge);
    let somme = if v.neoforge_sha256.is_empty() {
        let t = telechargement::texte(&format!("{url}.sha256"), "NeoForge")?;
        t.split_whitespace().next().unwrap_or_default().to_string()
    } else {
        v.neoforge_sha256.clone()
    };
    let cible = env.donnees.join("telechargements").join(nom);
    telechargement::fichier(env, &url, &cible, &Empreinte::Sha256(&somme), "NeoForge", suivi)?;
    Ok(cible)
}

/// Nombre de bibliothèques et de traitements annoncés par l'installateur, pour un avancement réel.
fn charge(jar: &Path) -> usize {
    let lire = |nom: &str| -> Option<serde_json::Value> {
        let mut z = zip::ZipArchive::new(std::fs::File::open(jar).ok()?).ok()?;
        let mut t = String::new();
        z.by_name(nom).ok()?.read_to_string(&mut t).ok()?;
        serde_json::from_str(&t).ok()
    };
    let compter = |v: Option<serde_json::Value>, c: &str| v.and_then(|v| v[c].as_array().map(Vec::len)).unwrap_or(0);
    let n = compter(lire("install_profile.json"), "libraries") + compter(lire("version.json"), "libraries");
    n.max(1)
}

pub fn installer(env: &Env, v: &str, java_exe: &Path, jar: &Path, suivi: &mut dyn FnMut(f64)) -> Resultat<()> {
    let atelier = env.donnees.join("atelier");
    fichiers::creer(&atelier)?;
    fichiers::ecrire(&atelier.join("launcher_profiles.json"), b"{\"profiles\":{}}")?;
    let journaux = env.donnees.join("journaux");
    fichiers::creer(&journaux)?;

    let mut p = java::commande(java_exe)
        .args(["-Djava.awt.headless=true", "-Djava.net.useSystemProxies=true", "-jar"])
        // Chemins relatifs : l'installateur ne dépend plus des accents du nom d'utilisateur.
        .arg(Path::new("../telechargements").join(jar.file_name().unwrap_or_default()))
        .args(["--install-client", "../atelier"])
        .current_dir(&journaux)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| echec(false).detail(e))?;

    let (tx, rx) = mpsc::channel::<String>();
    let flux: [Box<dyn Read + Send>; 2] = [Box::new(p.stdout.take().unwrap()), Box::new(p.stderr.take().unwrap())];
    for f in flux {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut l = BufReader::new(f);
            let mut b = vec![];
            while l.read_until(b'\n', &mut b).is_ok_and(|n| n > 0) {
                let _ = tx.send(String::from_utf8_lossy(&b).trim_end().to_string());
                b.clear();
            }
        });
    }
    drop(tx);

    let (total, mut vus, mut reseau, mut sortie) = (charge(jar), 0usize, false, String::new());
    loop {
        match rx.recv_timeout(Duration::from_secs(600)) {
            Ok(l) => {
                if l.contains("Considering library") {
                    vus += 1;
                    suivi((vus as f64 / total as f64).min(1.0) * 0.6);
                } else if l.contains("Building Processor") {
                    suivi(0.65);
                } else if l.contains("MainClass:") || l.contains("Injecting profile") {
                    vus += 1;
                    suivi(0.65 + 0.3 * (1.0 - 1.0 / (1.0 + vus.saturating_sub(total) as f64)));
                }
                reseau |= ["UnknownHost", "ConnectException", "SocketException", "SocketTimeout", "timed out", "NoRouteToHost"].iter().any(|m| l.contains(m));
                sortie.push_str(&l);
                sortie.push('\n');
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                let _ = p.kill();
                reseau = true;
            }
        }
    }
    let fini = p.wait().map_err(|e| echec(false).detail(e))?;
    let _ = fichiers::ecrire(&journaux.join("neoforge.log"), sortie.as_bytes());
    if !fini.success() || !atelier.join("versions").join(version(v)).join(format!("{}.json", version(v))).is_file() {
        let fin: Vec<_> = sortie.lines().rev().take(6).collect();
        return Err(echec(reseau).detail(fin.into_iter().rev().collect::<Vec<_>>().join(" | ")));
    }

    let mut pieces = vec![];
    for racine in [PathBuf::from("libraries"), Path::new("versions").join(version(v))] {
        lister(&atelier, &racine, &mut pieces)?;
    }
    let n = pieces.len().max(1);
    let mut inv = Vec::with_capacity(n);
    for (i, rel) in pieces.iter().enumerate() {
        let (de, vers) = (atelier.join(rel), env.minecraft.join(rel));
        let sha1 = fichiers::empreinte::<sha1::Sha1>(&de)?;
        if !vers.is_file() || fichiers::empreinte::<sha1::Sha1>(&vers)? != sha1 {
            fichiers::ecrire(&vers, &fichiers::lire(&de)?)?;
        }
        inv.push(Piece {
            chemin: rel.to_string_lossy().replace('\\', "/"),
            taille: std::fs::metadata(&de).map_err(|e| Erreur::disque(&de, e))?.len(),
            sha1,
        });
        suivi(0.95 + 0.05 * (i + 1) as f64 / n as f64);
    }
    fichiers::ecrire(&inventaire(env, v), &serde_json::to_vec(&inv).unwrap())?;
    let _ = std::fs::remove_dir_all(&atelier);
    let _ = std::fs::remove_file(jar);
    Ok(())
}

fn echec(reseau: bool) -> Erreur {
    if reseau {
        return Erreur::reseau("les fichiers de NeoForge", "");
    }
    Erreur::new(
        "neoforge",
        "NeoForge ne s’installe pas.",
        "L’installateur de NeoForge s’est arrêté avant la fin. Ton Minecraft n’a pas été modifié.",
        "Réessaie. Si ça bloque encore, ouvre les journaux et envoie neoforge.log à un admin.",
    )
    .aide("journaux")
}

fn lister(base: &Path, rel: &Path, s: &mut Vec<PathBuf>) -> Resultat<()> {
    let d = base.join(rel);
    for e in std::fs::read_dir(&d).map_err(|e| Erreur::disque(&d, e))?.flatten() {
        let r = rel.join(e.file_name());
        if e.path().is_dir() { lister(base, &r, s)? } else { s.push(r) }
    }
    Ok(())
}

/// Retire la version de NeoForge. Les bibliothèques partagées restent : d'autres versions peuvent s'en servir.
pub fn retirer(env: &Env, v: &str) -> Resultat<()> {
    for d in [env.minecraft.join("versions").join(version(v)), env.minecraft.join("libraries/net/neoforged/neoforge").join(v)] {
        if d.is_dir() {
            std::fs::remove_dir_all(&d).map_err(|e| Erreur::disque(&d, e))?;
        }
    }
    let _ = std::fs::remove_file(inventaire(env, v));
    Ok(())
}
