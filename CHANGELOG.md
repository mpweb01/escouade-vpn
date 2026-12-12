# Changelog

## 0.2.9 — 2026-12-12

- **Escouade ≥ 2.2.6 requise** : la 2.2.6 réserve le dossier de données d'Escouade à ton compte. Sur la 2.2.5, un autre compte de la machine pouvait lire le mot de passe pendant le montage du tunnel (60 s au plus). La phrase de la documentation sur ces droits est corrigée. Merci pour le retour.

## 0.2.8 — 2026-12-11

- Première soumission au store d'Escouade : dépôt public sur GitHub, icône, catégories et mots-clés, documentation à jour pour Escouade 2.2.28 (secrets de profil gardés sans trousseau).

## 0.2.7 — 2026-12-11

- Revue de sécurité de la 0.2.6 : un refus d'identifiants lu dans le journal d'OpenVPN gardait sa place, mais la sortie d'OpenVPN qui le suit le remplaçait par « openvpn s'est arrêté », classé passager, donc retenté (risque de verrouiller le compte VPN). Le premier échec constaté est maintenant conservé, avec sa classe.

## 0.2.6 — 2026-12-11

- Un échec **passager** au montage (délai dépassé, réseau ou DNS en panne, openvpn arrêté) n'est plus bloquant : l'état devient « stopped » et le prochain `run.sh` redemande le tunnel, au plus une fois par minute et par tunnel. Un échec **définitif** (identifiants refusés, profil incomplet, configuration invalide) reste « failed » et n'est jamais retenté seul. Vu en réel : un VPN Windows actif cassait le DNS de WSL, et le tunnel restait en échec jusqu'à la création d'un agent.
- Testé avec Escouade 2.2.28 : les secrets d'un profil gardés dans le fichier lisible de toi seul (sans trousseau) sont lus par le plugin ; les fichiers de repli de `vpn-profil` ne sont plus nécessaires.

## 0.2.5 — 2026-12-11

- Un tunnel pouvait disparaître de la liste des tunnels connus (`tunnels/index`) : un montage fait juste après un rechargement du plugin réécrivait la liste avec ce seul tunnel, et `run.sh` ne pouvait plus faire remonter les autres (« stopped: plugin rechargé » pour toujours). La liste est maintenant fusionnée avec le fichier avant chaque écriture.
- La boucle qui remonte les tunnels à la demande de `run.sh` ne démarrait qu'au premier événement d'agent : après un rechargement, sans événement, rien ne remontait. Le plugin écoute maintenant aussi `app.started` et `turn.ended` (fin d'un tour d'agent, fréquente), et relit la liste des tunnels à chaque tour.

## 0.2.4 — 2026-11-25

- Essai réel : après un rechargement du plugin, un tunnel dont l'état affichait encore « up » (openvpn mort avec le plugin) faisait attendre `run.sh` 90 s sans demander le remontage. `run.sh` traite maintenant un « up » périmé comme un tunnel coupé, et le plugin écrit « stopped » et réécrit `run.sh` de chaque tunnel connu au démarrage.

## 0.2.3 — 2026-11-25

- Revue de sécurité de la 0.2.2 : un tunnel **en échec** n'est jamais remonté par une demande de `run.sh` (pas d'essais en boucle qui verrouilleraient le compte VPN) ; l'heure du code TOTP vient de l'horloge du plugin, non du fichier de demande que peut écrire un agent (repli plausible seulement si l'horloge est illisible).

## 0.2.2 — 2026-11-25

- **Le tunnel se remonte tout seul, sans dépendre des événements d'Escouade.** Quand `run.sh` trouve le tunnel coupé (inactivité, arrêt), il demande au plugin de le remonter et attend jusqu'à 90 s. Un tunnel tombé en échec au montage (identifiants refusés…) n'est toujours pas retenté en boucle.
- **Plus de coupure pendant qu'un agent s'en sert** : tant qu'une commande passe par `run.sh` (déploiement, `ssh` long), le plugin repousse la coupure d'inactivité. Constaté : les agents de certains projets ne reçoivent aucun événement d'état, le plugin les croyait inactifs.
- Le journal dit pourquoi un tunnel est coupé ou remonté, le nom du projet au premier événement, et une fois par projet « aucun profil VPN choisi ».
- Les tunnels connus sont gardés (`tunnels/index`) pour survivre à un rechargement du plugin.

## 0.2.1 — 2026-11-24

- Correctif (revue de sécurité) : la configuration `.ovpn` (clé privée du client) est vidée **dès qu'OpenVPN a écrit son fichier de pid** (il l'a lue et ne la relit pas), et aussi sur **tout chemin d'échec** (identifiant refusé, délai dépassé…), où elle restait en clair. Le fichier d'identifiants reste jusqu'au montage (OpenVPN le lit au début de l'authentification) ou jusqu'à l'échec.

## 0.2.0 — 2026-11-22

