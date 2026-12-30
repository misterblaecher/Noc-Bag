//! `launcher_profiles.json` : ajoute le profil Noc-Bag sans toucher au reste, toujours après sauvegarde.
use crate::{
    env::Env,
    erreur::{Erreur, Resultat},
    fichiers,
};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub const CLE: &str = "noc-bag";
const NOMS: [&str; 2] = ["launcher_profiles.json", "launcher_profiles_microsoft_store.json"];
/// Réglages habituels du launcher officiel ; seule la mémoire change.
const ARGS: &str = "-XX:+UnlockExperimentalVMOptions -XX:+UseG1GC -XX:G1NewSizePercent=20 -XX:G1ReservePercent=20 -XX:MaxGCPauseMillis=50 -XX:G1HeapRegionSize=32M";

fn existants(env: &Env) -> Vec<PathBuf> {
    NOMS.iter().map(|n| env.minecraft.join(n)).filter(|f| f.is_file()).collect()
}

pub fn exiger(env: &Env) -> Resultat<()> {
    if existants(env).is_empty() {
        return Err(Erreur::new(
            "officiel-neuf",
            "Ouvre d’abord le launcher officiel.",
            "Le launcher Minecraft n’a encore jamais servi sur ce PC.",
            "Ouvre-le, connecte-toi avec ton compte Microsoft, ferme-le, puis réessaie.",
        )
        .aide("officiel"));
    }
    existants(env).iter().try_for_each(|f| charger(f).map(drop))
}

fn charger(f: &Path) -> Resultat<Map<String, Value>> {
    let abime = |d: String| {
        Erreur::new(
            "profils-illisibles",
            "Profils Minecraft illisibles.",
            "Le fichier de profils du launcher officiel est abîmé. Le launcher Noc-Bag n’y a pas touché.",
            "Ouvre le launcher Minecraft une fois pour qu’il le répare, ferme-le, puis réessaie.",
        )
        .aide("officiel")
        .detail(d)
    };
    match serde_json::from_slice(&fichiers::lire(f)?) {
        Ok(Value::Object(o)) if o.get("profiles").is_none_or(Value::is_object) => Ok(o),
        Ok(_) => Err(abime("structure inattendue".into())),
        Err(e) => Err(abime(e.to_string())),
    }
}

/// Garde pour toujours la toute première version, puis les cinq dernières.
fn sauvegarder(env: &Env, f: &Path) -> Resultat<()> {
    let contenu = fichiers::lire(f)?;
    let dossier = env.donnees.join("sauvegardes");
    let nom = f.file_stem().unwrap().to_string_lossy().into_owned();
    let origine = dossier.join(format!("{nom}.origine.json"));
    if !origine.exists() {
        fichiers::ecrire(&origine, &contenu)?;
    }
    let prefixe = format!("{nom}.2");
    let copie = dossier.join(format!("{nom}.{}.json", fichiers::maintenant().replace(':', "-")));
    fichiers::ecrire(&copie, &contenu)?;
    let mut copies: Vec<_> = std::fs::read_dir(&dossier)
        .map_err(|e| Erreur::disque(&dossier, e))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&prefixe)))
        .collect();
    copies.sort();
    for vieux in copies.iter().rev().skip(5) {
        let _ = std::fs::remove_file(vieux);
    }
    Ok(())
}

fn memoire(args: &str) -> Option<u32> {
    let v = args.split_whitespace().rev().find_map(|a| a.strip_prefix("-Xmx"))?;
    let (n, u) = v.split_at(v.len().checked_sub(1)?);
    let n: u32 = n.parse().ok()?;
    match u {
        "G" | "g" => Some(n),
        "M" | "m" => Some(n / 1024),
        _ => None,
    }
}

pub struct Voulu<'a> {
    pub version: String,
    pub jeu: &'a Path,
    pub memoire: u32,
    pub icone: String,
}

/// Renvoie la mémoire gardée si le joueur l'a changée dans le launcher officiel.
pub fn inscrire(env: &Env, v: &Voulu, ecrite: &mut Option<u32>) -> Resultat<Option<u32>> {
    exiger(env)?;
    let mut gardee = None;
    for f in existants(env) {
        let mut racine = charger(&f)?;
        let profils = racine.entry("profiles").or_insert_with(|| json!({})).as_object_mut().unwrap();
        let date = fichiers::maintenant();
        let p = profils.entry(CLE).or_insert_with(|| json!({}));
        if !p.is_object() {
            *p = json!({});
        }
        let p = p.as_object_mut().unwrap();
        let nouveaux = match p.get("javaArgs").and_then(Value::as_str) {
            None => format!("-Xmx{}G {ARGS}", v.memoire),
            Some(a) => match memoire(a) {
                Some(m) if m != v.memoire && *ecrite != Some(m) => {
                    gardee = Some(m);
                    a.to_string()
                }
                Some(m) if m == v.memoire => a.to_string(),
                Some(_) => a.split_whitespace().map(|x| if x.starts_with("-Xmx") { format!("-Xmx{}G", v.memoire) } else { x.into() }).collect::<Vec<_>>().join(" "),
                None => format!("-Xmx{}G {a}", v.memoire),
            },
        };
        for (k, x) in [("name", "Noc-Bag"), ("type", "custom"), ("icon", v.icone.as_str()), ("created", date.as_str())] {
            p.entry(k).or_insert_with(|| json!(x));
        }
        p.insert("lastUsed".into(), json!(date)); // Le launcher officiel propose d'abord le profil le plus récent.
        p.insert("lastVersionId".into(), json!(v.version));
        p.insert("gameDir".into(), json!(v.jeu.to_string_lossy()));
        p.insert("javaArgs".into(), json!(nouveaux));
        sauvegarder(env, &f)?;
        fichiers::ecrire(&f, &serde_json::to_vec_pretty(&racine).unwrap())?;
    }
    if gardee.is_none() {
        *ecrite = Some(v.memoire);
    }
    Ok(gardee)
}

pub fn present(env: &Env) -> bool {
    let f = existants(env);
    !f.is_empty() && f.iter().all(|f| charger(f).is_ok_and(|r| r.get("profiles").and_then(|p| p.get(CLE)).is_some()))
}

/// Mémoire actuellement réglée dans le profil Noc-Bag, d'où qu'elle vienne.
pub fn memoire_actuelle(env: &Env) -> Option<u32> {
    let r = charger(existants(env).first()?).ok()?;
    memoire(r.get("profiles")?.get(CLE)?["javaArgs"].as_str()?)
}

pub fn retirer(env: &Env) -> Resultat<()> {
    for f in existants(env) {
        let mut racine = charger(&f)?;
        let Some(p) = racine.get_mut("profiles").and_then(Value::as_object_mut) else { continue };
        if p.shift_remove(CLE).is_some() {
            sauvegarder(env, &f)?;
            fichiers::ecrire(&f, &serde_json::to_vec_pretty(&racine).unwrap())?;
        }
    }
    Ok(())
}

/// Un autre profil du joueur utilise-t-il cette version ?
pub fn version_utilisee(env: &Env, version: &str) -> bool {
    existants(env).iter().any(|f| match charger(f) {
        Ok(r) => r.get("profiles").and_then(Value::as_object).is_some_and(|p| p.iter().any(|(k, v)| k != CLE && v["lastVersionId"] == version)),
        Err(_) => true,
    })
}
