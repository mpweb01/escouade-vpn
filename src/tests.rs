//! Les tests : la logique pure, puis le plugin sur les lignes qu'Escouade lui envoie, en mémoire.

use super::Vpn;
use crate::pure::*;
use escouade_plugin_kit::serve::serve_on;
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};

fn play(messages: &[Value]) -> Vec<Value> {
    let input: String = messages.iter().map(|m| format!("{m}\n")).collect();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        let (output, written) = tokio::io::duplex(64 * 1024);
        serve_on(Arc::new(Vpn::default()), input.as_bytes(), output).await.unwrap();
        let mut lines = BufReader::new(written).lines();
        let mut read = Vec::new();
        while let Some(line) = lines.next_line().await.unwrap() {
            read.push(serde_json::from_str(&line).unwrap());
        }
        read
    })
}

fn call(method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })
}

#[test]
fn totp_suit_les_vecteurs_de_la_rfc_6238() {
    // Graine « 12345678901234567890 » de la RFC, en base32 ; à T=59 s le code à 8 chiffres est 94287082.
    let key = base32_decode("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ").unwrap();
    assert_eq!(key, b"12345678901234567890");
    assert_eq!(totp(&key, 59, 8), "94287082");
    assert_eq!(totp(&key, 1111111109, 8), "07081804");
    assert_eq!(totp(&key, 2000000000, 8), "69279037");
    assert_eq!(totp(&key, 59, 6), "287082");
}

