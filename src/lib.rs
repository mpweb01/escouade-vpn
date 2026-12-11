//! Plugin VPN d'Escouade : relie les agents d'un projet à un VPN OpenVPN, sans root et sans toucher au reste de la machine.
//!
//! Le principe : un espace réseau (namespace) d'utilisateur PAR PROFIL VPN, créé par `unshare -Urn`, qui ne tient que par le
//! processus `openvpn` qui y tourne. `slirp4netns` lui donne un accès sortant en mode utilisateur (de quoi joindre le
//! serveur VPN) ; le tunnel `tun0` n'existe que là-dedans. Les projets qui choisissent le même profil PARTAGENT son tunnel :
//! un compte VPN n'ouvre en général qu'une session, une deuxième chasserait la première. L'agent y fait entrer une commande
//! avec `sh <dossier du plugin>/tunnels/<profil>/run.sh <cmd>`. Tout s'arrête avec le plugin (les programmes meurent avec
//! lui), quand plus aucun agent n'est actif ou quand le dernier projet du profil est fermé.
//!
//! Les profils sont ceux d'Escouade (`contributes.profiles`, Escouade 2.2.5) : l'utilisateur les crée sur la page du plugin
//! (nom, identifiant, mot de passe, graine TOTP, configuration `.ovpn` importée d'un fichier), puis chaque projet choisit le
//! sien dans Réglages › Projets › projet › Plugins. Le même code tourne dans Escouade (module WASM) et sous `cargo test`.

mod pure;

use escouade_plugin_kit::forge::BoxFuture;
use escouade_plugin_kit::serve::{self, Cx, Plugin, Refusal};
use escouade_plugin_kit::time::sleep;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    Openvpn,
    Slirp,
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum Status {
    Starting,
    Up,
    Failed(String),
}

struct Tunnel {
    status: Status,
    /// L'identifiant du profil Escouade que ce tunnel sert (deux profils de même nom ne partagent jamais un tunnel).
    profile: String,
    openvpn: Option<i64>,
    slirp: Option<i64>,
    /// Le fichier d'état que lit `run.sh` (chemin réel, dans le dossier temporaire du plugin).
    state_path: Option<String>,
    /// Une coupure voulue est en cours : la sortie d'openvpn qui suit n'est pas un échec.
    stopping: bool,
}

#[derive(Default)]
struct State {
    tunnels: HashMap<String, Tunnel>,
    procs: HashMap<i64, (String, Role)>,
    /// Ce qu'un programme a dit avant que `proc/spawn` réponde (`proc/out` peut précéder la réponse).
    early: HashMap<i64, Vec<(String, String)>>,
    /// Le tunnel (clé = nom du profil) que chaque projet utilise.
    proj_key: HashMap<String, String>,
    /// Les agents ACTIFS de chaque tunnel (running ou waiting, par id, tous projets confondus), pour couper le tunnel
    /// quand plus aucun ne travaille.
    active: HashMap<String, HashSet<String>>,
    /// Un compteur par tunnel : tout agent qui reprend annule une coupure en attente.
    idle_gen: HashMap<String, u64>,
    /// Les tunnels connus (clé = nom du profil → un projet qui l'utilise) : gardés dans `tunnels/index`, pour que `run.sh`
    /// puisse faire remonter un tunnel même après un rechargement du plugin, sans qu'un événement d'Escouade n'arrive.
    known: HashMap<String, String>,
    /// La dernière demande de `run.sh` traitée, par tunnel (le contenu du fichier `want`).
    last_want: HashMap<String, String>,
    /// L'heure (horloge du plugin) du dernier montage demandé par `run.sh`, par tunnel.
    last_try: HashMap<String, i64>,
    /// Le nom de chaque projet vu (pour le journal) et ceux dont on a déjà dit qu'aucun profil n'est choisi.
    project_names: HashMap<String, String>,
    no_profile: HashSet<String>,
    /// La surveillance des demandes de `run.sh` tourne.
    poller: bool,
}

/// Ce que dit la configuration d'un projet : quel profil, donc quel tunnel.
struct Resolved {
    /// La clé du tunnel : le nom du profil, sûr pour un nom de dossier.
    key: String,
    /// L'identifiant du profil Escouade.
    profile: String,
}

#[derive(Default)]
struct Vpn {
    st: Mutex<State>,
}

