//! État du serveur, demandé directement au serveur Minecraft : aucun site tiers.
use serde::Serialize;
use std::{
    io::{Read, Write},
    net::{TcpStream, ToSocketAddrs},
    time::Duration,
};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "etat", rename_all = "camelCase")]
pub enum EtatServeur {
    Ferme,
    HorsLigne,
    EnLigne { joueurs: u32, max: u32 },
}

/// `hote` ou `hote:port`. Le port par défaut est 25565.
pub fn decouper(adresse: &str) -> Option<(String, u16)> {
    let (h, p) = match adresse.rsplit_once(':') {
        Some((h, p)) => (h, p.parse().ok().filter(|p| *p > 0)?),
        None => (adresse, 25565),
    };
    let ok = !h.is_empty() && h.len() < 254 && h.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    ok.then(|| (h.to_string(), p))
}

pub fn interroger(adresse: &str, attente: Duration) -> EtatServeur {
    if adresse.is_empty() {
        return EtatServeur::Ferme;
    }
    decouper(adresse).and_then(|(h, p)| demander(&h, p, attente).ok()).unwrap_or(EtatServeur::HorsLigne)
}

fn varint(s: &mut Vec<u8>, mut n: u32) {
    while n >= 0x80 {
        s.push(n as u8 | 0x80);
        n >>= 7;
    }
    s.push(n as u8);
}
fn lire_varint(f: &mut impl Read) -> std::io::Result<u32> {
    let mut n = 0u32;
    for i in 0..5 {
        let mut b = [0];
        f.read_exact(&mut b)?;
        n |= ((b[0] & 0x7f) as u32) << (7 * i);
        if b[0] & 0x80 == 0 {
            return Ok(n);
        }
    }
    Err(std::io::ErrorKind::InvalidData.into())
}

fn demander(hote: &str, port: u16, attente: Duration) -> std::io::Result<EtatServeur> {
    let ip = (hote, port).to_socket_addrs()?.next().ok_or(std::io::ErrorKind::NotFound)?;
    let mut f = TcpStream::connect_timeout(&ip, attente)?;
    f.set_read_timeout(Some(attente))?;
    f.set_write_timeout(Some(attente))?;
    let mut p = vec![0];
    varint(&mut p, 767); // Protocole de Minecraft 1.21.1
    varint(&mut p, hote.len() as u32);
    p.extend(hote.as_bytes());
    p.extend(port.to_be_bytes());
    p.push(1);
    let mut envoi = vec![];
    varint(&mut envoi, p.len() as u32);
    envoi.extend(p);
    envoi.extend([1, 0]);
    f.write_all(&envoi)?;

    let invalide = || std::io::Error::from(std::io::ErrorKind::InvalidData);
    let mut f = std::io::BufReader::new(f.take(1 << 20));
    lire_varint(&mut f)?;
    if lire_varint(&mut f)? != 0 {
        return Err(invalide());
    }
    let n = lire_varint(&mut f)? as usize;
    if n > 1 << 20 {
        return Err(invalide());
    }
    let mut t = vec![0; n];
    f.read_exact(&mut t)?;
    let v: serde_json::Value = serde_json::from_slice(&t).map_err(|_| invalide())?;
    let lire = |c: &str| v["players"][c].as_u64().unwrap_or(0) as u32;
    Ok(EtatServeur::EnLigne { joueurs: lire("online"), max: lire("max") })
}
