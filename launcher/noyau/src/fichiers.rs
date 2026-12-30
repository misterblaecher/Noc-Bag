//! Écritures atomiques, empreintes, journal et espace disque.
use crate::erreur::{Erreur, Resultat};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

pub fn creer(dossier: &Path) -> Resultat<()> {
    fs::create_dir_all(dossier).map_err(|e| Erreur::disque(dossier, e))
}

pub fn lire(f: &Path) -> Resultat<Vec<u8>> {
    fs::read(f).map_err(|e| Erreur::disque(f, e))
}

/// Écrit à côté puis renomme : une coupure ne laisse jamais un fichier à moitié écrit.
pub fn ecrire(f: &Path, contenu: &[u8]) -> Resultat<()> {
    if let Some(p) = f.parent() {
        creer(p)?;
    }
    let mut nom = f.file_name().unwrap_or_default().to_os_string();
    nom.push(".nocbag-tmp");
    let temp = f.with_file_name(nom);
    let faire = || -> std::io::Result<()> {
        let mut s = fs::File::create(&temp)?;
        s.write_all(contenu)?;
        s.sync_all()?;
        fs::rename(&temp, f)
    };
    faire().map_err(|e| {
        let _ = fs::remove_file(&temp);
        Erreur::disque(f, e)
    })
}

pub fn empreinte<D: sha2::Digest>(f: &Path) -> Resultat<String> {
    let mut s = fs::File::open(f).map_err(|e| Erreur::disque(f, e))?;
    let (mut h, mut tampon) = (D::new(), vec![0u8; 1 << 16]);
    loop {
        let n = s.read(&mut tampon).map_err(|e| Erreur::disque(f, e))?;
        if n == 0 {
            return Ok(hex::encode(h.finalize()));
        }
        h.update(&tampon[..n]);
    }
}

pub fn maintenant() -> String {
    let f = time::macros::format_description!("[year]-[month]-[day]T[hour]:[minute]:[second].000Z");
    time::OffsetDateTime::now_utc().format(&f).unwrap_or_default()
}

/// Ajoute une ligne au journal. Le journal ne doit jamais bloquer le launcher.
pub fn noter(donnees: &Path, ligne: &str) {
    let f = donnees.join("journaux").join("launcher.log");
    let _ = fs::create_dir_all(f.parent().unwrap());
    if fs::metadata(&f).is_ok_and(|m| m.len() > 2_000_000) {
        let _ = fs::rename(&f, f.with_extension("ancien.log"));
    }
    if let Ok(mut s) = fs::OpenOptions::new().create(true).append(true).open(&f) {
        let _ = writeln!(s, "{} {ligne}", maintenant());
    }
}

/// Espace libre du disque qui contient ce chemin, même si le chemin n'existe pas encore.
pub fn espace_libre(chemin: &Path) -> Option<u64> {
    let existant = chemin.ancestors().find(|p| p.exists())?;
    let reel = fs::canonicalize(existant).ok()?;
    // Windows renvoie \\?\C:\… : on enlève ce préfixe pour comparer au point de montage.
    let reel = std::path::PathBuf::from(reel.to_string_lossy().trim_start_matches(r"\\?\").to_string());
    let disques = sysinfo::Disks::new_with_refreshed_list();
    disques
        .iter()
        .filter(|d| reel.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(|d| d.available_space())
}

pub fn memoire_go() -> u32 {
    let mut s = sysinfo::System::new();
    s.refresh_memory();
    (s.total_memory() as f64 / 1_073_741_824.0).round() as u32
}