impl Plugin for Vpn {
    fn call<'a>(
        &'a self,
        cx: &'a Cx,
        method: &'a str,
        params: Value,
    ) -> BoxFuture<'a, Result<Value, Refusal>> {
        Box::pin(async move {
            match method {
                "events/fact" => {
                    self.fact(cx, &params).await;
                    Ok(Value::Null)
                }
                "proc/out" => {
                    let proc = params["proc"].as_i64().unwrap_or(-1);
                    let data = params["data"].as_str().unwrap_or("").to_string();
                    let stream = params["stream"].as_str().unwrap_or("stdout").to_string();
                    self.output(cx, proc, &stream, &data).await;
                    Ok(Value::Null)
                }
                "proc/exit" => {
                    let proc = params["proc"].as_i64().unwrap_or(-1);
                    self.exited(cx, proc, params["code"].as_i64()).await;
                    Ok(Value::Null)
                }
                other => Err(Refusal::not_found(other)),
            }
        })
    }
}

fn msg(r: Refusal) -> String {
    r.message
}

/// Écrit un fichier sous une racine du plugin ; rend son chemin RÉEL (celui qu'on donne aux programmes).
async fn write_file(cx: &Cx, root: &str, path: &str, text: &str) -> Result<String, String> {
    let params = json!({ "root": root, "path": path, "text": text });
    let r = cx.request("fs/write", params).await.map_err(msg)?;
    Ok(r["path"].as_str().unwrap_or(path).to_string())
}

/// Le texte d'un fichier du dossier temporaire du plugin, ou rien s'il manque.
async fn read_text(cx: &Cx, path: &str) -> Option<String> {
    let v = cx.request("fs/read", json!({ "root": "temp", "path": path })).await.ok()?;
    v["text"].as_str().map(str::to_string)
}

/// Un fichier de repli d'un profil (`profils/<nom>/<fichier>` dans le dossier temporaire du plugin), créé par `vpn-profil` :
/// ce qu'Escouade n'a pas pu garder sans trousseau (même en 2.2.10, le formulaire d'un profil n'offre pas le fichier de repli).
async fn read_fallback(cx: &Cx, key: &str, name: &str) -> Option<String> {
    let path = format!("profils/{key}/{name}");
    match cx.request("fs/read", json!({ "root": "temp", "path": path })).await {
        Ok(v) => v["text"].as_str().map(str::to_string).filter(|t| !t.trim().is_empty()),
        // Un fichier absent est normal ; un refus (droit de lecture, chemin) se voit dans le journal.
        Err(e) => {
            cx.log("debug", &format!("lecture de {path} : {} ({})", e.message, e.code));
            None
        }
    }
}

impl Vpn {
    async fn fact(&self, cx: &Cx, fact: &Value) {
        let name = fact["name"].as_str().unwrap_or("");
        // La surveillance des demandes de `run.sh` démarre au PREMIER événement, quel qu'il soit (`app.started`, la fin d'un
        // tour…), et tourne tant que le plugin vit. Lancée à part : elle ne retarde pas le traitement de cet événement.
        // (sous `cargo test` la boucle sans fin bloquerait le test qui appelle `fact`)
        let start_poll = !cfg!(test) && !std::mem::replace(&mut self.st.lock().poller, true);
        let Some(project) = fact["project"]["id"].as_str() else {
            if start_poll {
                self.poll_loop(cx).await;
            }
            return;
        };
        let at = fact["at"].as_str().and_then(pure::parse_rfc3339);
        let agent = fact["agent"]["id"].as_str();
        if let Some(pname) = fact["project"]["name"].as_str() {
            let first = self.st.lock().project_names.insert(project.to_string(), pname.to_string()).is_none();
            if first {
                cx.log("info", &format!("projet « {pname} » : premier événement reçu ({name})"));
            }
        }
        match name {
            "agent.created" => {
                self.connect(cx, project, at).await;
                // Un agent qui n'a encore rien fait n'est pas « actif » : si aucun ne travaille, le délai de coupure court.
                self.maybe_idle(cx, project).await;
            }
            // Statuts d'Escouade : idle, running, waiting (une demande attend une réponse), done, error. « Actif » =
            // running ou waiting. Un agent qui reprend après une coupure remonte le tunnel (il n'est pas recréé).
            "agent.status" => {
                let status = fact["data"]["status"].as_str().unwrap_or("");
                cx.log("debug", &format!("agent.status {} : {status}", agent.unwrap_or("?")));
                if pure::is_active_status(status) {
                    // Seulement si le tunnel du projet n'existe plus (coupé par nous, ou arrêté après avoir été monté) ;
                    // un tunnel en ÉCHEC (identifiants, config) ne se retente qu'à la création d'un agent, jamais en boucle.
                    let needs = {
                        let st = self.st.lock();
                        st.proj_key.get(project).map_or(true, |k| !st.tunnels.contains_key(k))
                    };
                    if needs {
                        self.connect(cx, project, at).await;
                    }
                    self.mark_active(project, agent);
                } else {
                    self.mark_inactive(project, agent);
                    self.maybe_idle(cx, project).await;
                }
            }
            // `agent.stopped` : l'agent est ARCHIVÉ ou SUPPRIMÉ (pas simplement inactif).
            "agent.stopped" => {
                self.mark_inactive(project, agent);
                self.maybe_idle(cx, project).await;
            }
            "project.closed" => {
                // Le tunnel n'est coupé que si plus aucun autre projet ouvert n'utilise ce profil.
                let (key, shared) = {
                    let mut st = self.st.lock();
                    let key = st.proj_key.remove(project);
                    let shared = key.as_ref().map_or(false, |k| st.proj_key.values().any(|v| v == k));
                    (key, shared)
                };
                if let (Some(key), false) = (key, shared) {
                    self.teardown(cx, &key, "projet fermé").await;
                }
            }
            _ => {}
        }
        // L'événement est traité d'abord ; la boucle (sans fin) tourne ensuite dans cette tâche.
        if start_poll {
            self.poll_loop(cx).await;
        }
    }