- **Profils d'Escouade (2.2.5)** : un profil VPN (nom, identifiant, mot de passe, graine TOTP, configuration `.ovpn` importée d'un fichier) se crée sur la page du plugin, et **chaque projet choisit le sien** dans Réglages › Projets › *projet* › Plugins. Fini les 6 emplacements numérotés, les noms à déclarer, `vpn-profil` pour créer des profils, le réglage « VPN activé » et le choix du profil dans `.escouade.yml` (qui ne peut plus que le proposer). **Escouade ≥ 2.2.5 requise** ; les profils de l'ancienne version sont à recréer dans l'interface.
- **Jokers de commandes** (`{path:temp}`, `{pid}`) : permissions plus étroites que l'ancien `nsenter … *`. Un seul lanceur par programme, le pid vient de `proc/spawn`.
- **`limits.processes` = 8** (avec sa raison) : jusqu'à quatre tunnels en parallèle, au lieu de deux.
- La configuration `.ovpn` (clé privée du client) est vidée dès que le tunnel est monté, comme le fichier d'identifiants.
- Un délai de coupure (`idle_minutes`) par projet.
- **Repli par fichiers sans trousseau** : Escouade 2.2.10 ne garde pas les secrets d'un profil sans trousseau et n'offre pas le fichier de repli dans ce formulaire (signalé dans #37) ; le plugin lit alors `profils/<nom>/` (créé par `bin/vpn-profil`) pour les secrets que le profil n'a pas.
- La clé du tunnel est en minuscules (`Tini` → `tunnels/tini/`).

## 0.1.8 — 2026-11-16

- Un profil créé par `vpn-profil` s'utilise par son nom dans `profile`, sans avoir à le déclarer dans les réglages du plugin (emplacement 0 : fichiers seulement).

## 0.1.7 — 2026-11-16

- **Un tunnel par profil VPN, partagé par les projets qui l'utilisent**, au lieu d'un par projet. Le serveur VPN n'accepte qu'une session par compte : deux tunnels du même profil recevaient la même adresse (`10.60.60.3`) et se chassaient l'un l'autre, le premier restant « up » à tort. Le script est maintenant à `tunnels/<profil>/run.sh` (chemin lisible, identique pour tous les projets du profil).
- Coupure automatique après `idle_minutes` minutes (15 par défaut, 0 = jamais) sans agent actif sur le tunnel (statuts `running`/`waiting` d'`agent.status` ; `agent.stopped` = agent archivé ou supprimé) ; annulée si un agent reprend. Fermer un projet ne coupe le tunnel que si aucun autre projet ouvert n'utilise le profil.
- Un tunnel coupé se remonte quand un agent redevient actif ; jamais en boucle après un échec d'identifiants.
- `vpn-profil --arreter [nom]` coupe un tunnel, ou tous, en vérifiant que le processus est bien openvpn ; `--scripts` liste les scripts.

## 0.1.5 — 2026-11-16

- Correctif (revue de sécurité) : quand openvpn s'arrête après avoir monté le tunnel, le fichier d'état passe à `failed` et `slirp4netns` est arrêté (il restait `up <pid>`).
- Sur tout échec, y compris avant l'écriture du fichier d'état, le fichier d'identifiants est vidé.
- `run.sh` vérifie que le numéro de processus est bien celui d'openvpn.
- La doc dit qui peut lire les fichiers de profil.

## 0.1.4 — 2026-11-16

- La notice `LISEZMOI.md` et la doc décrivent le piège SSH/scp/rsync (l'espace réseau voit l'utilisateur comme root) et sa parade ; dépannage : fichier `auth` vide voulu.

## 0.1.3 — 2026-11-16

- Premier tunnel monté en réel (ping de `ia` à travers le namespace, rien sur l'hôte).
- Le plugin n'écrit plus dans le dossier de l'agent (Escouade le refuse aux plugins tiers) : `run.sh` et `LISEZMOI.md` sont dans le dossier du plugin, par projet ; `vpn-profil --scripts` les liste.
- Le journal donne le chemin du script ; la doc explique le réglage global « VPN activé » (à laisser sur faux).

## 0.1.2 — 2026-11-16

- Repli par fichiers quand le trousseau système est absent (WSL) : `profils/<nom>/client.ovpn` et `identifiants` dans le dossier temporaire du plugin ; le coffre reste prioritaire.
- Script `bin/vpn-profil` pour créer/lister/supprimer les profils sans afficher les secrets.
- Si le tunnel ne monte pas, `.vpn/LISEZMOI.md` chez l'agent en donne la cause.

## 0.1.1 — 2026-11-16

- 6 emplacements de profil au lieu de 3, avec un nom (« Nom du profil N ») ; le projet désigne son profil par son nom dans `.escouade.yml`.
- Réglage global renommé « valeur par défaut » ; messages d'erreur sur la limite de 2 projets en parallèle.

## 0.1.0 — 2026-11-16

- Première version : un tunnel OpenVPN par projet, sans root, dans un espace réseau d'utilisateur (`unshare -Urn` + `slirp4netns`).
- Jusqu'à 3 profils (fichier `.ovpn`, identifiant, mot de passe, graine TOTP facultative) dans le coffre d'Escouade.
- Réglages par projet (`enabled`, `profile`) via `.escouade.yml`.
- Script `.vpn/run.sh` déposé chez l'agent pour entrer dans le tunnel.