#[test]
fn sha1_suit_les_vecteurs_de_la_rfc_3174() {
    let hex = |d: [u8; 20]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
    assert_eq!(hex(super::pure::sha1_for_tests(b"abc")), "a9993e364706816aba3e25717850c26c9cd0d89d");
    assert_eq!(hex(super::pure::sha1_for_tests(b"")), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
}

#[test]
fn la_graine_base32_tolere_espaces_minuscules_et_remplissage() {
    assert_eq!(base32_decode("gezd gnbv GY3T QOJQ==").unwrap(), b"1234567890");
    assert!(base32_decode("pas du base32 !").is_none());
}

#[test]
fn les_dates_rfc3339_donnent_les_secondes_unix() {
    assert_eq!(parse_rfc3339("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(parse_rfc3339("2026-11-16T09:41:06.687Z"), Some(1_794_822_066));
    assert_eq!(parse_rfc3339("2026-11-16T10:41:06+01:00"), Some(1_794_822_066));
    assert_eq!(parse_rfc3339("n'importe quoi"), None);
}

#[test]
fn le_fichier_d_identifiants_colle_le_code_apres_le_mot_de_passe() {
    assert_eq!(auth_file("mick", "s3cret", "123456"), "mick\ns3cret123456\n");
    // Une fin de ligne glissée dans un champ ne décale pas les lignes du fichier.
    assert_eq!(auth_file("mi\nck", "pa\r\nss", ""), "mick\npass\n");
}

#[test]
fn le_journal_d_openvpn_est_lu() {
    assert_eq!(classify("2026 Initialization Sequence Completed"), Line::Up);
    assert_eq!(classify("AUTH: Received control message: AUTH_FAILED"), Line::AuthFailed);
    assert!(matches!(classify("Exiting due to fatal error"), Line::Fatal(_)));
    assert_eq!(classify("TLS: Initial packet from"), Line::Other);
}

#[test]
fn les_identifiants_de_projet_et_de_profil_sont_assainis() {
    assert_eq!(safe_id("../../etc/passwd"), "______etc_passwd");
    assert_eq!(safe_id("abc-12_x"), "abc-12_x");
    assert_eq!(parse_pid("1234\n"), Some(1234));
    assert_eq!(parse_pid(""), None);
}

#[test]
fn le_script_de_l_agent_ne_contient_aucun_secret_et_entre_dans_le_namespace() {
    let s = run_script("/home/x/.escouade/plugin-temp/ai.honore.vpn/p1/state");
    assert!(s.starts_with("#!/bin/sh"));
    assert!(s.contains("nsenter --preserve-credentials -U -n -t \"$pid\" \"$@\""));
    assert!(s.contains("STATE='/home/x/.escouade/plugin-temp/ai.honore.vpn/p1/state'"));
    assert!(!s.contains("password"));
    assert!(s.contains("/comm"), "run.sh doit vérifier que le numéro est bien celui d'openvpn");
}

#[test]
fn il_parle_la_version_1_du_protocole() {
    let hello = play(&[call("initialize", json!({ "protocolVersion": 1 }))]);
    assert_eq!(hello[0]["result"]["protocolVersion"], 1);
}

#[test]
fn une_methode_inconnue_est_refusee() {
    let answer = play(&[call("bench/inconnue", Value::Null)]);
    assert_eq!(answer[0]["error"]["code"], -32601);
}

#[test]
fn un_fait_sans_rapport_ne_fait_rien() {
    let fact = json!({ "jsonrpc": "2.0", "method": "events/fact",
        "params": { "name": "agent.stopped", "project": { "id": "p1", "name": "P" }, "data": {} } });
    // Seul un message de journal est permis (le premier événement d'un projet est noté) : aucune action sur un programme.
    assert!(play(&[fact]).iter().all(|m| m["method"] == "log" || m["method"].is_null()));
}

#[test]
fn la_note_de_panne_est_sur_une_seule_citation() {
    let n = failure_note("ligne 1\nligne 2");
    assert!(n.contains("> ligne 1 ligne 2"));
}

#[test]
fn la_notice_de_l_agent_donne_le_chemin_du_script() {
    let n = agent_note("tini", "/home/x/.escouade/plugin-temp/ai.honore.vpn/p1/run.sh");
    assert!(n.contains("sh /home/x/.escouade/plugin-temp/ai.honore.vpn/p1/run.sh ssh"));
    assert!(n.contains("profil tini"));
    assert!(n.contains("ssh -F /dev/null"), "la notice doit donner la parade au piège SSH");
    assert!(n.contains("UserKnownHostsFile"));
}

#[test]
fn seuls_running_et_waiting_sont_actifs() {
    assert!(is_active_status("running"));
    assert!(is_active_status(" Waiting "));
    for s in ["idle", "done", "error", "", "stopped"] {
        assert!(!is_active_status(s), "{s}");
    }
}

#[test]
fn le_delai_de_coupure_se_lit_en_nombre_ou_en_texte() {
    use serde_json::json;
    assert_eq!(parse_minutes(&json!(10)), 10);
    assert_eq!(parse_minutes(&json!("5")), 5);
    assert_eq!(parse_minutes(&json!(0)), 0);
    assert_eq!(parse_minutes(&json!(null)), 15);
    assert_eq!(parse_minutes(&json!("abc")), 15);
    assert_eq!(parse_minutes(&json!(-3)), 15);
    assert_eq!(parse_minutes(&json!(99999)), 1440);
}


#[test]
fn la_cle_du_tunnel_est_le_nom_du_profil_assaini() {
    assert_eq!(tunnel_key("pilote", "p_1a2b"), "pilote");
    assert_eq!(tunnel_key("  TINI prod ", "x"), "tini_prod");
    assert_eq!(tunnel_key("Tini", "x"), "tini");
    assert_eq!(tunnel_key("../etc", "x"), "___etc");
    // Sans nom, l'identifiant du profil sert de clé.
    assert_eq!(tunnel_key("", "p_1a2b"), "p_1a2b");
    assert_eq!(tunnel_key("   ", "p-9"), "p-9");
}

#[test]
fn le_fichier_identifiants_de_repli_se_lit_en_trois_lignes() {
    assert_eq!(parse_credentials("mick\nsecret\nGEZD\n"), Some(("mick".into(), "secret".into(), Some("GEZD".into()))));
    assert_eq!(parse_credentials("mick\r\nsecret\r\n"), Some(("mick".into(), "secret".into(), None)));
    assert_eq!(parse_credentials("mick\n"), None);
    assert_eq!(parse_credentials("\nsecret\n"), None);
}


#[test]
fn index_aller_retour_et_lignes_mal_formees() {
    let mut m = std::collections::HashMap::new();
    m.insert("honore".to_string(), "proj1".to_string());
    let txt = build_index(&m);
    assert_eq!(parse_index(&txt), vec![("honore".to_string(), "proj1".to_string())]);
    assert!(parse_index("../x\tp\nsans-tab\n\tp\n").is_empty());
}

#[test]
fn script_demande_la_remontee_et_marque_l_usage() {
    let s = run_script("/t/state");
    assert!(s.contains("$DIR/want") && s.contains("$DIR/last_use"));
    assert!(s.contains("failed*)"));
}

#[test]
fn script_redemande_un_tunnel_dont_l_etat_up_est_perime() {
    let s = run_script("/t/state");
    // le cas `up` dont openvpn n'existe plus écrit aussi la demande
    let up = s.split("up\\ *)").nth(1).unwrap().split("failed*)").next().unwrap();
    assert!(up.contains("$DIR/want"));
}

#[test]
fn echecs_definitifs_et_passagers() {
    assert!(is_permanent_failure("identifiant, mot de passe ou code TOTP refusé par le serveur"));
    assert!(is_permanent_failure("profil « x » : le mot de passe n'est pas renseigné(e)"));
    assert!(!is_permanent_failure("délai dépassé : le tunnel n'est pas monté au bout de 60 s"));
    assert!(!is_permanent_failure("openvpn a été arrêté"));
    assert!(!is_permanent_failure("RESOLVE: Cannot resolve host address"));
}