    /// Un agent d'un projet du tunnel travaille : une coupure en attente est annulée.
    fn mark_active(&self, project: &str, agent: Option<&str>) {
        let mut st = self.st.lock();
        let Some(key) = st.proj_key.get(project).cloned() else { return };
        *st.idle_gen.entry(key.clone()).or_default() += 1;
        if let Some(a) = agent {
            st.active.entry(key).or_default().insert(a.to_string());
        }
    }

    fn mark_inactive(&self, project: &str, agent: Option<&str>) {
        let mut st = self.st.lock();
        let Some(key) = st.proj_key.get(project).cloned() else { return };
        if let (Some(a), Some(set)) = (agent, st.active.get_mut(&key)) {
            set.remove(a);
        }
    }

    /// Quand plus aucun agent actif n'utilise le tunnel, il est coupé après le délai du réglage `idle_minutes` du projet
    /// (15 par défaut ; 0 : jamais), sauf si un agent reprend entre-temps (le compteur change) ou si `run.sh` s'en est servi
    /// pendant l'attente (son fichier `last_use` a changé : un déploiement ou un `ssh` long ne se coupe pas).
    async fn maybe_idle(&self, cx: &Cx, project: &str) {
        loop {
            let (key, generation) = {
                let mut st = self.st.lock();
                let Some(key) = st.proj_key.get(project).cloned() else { return };
                if st.active.get(&key).map_or(false, |s| !s.is_empty()) || !st.tunnels.contains_key(&key) {
                    return;
                }
                let g = st.idle_gen.entry(key.clone()).or_default();
                *g += 1;
                let g = *g;
                (key, g)
            };
            let minutes = match cx.settings(Some(project)).await {
                Ok(s) => pure::parse_minutes(s.get("idle_minutes").unwrap_or(&Value::Null)),
                Err(_) => 15,
            };
            if minutes == 0 {
                return;
            }
            let used = format!("tunnels/{key}/last_use");
            let before = read_text(cx, &used).await;
            cx.log("info", &format!("VPN « {key} » : aucun agent actif, coupure dans {minutes} min si aucun ne reprend"));
            sleep(Duration::from_secs(minutes * 60)).await;
            let still = {
                let st = self.st.lock();
                st.idle_gen.get(&key) == Some(&generation) && st.active.get(&key).map_or(true, |s| s.is_empty())
            };
            if !still {
                return;
            }
            if read_text(cx, &used).await != before {
                cx.log("info", &format!("VPN « {key} » : encore utilisé par `run.sh`, coupure repoussée"));
                continue;
            }
            self.teardown(cx, &key, &format!("aucun agent actif depuis {minutes} min")).await;
            return;
        }
    }

