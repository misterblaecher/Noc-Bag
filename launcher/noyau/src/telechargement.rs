//! Téléchargements avec reprise, limités à une liste d'adresses et contrôlés par empreinte.
use crate::{
    env::Env,
    erreur::{Erreur, Resultat},
    fichiers,
};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    time::Duration,
};

pub enum Empreinte<'a> {
    Sha256(&'a str),
    Sha512(&'a str),
}

impl Empreinte<'_> {
    fn verifier(&self, f: &Path) -> Resultat<Result<(), String>> {
        let (vue, attendue) = match self {
            Self::Sha256(a) => (fichiers::empreinte::<sha2::Sha256>(f)?, *a),
            Self::Sha512(a) => (fichiers::empreinte::<sha2::Sha512>(f)?, *a),
        };
        Ok(if vue.eq_ignore_ascii_case(attendue.trim()) { Ok(()) } else { Err(format!("attendue {attendue}, reçue {vue}")) })
    }
    pub fn correspond(&self, f: &Path) -> bool {
        f.is_file() && matches!(self.verifier(f), Ok(Ok(())))
    }
}

fn agent(global: Option<Duration>) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(12)))
        .timeout_recv_response(Some(Duration::from_secs(20)))
        // Un téléchargement figé est abandonné puis repris là où il en était.
        .timeout_recv_body(Some(Duration::from_secs(300)))
        .timeout_global(global)
        .user_agent(concat!("Noc-Bag-Launcher/", env!("CARGO_PKG_VERSION"), " (github.com/misterblaecher/Noc-Bag)"))
        .http_status_as_error(false)
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .build()
        .into()
}

/// Lit une petite réponse texte (moins de 4 Mo).
pub fn texte(url: &str, quoi: &str) -> Resultat<String> {
    let mut r = agent(Some(Duration::from_secs(25))).get(url).call().map_err(|e| Erreur::reseau(quoi, format!("{url} : {e}")))?;
    if r.status() != 200 {
        return Err(Erreur::reseau(quoi, format!("{url} : HTTP {}", r.status())));
    }
    r.body_mut().with_config().limit(4 << 20).read_to_string().map_err(|e| Erreur::reseau(quoi, format!("{url} : {e}")))
}

/// Télécharge vers `cible`. Un fichier déjà bon est gardé. `suivi` reçoit une valeur entre 0 et 1.
pub fn fichier(env: &Env, url: &str, cible: &Path, emp: &Empreinte, quoi: &str, suivi: &mut dyn FnMut(f64)) -> Resultat<()> {
    if !env.urls.permis.iter().any(|p| url.starts_with(p.as_str())) {
        return Err(Erreur::new(
            "source",
            "Source refusée.",
            format!("L’adresse indiquée pour {quoi} n’est pas une source officielle."),
            "Préviens un admin : le fichier launcher.json du site est à corriger.",
        )
        .detail(url));
    }
    if emp.correspond(cible) {
        suivi(1.0);
        return Ok(());
    }
    let mut nom = cible.file_name().unwrap_or_default().to_os_string();
    nom.push(".partiel");
    let partiel = cible.with_file_name(nom);
    fichiers::creer(cible.parent().unwrap())?;

    let essais = if env.presse { 2 } else { 4 };
    let mut derniere = None;
    for essai in 0..essais {
        if essai > 0 && !env.presse {
            std::thread::sleep(Duration::from_secs(1 << essai));
        }
        let reprise = fs::metadata(&partiel).map(|m| m.len()).unwrap_or(0);
        match recevoir(url, &partiel, reprise, quoi, suivi) {
            Err(e) if e.code == "reseau" => derniere = Some(e),
            Err(e) => return Err(e),
            Ok(()) => match emp.verifier(&partiel)? {
                Ok(()) => {
                    fs::rename(&partiel, cible).map_err(|e| Erreur::disque(cible, e))?;
                    return Ok(());
                }
                Err(d) => {
                    let _ = fs::remove_file(&partiel);
                    derniere = Some(Erreur::empreinte(quoi, format!("{url} : {d}")));
                    // Une reprise peut avoir recollé deux versions : on retente une fois depuis zéro.
                    if reprise == 0 {
                        break;
                    }
                }
            },
        }
    }
    Err(derniere.unwrap())
}

fn recevoir(url: &str, partiel: &Path, reprise: u64, quoi: &str, suivi: &mut dyn FnMut(f64)) -> Resultat<()> {
    let mut q = agent(None).get(url).header("Accept-Encoding", "identity");
    if reprise > 0 {
        q = q.header("Range", format!("bytes={reprise}-"));
    }
    let r = q.call().map_err(|e| Erreur::reseau(quoi, format!("{url} : {e}")))?;
    let suite = r.status() == 206;
    if r.status() == 416 {
        return Ok(()); // Déjà complet : l'empreinte tranchera.
    }
    if !suite && r.status() != 200 {
        return Err(Erreur::reseau(quoi, format!("{url} : HTTP {}", r.status())));
    }
    let deja = if suite { reprise } else { 0 };
    let reste: Option<u64> = r.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok());
    let mut sortie = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(suite)
        .truncate(!suite)
        .open(partiel)
        .map_err(|e| Erreur::disque(partiel, e))?;
    let mut flux = r.into_body().into_reader();
    let (mut tampon, mut recu) = (vec![0u8; 1 << 16], 0u64);
    loop {
        let n = flux.read(&mut tampon).map_err(|e| Erreur::reseau(quoi, format!("{url} : {e}")))?;
        if n == 0 {
            break;
        }
        sortie.write_all(&tampon[..n]).map_err(|e| Erreur::disque(partiel, e))?;
        recu += n as u64;
        if let Some(t) = reste {
            suivi((deja + recu) as f64 / (deja + t).max(1) as f64);
        }
    }
    sortie.sync_all().map_err(|e| Erreur::disque(partiel, e))?;
    match reste {
        Some(t) if recu < t => Err(Erreur::reseau(quoi, format!("{url} : coupé à {recu} octets sur {t}"))),
        _ => Ok(()),
    }
}
