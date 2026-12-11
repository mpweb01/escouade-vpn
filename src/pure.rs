//! La logique PURE du plugin (aucune entrée/sortie) : tout ce qui se teste sans Escouade ni réseau.


/// Décode du base32 (RFC 4648), tel que les applications TOTP et KeePassXC donnent leur graine : majuscules ou
/// minuscules, espaces et `=` ignorés. `None` si un caractère n'est pas du base32.
pub fn base32_decode(text: &str) -> Option<Vec<u8>> {
    let mut bits: u32 = 0;
    let mut count = 0;
    let mut out = Vec::new();
    for c in text.chars() {
        if c == '=' || c == ' ' || c == '-' {
            continue;
        }
        let v = match c.to_ascii_uppercase() {
            c @ 'A'..='Z' => c as u32 - 'A' as u32,
            c @ '2'..='7' => c as u32 - '2' as u32 + 26,
            _ => return None,
        };
        bits = (bits << 5) | v;
        count += 5;
        if count >= 8 {
            count -= 8;
            out.push(((bits >> count) & 0xff) as u8);
        }
    }
    Some(out)
}

/// SHA-1 (RFC 3174), écrit ici : une dépendance externe tirerait une crate à script de construction, que le store refuse.
/// Sert seulement au TOTP (HMAC-SHA1), jamais à protéger quoi que ce soit.
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x6745_2301, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476, 0xC3D2_E1F0];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for block in msg.chunks(64) {
        let mut w = [0u32; 80];
        for (i, c) in block.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([c[0], c[1], c[2], c[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A82_7999),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = t;
        }
        h = [
            h[0].wrapping_add(a),
            h[1].wrapping_add(b),
            h[2].wrapping_add(c),
            h[3].wrapping_add(d),
            h[4].wrapping_add(e),
        ];
    }
    let mut out = [0u8; 20];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

#[cfg(test)]
pub fn sha1_for_tests(data: &[u8]) -> [u8; 20] {
    sha1(data)
}

/// HMAC-SHA1 (RFC 2104).
fn hmac_sha1(key: &[u8], data: &[u8]) -> [u8; 20] {
    let mut k = if key.len() > 64 { sha1(key).to_vec() } else { key.to_vec() };
    k.resize(64, 0);
    let mut inner: Vec<u8> = k.iter().map(|b| b ^ 0x36).collect();
    inner.extend_from_slice(data);
    let mut outer: Vec<u8> = k.iter().map(|b| b ^ 0x5c).collect();
    outer.extend_from_slice(&sha1(&inner));
    sha1(&outer)
}

/// Le code TOTP (RFC 6238 : HMAC-SHA1, pas de 30 s, `digits` chiffres) de `secret` à l'instant `unix` (secondes).
pub fn totp(secret: &[u8], unix: u64, digits: u32) -> String {
    let hash = hmac_sha1(secret, &(unix / 30).to_be_bytes());
    let offset = (hash[19] & 0x0f) as usize;
    let bin = ((hash[offset] as u32 & 0x7f) << 24)
        | ((hash[offset + 1] as u32) << 16)
        | ((hash[offset + 2] as u32) << 8)
        | hash[offset + 3] as u32;
    format!("{:0width$}", bin % 10u32.pow(digits), width = digits as usize)
}

/// Les secondes Unix d'une date RFC 3339 (`2026-11-16T09:41:06.687Z`, ou avec un décalage `+01:00`). Sert d'horloge :
/// chaque fait d'Escouade porte son heure, le module n'a donc pas besoin de la sienne.
pub fn parse_rfc3339(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || !(b[10] == b'T' || b[10] == b't' || b[10] == b' ') {
        return None;
    }
    let num = |a: usize, z: usize| text.get(a..z)?.parse::<i64>().ok();
    let (y, mo, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (h, mi, s) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || s > 60 {
        return None;
    }
    // Jours depuis 1970 (algorithme de Howard Hinnant, calendrier grégorien).
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let mut rest = &text[19..];
    if let Some(r) = rest.strip_prefix('.') {
        rest = r.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    let offset = match rest {
        "Z" | "z" => 0,
        r if r.len() == 6 && (r.starts_with('+') || r.starts_with('-')) => {
            let sign = if r.starts_with('-') { -1 } else { 1 };
            sign * (r.get(1..3)?.parse::<i64>().ok()? * 3600 + r.get(4..6)?.parse::<i64>().ok()? * 60)
        }
        _ => return None,
    };
    Some(days * 86_400 + h * 3600 + mi * 60 + s - offset)
}

/// Un identifiant (projet) rendu sûr pour un nom de fichier : lettres, chiffres, `_` et `-`, le reste devient `_`.
pub fn safe_id(id: &str) -> String {
    let s: String = id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    if s.is_empty() {
        "_".into()
    } else {
        s
    }
}

/// La clé du tunnel d'un profil Escouade : son nom en minuscules, sûr pour un nom de dossier (`tunnels/<clé>/run.sh`, le chemin que les
/// agents connaissent) ; à défaut de nom, son identifiant.
pub fn tunnel_key(name: &str, profile_id: &str) -> String {
    let n = name.trim();
    // En minuscules : « Tini » et « tini » donnent le même chemin (`tunnels/tini/run.sh`), celui que les agents connaissent.
    safe_id(if n.is_empty() { profile_id } else { n }).to_ascii_lowercase()
}

/// Le fichier `identifiants` d'un profil de repli : l'identifiant, le mot de passe, puis la graine TOTP (facultative), une
/// ligne chacun.
pub fn parse_credentials(text: &str) -> Option<(String, String, Option<String>)> {
    let mut lines = text.lines().map(|l| l.trim_end_matches('\r'));
    let login = lines.next()?.trim().to_string();
    let password = lines.next()?.to_string();
    let seed = lines.next().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    (!login.is_empty() && !password.is_empty()).then_some((login, password, seed))
}

/// Ce que l'agent lit dans `.vpn/LISEZMOI.md` quand le tunnel n'a pas pu être monté.
pub fn failure_note(why: &str) -> String {
    format!(
        "# VPN du projet : indisponible\n\n\
Le plugin VPN d'Escouade n'a pas pu monter le tunnel :\n\n> {}\n\n\
Les commandes passées par `.vpn/run.sh` échoueront tant que ce n'est pas réglé. Dis-le à l'utilisateur plutôt que de réessayer.\n",
        why.replace('\n', " ")
    )
}

/// Le statut d'un agent (fait `agent.status`, valeurs d'Escouade : idle, running, waiting, done, error) le dit-il actif ?
/// `waiting` = une demande attend une réponse : l'agent est vivant, on garde le tunnel.
pub fn is_active_status(status: &str) -> bool {
    matches!(status.trim().to_ascii_lowercase().as_str(), "running" | "waiting")
}

/// Le réglage `idle_minutes` (nombre ou texte) : 15 quand il manque ou est illisible, 0 pour désactiver, au plus 24 h.
pub fn parse_minutes(v: &serde_json::Value) -> u64 {
    let n = match v {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::String(s) => s.trim().replace(',', ".").parse::<f64>().ok(),
        _ => None,
    };
    match n {
        Some(x) if x >= 0.0 => (x.round() as u64).min(1440),
        _ => 15,
    }
}

/// Le fichier d'identifiants d'OpenVPN (`--auth-user-pass`) : l'identifiant, puis le mot de passe suivi du code TOTP
/// (c'est ainsi que le serveur le demande). Une fin de ligne ou un retour chariot dans un champ est retiré : ils
/// décaleraient les lignes du fichier.
pub fn auth_file(login: &str, password: &str, code: &str) -> String {
    let clean = |s: &str| s.replace(['\r', '\n'], "");
    format!("{}\n{}{}\n", clean(login), clean(password), code)
}

/// Ce que dit une ligne du journal d'OpenVPN.
#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    /// Le tunnel est monté.
    Up,
    /// Le serveur a refusé l'identifiant, le mot de passe ou le code.
    AuthFailed,
    /// OpenVPN abandonne.
    Fatal(String),
    Other,
}

pub fn classify(line: &str) -> Line {
    if line.contains("Initialization Sequence Completed") {
        Line::Up
    } else if line.contains("AUTH_FAILED") || line.contains("auth-failure") {
        Line::AuthFailed
    } else if line.contains("Exiting due to fatal error") || line.contains("Options error") {
        Line::Fatal(line.trim().to_string())
    } else {
        Line::Other
    }
}

/// Le numéro de processus écrit par `openvpn --writepid`.
pub fn parse_pid(text: &str) -> Option<u32> {
    text.trim().parse::<u32>().ok().filter(|p| *p > 1)
}

/// Le script que l'agent lance pour atteindre le VPN : il attend que le tunnel soit monté (le fichier d'état dit
/// `up <pid>`), puis exécute la commande DANS l'espace réseau du projet. Aucun secret dedans.
pub fn run_script(state_path: &str) -> String {
    let q = state_path.replace('\'', "'\\''");
    format!(
        r#"#!/bin/sh
# Généré par le plugin VPN d'Escouade : ne pas modifier, il est réécrit à chaque connexion.
# Usage : sh <ce script> <commande> [arguments]   (ex. : sh run.sh ssh ia uptime)
# Si le tunnel est coupé (inactivité…), le script demande au plugin de le remonter (fichier `want`) et attend.
STATE='{q}'
DIR=$(dirname "$STATE")
i=0
while [ "$i" -lt 90 ]; do
  s=$(cat "$STATE" 2>/dev/null)
  case "$s" in
    up\ *)
      p=${{s#up }}
      [ "$(cat "/proc/$p/comm" 2>/dev/null)" = openvpn ] && break
      # état « up » périmé (openvpn n'existe plus : plugin rechargé, machine relancée) : même chose qu'un tunnel coupé
      if [ $((i % 20)) -eq 0 ]; then date +%s > "$DIR/want" 2>/dev/null; fi
      ;;
    failed*) echo "VPN : $s" >&2; exit 1 ;;
    starting*) ;;
    *)
      # coupé, arrêté ou inconnu : demander un montage (l'heure sert au code TOTP), puis le redemander toutes les 20 s
      if [ $((i % 20)) -eq 0 ]; then date +%s > "$DIR/want" 2>/dev/null; fi
      ;;
  esac
  i=$((i + 1)); sleep 1
done
case "$s" in up\ *) ;; *) echo "VPN : le tunnel n'est pas monté (état : ${{s:-inconnu}})" >&2; exit 1 ;; esac
pid=${{s#up }}
# Le numéro doit encore être celui d'openvpn : un numéro réutilisé par un autre processus ne doit pas être « entré ».
[ "$(cat "/proc/$pid/comm" 2>/dev/null)" = openvpn ] || {{ echo "VPN : le tunnel s'est arrêté" >&2; exit 1; }}
[ "$#" -gt 0 ] || {{ echo "Usage : sh run.sh <commande> [arguments]" >&2; exit 2; }}
# Usage réel : tant que ce script vit, le plugin ne coupe pas le tunnel (un déploiement long ne doit pas être coupé).
date +%s > "$DIR/last_use" 2>/dev/null
me=$$
( while kill -0 "$me" 2>/dev/null; do sleep 20; date +%s > "$DIR/last_use" 2>/dev/null; done ) >/dev/null 2>&1 &
exec nsenter --preserve-credentials -U -n -t "$pid" "$@"
"#
    )
}

