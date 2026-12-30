//! `options.txt` : écrit les réglages du profil sans toucher à ceux que le joueur a changés.
use crate::{erreur::Resultat, fichiers};
use std::{collections::BTreeMap, path::Path};

/// Version des données de Minecraft 1.21.1, pour que le jeu ne convertisse pas un fichier « ancien ».
const VERSION_DONNEES: &str = "3955";

/// Forme comparable : le jeu réécrit `fast` en `"fast"`.
fn nu(v: &str) -> String {
    v.trim().trim_matches('"').to_string()
}

fn en_texte(cle: &str, v: &serde_json::Value) -> String {
    match v {
        // Les nuages sont une chaîne dans le jeu, même pour true et false.
        serde_json::Value::Bool(b) if cle == "renderClouds" => format!("\"{b}\""),
        serde_json::Value::String(s) => format!("\"{s}\""),
        autre => autre.to_string(),
    }
}

/// Renvoie les réglages gardés tels quels parce que le joueur les a changés.
pub fn appliquer(jeu: &Path, voulu: &BTreeMap<String, serde_json::Value>, ecrit: &mut BTreeMap<String, String>) -> Resultat<Vec<String>> {
    let f = jeu.join("options.txt");
    let avant = if f.is_file() { String::from_utf8_lossy(&fichiers::lire(&f)?).into_owned() } else { format!("version:{VERSION_DONNEES}\n") };
    let mut lignes: Vec<String> = avant.lines().map(String::from).collect();
    let mut gardes = vec![];
    for (cle, v) in voulu {
        let v = en_texte(cle, v);
        let prefixe = format!("{cle}:");
        match lignes.iter_mut().find(|l| l.starts_with(&prefixe)) {
            None => lignes.push(format!("{prefixe}{v}")),
            Some(l) => {
                let actuel = nu(&l[prefixe.len()..]);
                if actuel != nu(&v) {
                    // Présente mais différente de ce qu'on a écrit : c'est le choix du joueur.
                    if ecrit.get(cle).is_none_or(|e| *e != actuel) {
                        gardes.push(cle.clone());
                        continue;
                    }
                    *l = format!("{prefixe}{v}");
                }
            }
        }
        ecrit.insert(cle.clone(), nu(&v));
    }
    let apres = lignes.join("\n") + "\n";
    if apres != avant || !f.is_file() {
        fichiers::ecrire(&f, apres.as_bytes())?;
    }
    Ok(gardes)
}