    /// La surveillance des demandes de `run.sh` : quand un agent l'appelle et que le tunnel est coupé, le script écrit une
    /// demande (`want`) et attend ; on la voit ici et on remonte le tunnel. Elle ne dépend d'AUCUN événement d'Escouade.
    async fn poll_loop(&self, cx: &Cx) {
        // Les tunnels connus d'avant un rechargement, et les anciennes demandes effacées (`run.sh` les réécrit toutes les 20 s).
        if let Some(text) = read_text(cx, "tunnels/index").await {
            let mut st = self.st.lock();
            for (k, p) in pure::parse_index(&text) {
                st.known.entry(k).or_insert(p);
            }
        }
        let keys: Vec<String> = self.st.lock().known.keys().cloned().collect();
        for k in keys {
            let _ = write_file(cx, "temp", &format!("tunnels/{k}/want"), "").await;
            // Les programmes d'un tunnel meurent avec le plugin : après un rechargement, un état « up » d'avant est périmé.
            // On l'écrit « stopped » et on réécrit `run.sh` (un ancien script ne saurait pas demander le remontage).
            let alive = self.st.lock().tunnels.contains_key(&k);
            if !alive {
                if let Ok(state) = write_file(cx, "temp", &format!("tunnels/{k}/state"), "stopped: plugin rechargé").await {
                    let _ = write_file(cx, "temp", &format!("tunnels/{k}/run.sh"), &pure::run_script(&state)).await;
                }
            }
        }
        loop {
            sleep(Duration::from_secs(5)).await;
            // L'index est relu à chaque tour (fusion) : un tunnel ajouté depuis un autre chemin n'est jamais oublié.
            if let Some(text) = read_text(cx, "tunnels/index").await {
                let mut st = self.st.lock();
                for (k, p) in pure::parse_index(&text) {
                    st.known.entry(k).or_insert(p);
                }
            }
            let known: Vec<(String, String)> = self.st.lock().known.iter().map(|(k, p)| (k.clone(), p.clone())).collect();
            for (key, project) in known {
                // Un tunnel en échec (identifiants refusés…) n'est PAS retenté par une demande de `run.sh` : il attend un
                // événement d'Escouade ou un arrêt volontaire, sinon des essais en boucle feraient verrouiller le compte VPN.
                let busy = self
                    .st
                    .lock()
                    .tunnels
                    .get(&key)
                    .map_or(false, |t| matches!(t.status, Status::Starting | Status::Up | Status::Failed(_)));
                if busy {
                    continue;
                }
                let Some(want) = read_text(cx, &format!("tunnels/{key}/want")).await else { continue };
                let want = want.trim().to_string();
                if want.is_empty() {
                    continue;
                }
                let fresh = {
                    let mut st = self.st.lock();
                    if st.last_want.get(&key) == Some(&want) {
                        false
                    } else {
                        st.last_want.insert(key.clone(), want.clone());
                        true
                    }
                };
                if !fresh {
                    continue;
                }
                // Au plus un essai par minute et par tunnel : une panne qui dure ne fait pas marteler le serveur VPN.
                let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
                {
                    let mut st = self.st.lock();
                    if clock > 0 && st.last_try.get(&key).map_or(false, |t| clock - t < 60) {
                        continue;
                    }
                    st.last_try.insert(key.clone(), clock);
                }
                // L'heure du code TOTP vient de l'horloge du plugin ; le contenu de `want` (écrit par un agent) n'est qu'un
                // repli si l'horloge est illisible, et seulement s'il est plausible (même ordre que l'horloge de l'hôte n'est pas
                // connu ici : on refuse ce qui est avant 2024).
                let own = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .ok()
                    .map(|d| d.as_secs() as i64)
                    .filter(|t| *t > 1_704_067_200);
                let Some(secs) = own.or_else(|| want.parse::<i64>().ok().filter(|t| *t > 1_704_067_200)) else { continue };
                cx.log("info", &format!("VPN « {key} » : demandé par `run.sh`, montage"));
                self.connect(cx, &project, Some(secs)).await;
            }
        }
    }

    /// Garde la liste des tunnels connus (clé → un projet) dans `tunnels/index`.
    async fn write_index(&self, cx: &Cx) {
        // On FUSIONNE avec le fichier : sinon un montage fait juste après un rechargement (avant que la boucle n'ait relu
        // l'index) l'écrasait avec ce seul tunnel, et les autres n'étaient plus jamais remontés par `run.sh` (vu le 11/12).
        if let Some(text) = read_text(cx, "tunnels/index").await {
            let mut st = self.st.lock();
            for (k, p) in pure::parse_index(&text) {
                st.known.entry(k).or_insert(p);
            }
        }
        let text = pure::build_index(&self.st.lock().known);
        let _ = write_file(cx, "temp", "tunnels/index", &text).await;
    }

    /// Le profil que le projet a choisi (réglage `profile`, de portée projet) : `Ok(None)` s'il n'en a choisi aucun, donc
    /// pas de VPN pour ce projet. Seul l'utilisateur le choisit (jamais un `.escouade.yml`).
    async fn resolve(&self, cx: &Cx, project: &str) -> Result<Option<Resolved>, String> {
        let Some(profile) = cx.profile_of(project, "profile").await.map_err(msg)? else {
            return Ok(None);
        };
        let fields = cx
            .profile("vpn", &profile)
            .await
            .map_err(msg)?
            .ok_or_else(|| "le profil choisi n'existe plus".to_string())?;
        let name = fields["name"].as_str().unwrap_or("");
        Ok(Some(Resolved { key: pure::tunnel_key(name, &profile), profile }))
    }