/// Les tunnels connus, une ligne `clé<TAB>projet` chacune (fichier `tunnels/index`).
pub fn build_index(known: &std::collections::HashMap<String, String>) -> String {
    let mut v: Vec<_> = known.iter().collect();
    v.sort();
    v.iter().map(|(k, p)| format!("{k}\t{p}\n")).collect()
}

/// Relit `build_index` ; ignore toute ligne mal formée ou dont la clé n'est pas un nom sûr.
pub fn parse_index(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let (k, p) = l.split_once('\t')?;
            let ok = !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.') && !k.contains("..");
            (ok && !p.is_empty()).then(|| (k.to_string(), p.to_string()))
        })
        .collect()
}

/// Le texte laissé à l'agent (`LISEZMOI.md`, à côté de `run.sh`).
pub fn agent_note(profile: &str, run_path: &str) -> String {
    format!(
        "# VPN du projet\n\n\
Ce projet est relié à un VPN (profil {profile}) par le plugin VPN d'Escouade. Le tunnel n'existe que pour ce projet : \
les commandes lancées normalement ne le voient pas.\n\n\
Pour atteindre un serveur derrière le VPN, fais passer la commande par le script :\n\n\
```\nsh {run_path} ssh mon-serveur uptime\nsh {run_path} curl -sS http://10.0.0.1/\n```\n\n\
Le script attend que le tunnel soit monté, puis exécute la commande dans son espace réseau.\n\n\
## Piège : SSH, scp et rsync\n\n\
Dans cet espace réseau, le système présente ton utilisateur comme « root » : ssh cherche `/root/.ssh`, et n'y trouve ni \
`~/.ssh/config` (les alias ne sont pas reconnus) ni les clés ni `known_hosts`. Donne tout en explicite, avec des chemins \
absolus sous ton dossier personnel (pas d'alias, pas de `~` dans un fichier de configuration) :\n\n\
```\nsh {run_path} ssh -F /dev/null -o BatchMode=yes -o IdentitiesOnly=yes -i /home/<toi>/.ssh/<clé> \\\n  -o UserKnownHostsFile=/home/<toi>/.ssh/known_hosts <utilisateur>@<adresse IP> <commande>\n```\n\n\
Les mêmes options valent pour scp et rsync.\n"
    )
}

/// Un échec qui ne se règle pas en réessayant (identifiants refusés, profil incomplet, configuration invalide) : jamais retenté
/// seul, pour ne pas faire verrouiller le compte VPN. Tout le reste (délai, réseau, DNS, openvpn arrêté) est passager.
pub fn is_permanent_failure(why: &str) -> bool {
    let w = why.to_lowercase();
    let passager = ["délai dépassé", "a été arrêté", "s'est arrêté", "resolve", "timed out", "unreachable", "connection refused", "network"];
    if passager.iter().any(|p| w.contains(p)) {
        return false;
    }
    true
}
