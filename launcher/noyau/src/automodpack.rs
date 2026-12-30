//! AutoModpack : le seul mod posé par le launcher. Il télécharge ensuite tous les autres.
use crate::{
    config::{Config, Versions},
    env::Env,
    erreur::{Erreur, Resultat},
    etat::Ecrit,
    fichiers,
    telechargement::{self, Empreinte},
};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn jars(jeu: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(jeu.join("mods"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| { let n = n.to_string_lossy().to_lowercase(); n.starts_with("automodpack") && n.ends_with(".jar") }))
        .collect()
}

/// Une archive dont chaque fichier se relit sans erreur.
fn archive_saine(f: &Path) -> bool {
    let Ok(s) = std::fs::File::open(f) else { return false };
    let Ok(mut z) = zip::ZipArchive::new(s) else { return false };
    !z.is_empty() && (0..z.len()).all(|i| z.by_index(i).is_ok_and(|mut e| std::io::copy(&mut e, &mut std::io::sink()).is_ok()))
}

/// AutoModpack se met lui-même à la version du serveur : un fichier sain mais différent est donc accepté.
pub fn en_place(jeu: &Path, v: &Versions, ecrit: &Ecrit) -> bool {
    let j = jars(jeu);
    ecrit.automodpack == v.automodpack && j.len() == 1 && (Empreinte::Sha512(&v.automodpack_sha512).correspond(&j[0]) || archive_saine(&j[0]))
}

pub fn installer(env: &Env, jeu: &Path, v: &Versions, ecrit: &mut Ecrit, suivi: &mut dyn FnMut(f64)) -> Resultat<()> {
    if en_place(jeu, v, ecrit) {
        return Ok(());
    }
    let quoi = "AutoModpack";
    let t = telechargement::texte(&format!("{}/version_file/{}?algorithm=sha512", env.urls.modrinth, v.automodpack_sha512), quoi)?;
    let rep: Value = serde_json::from_str(&t).map_err(|e| Erreur::reseau(quoi, e))?;
    let lien = rep["files"]
        .as_array()
        .and_then(|f| f.iter().find(|f| f["hashes"]["sha512"].as_str().is_some_and(|h| h.eq_ignore_ascii_case(&v.automodpack_sha512))))
        .and_then(|f| f["url"].as_str())
        .ok_or_else(|| Erreur::reseau(quoi, "fichier absent de la réponse Modrinth"))?;
    let nom = format!("automodpack-{}.jar", v.automodpack);
    let pret = env.donnees.join("telechargements").join(&nom);
    telechargement::fichier(env, lien, &pret, &Empreinte::Sha512(&v.automodpack_sha512), quoi, suivi)?;
    for vieux in jars(jeu) {
        std::fs::remove_file(&vieux).map_err(|e| Erreur::disque(&vieux, e))?;
    }
    fichiers::ecrire(&jeu.join("mods").join(nom), &fichiers::lire(&pret)?)?;
    let _ = std::fs::remove_file(&pret);
    ecrit.automodpack = v.automodpack.clone();
    Ok(())
}

/// Donne d'avance l'empreinte du serveur à AutoModpack, qui sinon la demanderait au joueur.
pub fn confier(jeu: &Path, c: &Config, ecrit: &mut Ecrit) -> Resultat<()> {
    let s = &c.serveur;
    let cle = format!("{}|{}", s.adresse, s.empreinte.to_lowercase());
    if s.adresse.is_empty() || s.empreinte.is_empty() || ecrit.confiance == cle {
        return Ok(());
    }
    let b = json!({ "origin": s.adresse, "fingerprint": s.empreinte.to_lowercase(), "serverName": s.nom });
    fichiers::ecrire(&jeu.join("automodpack/automodpack-bootstrap.json"), &serde_json::to_vec_pretty(&b).unwrap())?;
    ecrit.confiance = cle;
    Ok(())
}

/// Préremplit les groupes du profil. Renvoie vrai si le choix du joueur, fait en jeu, a été gardé.
pub fn choisir_groupes(jeu: &Path, pack: &str, groupes: &[String], ecrit: &mut Ecrit) -> Resultat<bool> {
    if pack.is_empty() {
        return Ok(false);
    }
    let f = jeu.join("automodpack/client/selections.json");
    let mut racine: Value = if f.is_file() {
        match serde_json::from_slice(&fichiers::lire(&f)?) {
            // Format inconnu : AutoModpack a évolué, on ne touche à rien.
            Ok(v @ Value::Object(_)) if v["DO_NOT_CHANGE_IT"] == 1 => v,
            _ => return Ok(true),
        }
    } else {
        json!({ "DO_NOT_CHANGE_IT": 1, "selections": {} })
    };
    let tri = |mut v: Vec<String>| { v.sort(); v };
    let voulu = tri(groupes.to_vec());
    if !racine["selections"].is_object() {
        racine["selections"] = json!({});
    }
    let actuel = &racine["selections"][pack];
    if actuel.is_object() {
        let vu = tri(actuel["requestedGroups"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default());
        if vu == voulu {
            ecrit.groupes = Some(voulu);
            return Ok(false);
        }
        if ecrit.groupes.as_ref() != Some(&vu) {
            return Ok(true);
        }
    }
    racine["selections"][pack] = json!({ "requestedGroups": voulu, "requestedCategories": [], "excludedGroups": [] });
    fichiers::ecrire(&f, &serde_json::to_vec_pretty(&racine).unwrap())?;
    ecrit.groupes = Some(voulu);
    Ok(false)
}