    /// Monte le tunnel du profil du projet s'il le faut (les projets du même profil le partagent), puis laisse le script
    /// d'entrée dans le dossier du plugin (Escouade ne donne pas au plugin la clé de l'agent : il ne peut pas écrire dans
    /// son dossier).
    async fn connect(&self, cx: &Cx, project: &str, now: Option<i64>) {
        let r = match self.resolve(cx, project).await {
            Ok(Some(r)) => r,
            Ok(None) => {
                // Pas de profil choisi : rien à faire, et rien à garder. On le dit UNE fois par projet dans le journal.
                let (first, pname) = {
                    let mut st = self.st.lock();
                    st.proj_key.remove(project);
                    (st.no_profile.insert(project.to_string()), st.project_names.get(project).cloned())
                };
                if first {
                    cx.log(
                        "info",
                        &format!("projet « {} » : aucun profil VPN choisi (Réglages › Projets › Plugins)", pname.as_deref().unwrap_or(project)),
                    );
                }
                return;
            }
            Err(e) => {
                cx.log("error", &format!("VPN du projet {project} : {e}"));
                return;
            }
        };
        let key = r.key.clone();
        // Une seule connexion à la fois par tunnel : on réserve la place avant d'attendre quoi que ce soit.
        let reuse = {
            let mut st = self.st.lock();
            if st.tunnels.get(&key).map_or(false, |t| t.profile != r.profile) {
                drop(st);
                cx.log(
                    "error",
                    &format!("VPN « {key} » : deux profils portent ce nom, donne-leur des noms différents"),
                );
                return;
            }
            st.proj_key.insert(project.to_string(), key.clone());
            st.known.insert(key.clone(), project.to_string());
            st.no_profile.remove(project);
            match st.tunnels.get(&key).map(|t| t.status.clone()) {
                Some(Status::Starting) => return,
                Some(Status::Up) => true,
                _ => {
                    st.tunnels.insert(
                        key.clone(),
                        Tunnel {
                            status: Status::Starting,
                            profile: r.profile.clone(),
                            openvpn: None,
                            slirp: None,
                            state_path: None,
                            stopping: false,
                        },
                    );
                    false
                }
            }
        };
        self.write_index(cx).await;
        if !reuse {
            if let Err(e) = self.start(cx, &r, now).await {
                cx.log("error", &format!("VPN « {key} » : {e}"));
                self.fail(cx, &key, &e).await;
                // L'agent doit savoir pourquoi `run.sh` n'existe pas ou échoue.
                let _ = write_file(cx, "temp", &format!("tunnels/{key}/LISEZMOI.md"), &pure::failure_note(&e)).await;
                return;
            }
        }
        match self.leave_script(cx, &key).await {
            Ok(run) => cx.log("info", &format!("VPN « {key} » : pour atteindre le VPN, `sh {run} <commande>`")),
            Err(e) => cx.log("warn", &format!("VPN : script non déposé ({e})")),
        }
    }

    /// Les étapes qui montent le tunnel d'un profil.
    async fn start(&self, cx: &Cx, r: &Resolved, now: Option<i64>) -> Result<(), String> {
        let key = r.key.as_str();

        // Les champs du profil (l'identifiant) et ses secrets (mot de passe, graine TOTP, configuration .ovpn). Escouade
        // d'abord ; ce qu'elle n'a pas gardé (pas de trousseau) vient des fichiers de repli de `vpn-profil`.
        let fields = cx
            .profile("vpn", &r.profile)
            .await
            .map_err(msg)?
            .ok_or_else(|| "le profil choisi n'existe plus".to_string())?;
        let secret = |k: &'static str| async move {
            cx.secret_of(&r.profile, k).await.map(|v| v.filter(|s| !s.is_empty()))
        };
        let (mut login, mut password, mut seed) = (
            fields["login"].as_str().unwrap_or("").trim().to_string(),
            secret("password").await.map_err(msg)?,
            secret("totp").await.map_err(msg)?,
        );
        let mut ovpn = secret("ovpn").await.map_err(msg)?;
        if ovpn.is_none() {
            ovpn = read_fallback(cx, key, "client.ovpn").await;
        }
        if password.is_none() || login.is_empty() {
            if let Some((l, p, t)) = read_fallback(cx, key, "identifiants").await.and_then(|t| pure::parse_credentials(&t)) {
                if login.is_empty() {
                    login = l;
                }
                if password.is_none() {
                    password = Some(p);
                    // La graine va avec le mot de passe du fichier ; une graine d'Escouade, si elle existe, passe devant.
                    seed = seed.or(t);
                }
            }
        }
        let missing = |what: &str| {
            format!(
                "profil « {key} » : {what} n'est pas renseigné(e). Sans trousseau, Escouade ne garde pas les secrets d'un profil : crée les fichiers avec `vpn-profil {key} <fichier.ovpn>`"
            )
        };
        if login.is_empty() {
            return Err(missing("l'identifiant"));
        }
        let ovpn = ovpn.ok_or_else(|| missing("la configuration .ovpn"))?;
        let password = password.ok_or_else(|| missing("le mot de passe"))?;

        // Le code TOTP, le plus tard possible (il ne vaut que 30 s) ; l'heure vient du fait qui a tout déclenché.
        let code = match seed {
            None => String::new(),
            Some(seed) => {
                let k = pure::base32_decode(&seed)
                    .ok_or_else(|| format!("profil « {key} » : la graine TOTP n'est pas du base32"))?;
                let now = now.ok_or("heure de la demande illisible")?;
                pure::totp(&k, now.max(0) as u64, 6)
            }
        };

        // Les fichiers, dans le dossier temporaire du plugin : `{path:temp}` en reçoit le chemin RELATIF, que l'hôte
        // résout, vérifie (un fichier qui reste sous cette racine) et passe en absolu au programme.
        let dir = format!("tunnels/{key}");
        let (rel_ovpn, rel_auth, rel_pid) =
            (format!("{dir}/client.ovpn"), format!("{dir}/auth"), format!("{dir}/openvpn.pid"));
        write_file(cx, "temp", &rel_ovpn, &ovpn).await?;
        write_file(cx, "temp", &rel_auth, &pure::auth_file(&login, &password, &code)).await?;
        write_file(cx, "temp", &rel_pid, "").await?;
        let state_path = write_file(cx, "temp", &format!("{dir}/state"), "starting").await?;
        if let Some(t) = self.st.lock().tunnels.get_mut(key) {
            t.state_path = Some(state_path);
        }

        // 1. L'espace réseau, tenu par openvpn lui-même (unshare exécute openvpn à sa place : même numéro de processus).
        //    `--script-security 1` après `--config` : OpenVPN garde la dernière valeur, ce qui interdit les scripts que
        //    demanderait la configuration.
        let (openvpn, pid) = cx
            .spawn_typed(json!({
                "command": "unshare",
                "args": ["-Urn", "openvpn", "--config", rel_ovpn, "--script-security", "1",
                         "--auth-user-pass", rel_auth, "--auth-nocache", "--writepid", rel_pid, "--verb", "3"],
            }))
            .await
            .map_err(|e| format!("impossible de lancer openvpn : {} (est-il installé ? Escouade limite le nombre de programmes du plugin)", e.message))?;
        self.register(cx, key, openvpn as i64, Role::Openvpn).await;

        // 2. Attendre qu'openvpn soit EXÉCUTÉ dans son nouvel espace réseau : il écrit alors son numéro de processus. Sans
        //    cette garde, slirp4netns pourrait s'attacher à `unshare` avant qu'il ne quitte le réseau de la machine.
        let mut written = None;
        for _ in 0..60 {
            if let Some(Status::Failed(e)) = self.status(key) {
                return Err(e);
            }
            if let Ok(v) = cx.request("fs/read", json!({ "root": "temp", "path": rel_pid })).await {
                written = v["text"].as_str().and_then(pure::parse_pid);
                if written.is_some() {
                    break;
                }
            }
            sleep(Duration::from_millis(250)).await;
        }
        let written = written.ok_or("openvpn n'a pas démarré (pas de numéro de processus)")?;
        if written != pid {
            return Err(format!("numéro de processus inattendu ({written} au lieu de {pid})"));
        }
        // OpenVPN a lu sa configuration (clé privée du client comprise) avant d'écrire son pid, et ne la relit pas : on la
        // vide tout de suite. Le fichier d'identifiants, lui, est lu plus tard, au début de l'authentification : il reste.
        let _ = write_file(cx, "temp", &rel_ovpn, "").await;

        // 3. L'accès sortant du namespace, pour joindre le serveur VPN.
        let (slirp, _) = cx
            .spawn_typed(json!({
                "command": "slirp4netns",
                "args": ["--configure", "--mtu=65520", "--disable-host-loopback", pid.to_string(), "tap0"],
            }))
            .await
            .map_err(|e| format!("impossible de lancer slirp4netns : {} (est-il installé ?)", e.message))?;
        self.register(cx, key, slirp as i64, Role::Slirp).await;

        // 4. On attend que le tunnel soit monté.
        for _ in 0..120 {
            match self.status(key) {
                Some(Status::Up) => {
                    // Les identifiants et la configuration (qui porte la clé privée du client) ne servent plus : OpenVPN
                    // les a lus au démarrage et ne relit que le fichier d'identifiants, qui est vide d'office. On vide les deux.
                    let _ = write_file(cx, "temp", &rel_auth, "").await;
                    let _ = write_file(cx, "temp", &rel_ovpn, "").await;
                    let _ = write_file(cx, "temp", &format!("{dir}/state"), &format!("up {pid}")).await;
                    cx.log("info", &format!("VPN « {key} » : tunnel monté"));
                    return Ok(());
                }
                Some(Status::Failed(e)) => return Err(e),
                _ => {}
            }
            sleep(Duration::from_millis(500)).await;
        }
        Err("délai dépassé : le tunnel n'est pas monté au bout de 60 s".into())
    }

    fn status(&self, key: &str) -> Option<Status> {
        self.st.lock().tunnels.get(key).map(|t| t.status.clone())
    }

    /// Enregistre un programme lancé, et rejoue ce qu'il a déjà dit.
    async fn register(&self, cx: &Cx, key: &str, proc: i64, role: Role) {
        let early = {
            let mut st = self.st.lock();
            st.procs.insert(proc, (key.to_string(), role));
            if let Some(t) = st.tunnels.get_mut(key) {
                match role {
                    Role::Openvpn => t.openvpn = Some(proc),
                    Role::Slirp => t.slirp = Some(proc),
                }
            }
            st.early.remove(&proc).unwrap_or_default()
        };
        for (stream, data) in early {
            self.output(cx, proc, &stream, &data).await;
        }
    }

    async fn output(&self, cx: &Cx, proc: i64, stream: &str, data: &str) {
        let known = {
            let mut st = self.st.lock();
            match st.procs.get(&proc).cloned() {
                Some(k) => Some(k),
                None => {
                    st.early.entry(proc).or_default().push((stream.to_string(), data.to_string()));
                    None
                }
            }
        };
        let Some((key, role)) = known else { return };
        for line in data.lines() {
            match role {
                Role::Slirp => cx.log("debug", &format!("slirp4netns : {}", line.trim())),
                Role::Openvpn => {
                    cx.log("debug", &format!("openvpn : {}", line.trim()));
                    let verdict = match pure::classify(line) {
                        pure::Line::Up => Some(Status::Up),
                        pure::Line::AuthFailed => {
                            Some(Status::Failed("identifiant, mot de passe ou code TOTP refusé par le serveur".into()))
                        }
                        pure::Line::Fatal(l) => Some(Status::Failed(l)),
                        pure::Line::Other => None,
                    };
                    if let Some(v) = verdict {
                        let mut st = self.st.lock();
                        if let Some(t) = st.tunnels.get_mut(&key) {
                            // Un tunnel monté ne redevient pas « en cours » ; un échec l'emporte sur l'attente ; le PREMIER échec
                            // constaté est gardé (un refus d'identifiants n'est pas remplacé par la ligne fatale qui le suit).
                            if !matches!(t.status, Status::Failed(_)) && (t.status == Status::Starting || matches!(v, Status::Failed(_))) {
                                t.status = v;
                            }
                        }
                    }
                }
            }
        }
    }

    async fn exited(&self, cx: &Cx, proc: i64, code: Option<i64>) {
        let known = {
            let mut st = self.st.lock();
            st.early.remove(&proc);
            st.procs.remove(&proc)
        };
        let Some((key, role)) = known else { return };
        if role != Role::Openvpn {
            return;
        }
        let (was_up, stopping, present) = {
            let st = self.st.lock();
            let t = st.tunnels.get(&key);
            (t.map_or(false, |t| t.status == Status::Up), t.map_or(false, |t| t.stopping), t.is_some())
        };
        let why = match code {
            Some(c) => format!("openvpn s'est arrêté (code {c})"),
            None => "openvpn a été arrêté".to_string(),
        };
        // Une coupure voulue (ou déjà terminée) : `teardown` s'en occupe et a déjà écrit l'état « stopped ».
        if stopping || !present {
            cx.log("info", &format!("VPN « {key} » : {why} (coupure voulue)"));
            return;
        }
        cx.log(if was_up { "info" } else { "error" }, &format!("VPN « {key} » : {why}"));
        // D'abord l'état (fichier d'état, arrêt de slirp4netns), ENSUITE le retrait : l'inverse laissait `up <pid>`.
        // Un tunnel qui tombait après avoir été monté est « stopped » : `run.sh` le fait remonter. Un échec au montage
        // (identifiants refusés…) reste « failed » : on ne le retente pas en boucle.
        if was_up {
            self.fail_as(cx, &key, &why, "stopped").await;
            self.st.lock().tunnels.remove(&key);
        } else {
            // Pendant le montage : un échec DÉJÀ constaté (identifiants refusés lus dans le journal d'openvpn…) garde son motif
            // et sa classe ; sinon la sortie d'openvpn qui suit un refus (« openvpn s'est arrêté ») passerait pour une panne
            // passagère et serait retentée : risque de verrouiller le compte VPN (revue de sécurité de la 0.2.6).
            let earlier = match self.status(&key) {
                Some(Status::Failed(e)) => Some(e),
                _ => None,
            };
            let reason = earlier.unwrap_or(why);
            self.fail_as(cx, &key, &reason, if pure::is_permanent_failure(&reason) { "failed" } else { "stopped" }).await;
        }
    }

    /// Marque l'échec, le dit dans le fichier d'état (que lit `run.sh`) et arrête ce qui reste.
    /// Un échec définitif reste « failed » (jamais retenté seul) ; un échec passager (réseau, délai) devient « stopped » et
    /// le tunnel est retiré : `run.sh` pourra en redemander un, au plus une fois par minute (voir `poll_loop`).
    async fn fail(&self, cx: &Cx, key: &str, why: &str) {
        if pure::is_permanent_failure(why) {
            self.fail_as(cx, key, why, "failed").await;
        } else {
            self.fail_as(cx, key, &format!("{why} (panne passagère : nouvel essai au prochain `run.sh`)"), "stopped").await;
            self.st.lock().tunnels.remove(key);
        }
    }

    /// Le fichier d'état dit « failed: … » (échec : `run.sh` ne demande pas de remontée) ou « stopped: … » (coupure ou arrêt :
    /// `run.sh` demande au plugin de remonter le tunnel).
    async fn fail_as(&self, cx: &Cx, key: &str, why: &str, kind: &str) {
        let procs = {
            let mut st = self.st.lock();
            let mut procs = Vec::new();
            if let Some(t) = st.tunnels.get_mut(key) {
                t.status = Status::Failed(why.to_string());
                procs.extend(t.openvpn.take());
                procs.extend(t.slirp.take());
            }
            procs
        };
        // Sur TOUT chemin d'échec, même avant que le fichier d'état existe : l'état dit la cause et le fichier d'identifiants
        // et la configuration (clé privée du client) sont vidés : ils ne doivent jamais rester plus longtemps que nécessaire.
        let dir = format!("tunnels/{key}");
        let _ = write_file(cx, "temp", &format!("{dir}/state"), &format!("{kind}: {why}")).await;
        let _ = write_file(cx, "temp", &format!("{dir}/auth"), "").await;
        let _ = write_file(cx, "temp", &format!("{dir}/client.ovpn"), "").await;
        for p in procs {
            let _ = cx.request("proc/kill", json!({ "proc": p })).await;
        }
    }

    /// Coupe un tunnel voulu (inactivité, projet fermé) : l'état devient « stopped », que `run.sh` sait faire remonter.
    async fn teardown(&self, cx: &Cx, key: &str, why: &str) {
        {
            let mut st = self.st.lock();
            match st.tunnels.get_mut(key) {
                Some(t) => t.stopping = true,
                None => return,
            }
        }
        self.fail_as(cx, key, why, "stopped").await;
        self.st.lock().tunnels.remove(key);
    }

    /// Dépose le script d'entrée dans le tunnel et sa notice, dans le dossier du tunnel sous le dossier du plugin.
    /// Rend le chemin RÉEL du script (celui que l'agent doit appeler).
    async fn leave_script(&self, cx: &Cx, key: &str) -> Result<String, String> {
        let state_path = self
            .st
            .lock()
            .tunnels
            .get(key)
            .and_then(|t| t.state_path.clone())
            .ok_or("pas de fichier d'état")?;
        let dir = format!("tunnels/{key}");
        let run = write_file(cx, "temp", &format!("{dir}/run.sh"), &pure::run_script(&state_path)).await?;
        write_file(cx, "temp", &format!("{dir}/LISEZMOI.md"), &pure::agent_note(key, &run)).await?;
        Ok(run)
    }
}

pub fn run() -> i32 {
    serve::run("plugin", Vpn::default())
}

// La ligne qui fait de cette crate un module d'Escouade. En natif, elle ne fait rien.
escouade_plugin_kit::protocol::module!(run);

#[cfg(all(test, not(target_family = "wasm")))]
mod tests;
