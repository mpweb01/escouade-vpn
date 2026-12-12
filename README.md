# VPN — plugin Escouade

Relie les agents d'**un projet** à un VPN **OpenVPN**, sans `sudo` et sans toucher au reste de la machine.

Le tunnel vit dans un espace réseau réservé : ton navigateur, tes autres programmes et les agents des projets qui n'ont pas ce VPN ne le voient pas. Tu n'as plus à monter un VPN sur ton poste pour qu'un agent atteigne un serveur qui est derrière.

[English version](README.en.md) · [Journal des versions](CHANGELOG.md) · Licence MIT

---

## Comment ça marche

```
un agent d'un projet qui a choisi un profil VPN devient actif
   │
   ├─ unshare -Urn openvpn …     espace réseau d'utilisateur, tenu par openvpn lui-même
   ├─ slirp4netns …              accès sortant de cet espace (pour joindre le serveur VPN)
   └─ tun0 monté DANS l'espace   le VPN n'existe que là
                │
                └─ run.sh <commande>   entre dans l'espace (nsenter) et lance la commande
```

- Aucun droit root : un espace réseau d'utilisateur (`unshare -Urn`) suffit, avec `slirp4netns` pour la sortie réseau.
- Un tunnel **par profil VPN**, partagé par tous les projets qui choisissent ce profil : un compte VPN n'ouvre en général qu'**une seule session** à la fois, une deuxième chasserait la première.
- Le plugin calcule lui-même le code TOTP et le colle derrière le mot de passe.
- Le tunnel se coupe tout seul quand plus aucun agent n'est actif, et il s'arrête avec Escouade.

Le VPN n'est **pas transparent** : seules les commandes passées par `run.sh` l'utilisent. C'est ce qui le garde réservé aux projets qui le choisissent.

Testé sous WSL (Ubuntu 24.04) avec Escouade 2.2.x : ping et SSH vers un serveur du VPN dans le tunnel, rien d'ajouté sur l'hôte.

## Ce qu'il faut

- Linux ou WSL. Pas macOS ni Windows natif (il faut les espaces réseau d'utilisateur de Linux).
- **Escouade ≥ 2.2.6** (profils, jokers de commandes, limite de programmes, dossier de données réservé à ton compte) ; **2.2.28 conseillée sans trousseau système** (WSL).
- Une fois : `sudo apt install openvpn slirp4netns`.
- Le fichier `.ovpn` de ton VPN, ton identifiant et, si ton VPN le demande, la graine TOTP (la clé secrète en base32, par exemple celle de KeePassXC).

## Installer

Le plugin se charge depuis un dossier (« En développement »), il n'est pas encore sur le store d'Escouade.

```sh
git clone https://github.com/mpweb01/escouade-vpn.git ~/escouade-plugins/vpn
cd ~/escouade-plugins/vpn

# une fois : Rust et la cible WASM (sans root)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal -t wasm32-wasip1

escouade-plugin build .        # écrit packs/ai.honore.vpn-<version>.wasm
```

Puis dans Escouade : **Plugins › En développement › Charger un dossier…** › `~/escouade-plugins/vpn`. Le plugin est lu en place et rechargé à chaque nouvelle construction.

> N'utilise pas « Installés › Depuis un dossier… » : il **copie** tout le dossier (compilation comprise, plusieurs Go) et attend un module à sa racine.

## Créer un profil VPN

Page du plugin › **Réglages** › **Ajouter un profil…**. Un profil, c'est un VPN :

| Champ | Contenu |
| --- | --- |
| Nom du profil | Court (`ia`, `tini`…). Il nomme le tunnel. |
| Identifiant | Ton login VPN |
| Mot de passe | Ton mot de passe VPN |
| Graine TOTP | Facultatif : la clé secrète en base32 de ton code à usage unique |
| Configuration OpenVPN | Le contenu du `.ovpn` : colle-le ou **Importer un fichier…** |

Les secrets sont gardés par Escouade dans le trousseau du système. **Sans trousseau (WSL)**, clique « Garder dans un fichier lisible de toi seul » sous chaque secret (Escouade ≥ 2.2.28). Avant la 2.2.28, le plugin lit des fichiers de repli créés par `bin/vpn-profil` (voir [Installer](docs/fr/01-install.md)).

## Choisir le VPN d'un projet

**Réglages › Projets › *projet* › Plugins** : choisis le profil du projet, et règle « Couper le VPN après … minutes sans agent actif » (15 par défaut, 0 = jamais). Un projet sans profil n'a pas de VPN. Plusieurs projets peuvent choisir le même profil.

Un `.escouade.yml` peut seulement **proposer** un profil par son nom (`profile: ia`) : c'est toi qui choisis, jamais le dépôt.

Le tunnel se monte quand un agent du projet devient actif, ou quand une commande passe par `run.sh` alors qu'il est coupé (une dizaine de secondes).

## Utiliser

`bin/vpn-profil --scripts` donne le chemin du script de chaque tunnel :

```sh
sh ~/.escouade/plugin-temp/ai.honore.vpn/tunnels/<profil>/run.sh ping -c 2 10.0.0.1
sh ~/.escouade/plugin-temp/ai.honore.vpn/tunnels/<profil>/run.sh curl -sS http://10.0.0.1/
```

Escouade ne laisse pas un plugin tiers écrire dans le dossier d'un agent : le plugin ne peut pas prévenir l'agent. Ajoute donc le chemin dans le `CLAUDE.md` (ou `AGENTS.md`) du projet :

> Les serveurs derrière le VPN s'atteignent par `sh <chemin>/run.sh <commande>`.

À côté de `run.sh`, le plugin dépose un `LISEZMOI.md` pour l'agent (il y décrit aussi la cause d'une panne).

### Piège : SSH, scp et rsync

Dans l'espace réseau, le système présente ton utilisateur comme « root » : SSH cherche `/root/.ssh` et ne retrouve ni `~/.ssh/config` (les alias), ni les clés, ni `known_hosts`. Donne tout en explicite :

```sh
sh <chemin>/run.sh ssh -F /dev/null -o BatchMode=yes -o IdentitiesOnly=yes \
  -i /home/<toi>/.ssh/<clé> -o UserKnownHostsFile=/home/<toi>/.ssh/known_hosts \
  <utilisateur>@<adresse IP> <commande>
```

`curl`, `ping` et les clients qui n'utilisent pas ton dossier personnel ne sont pas concernés.

## Couper le VPN

Pas de bouton (un plugin tiers n'a pas d'écran à lui) : le tunnel se coupe **automatiquement** après `idle_minutes` minutes **sans agent actif** (un agent est actif quand il travaille ou attend ta réponse), à la **fermeture du projet**, avec `bin/vpn-profil --arreter [nom]`, ou en désactivant le plugin. Un tunnel coupé se remonte quand un agent redevient actif.

## Sécurité

- **Aucun secret dans une ligne de commande** : l'identifiant passe à OpenVPN par un fichier.
- Le fichier d'identifiants et la configuration `.ovpn` (clé privée du client) ne sont en clair dans le dossier du plugin que **le temps du lancement** : ils sont **vidés dès que le tunnel est monté**.
- Le plugin ne lance que deux commandes, déclarées dans son manifeste, dont chaque mot qui varie (fichier du dossier temporaire, pid d'un programme qu'il a lancé) est vérifié par Escouade, et journalisées. Aucun shell, aucun `sudo`.
- Il n'écrit que dans son dossier temporaire, et ne lit que le profil choisi par un projet.
- ⚠️ Un agent qui peut lancer des commandes et connaît `run.sh` atteint **tout ce que ton VPN autorise**. Ne choisis un profil que pour les projets où c'est voulu, avec un compte VPN aux droits limités.

Détails : [docs/fr/03-permissions.md](docs/fr/03-permissions.md).

## Limites connues

- Un tunnel qui tombe de lui-même n'est pas remonté en boucle (le code TOTP ne vaut que 30 s) : il remonte à la prochaine commande passée par `run.sh`.
- Escouade ≥ 2.2.6.
- Pas transparent : seules les commandes passées par `run.sh` utilisent le VPN. Un préfixe de lancement d'agent a été refusé par l'auteur d'Escouade (voir [#41](https://github.com/guillaume-gagnaire/escouade/issues/41)).
- Le piège SSH ci-dessus : le corriger demanderait l'outil `uidmap`, installé avec des droits root.

Ce plugin s'appuie sur des évolutions d'Escouade demandées à son auteur et livrées dans la 2.2.5 : [#37](https://github.com/guillaume-gagnaire/escouade/issues/37) (secrets sans trousseau), [#38](https://github.com/guillaume-gagnaire/escouade/issues/38) (profils par projet), [#39](https://github.com/guillaume-gagnaire/escouade/issues/39) (réglages de projet), [#40](https://github.com/guillaume-gagnaire/escouade/issues/40) (mise en forme), [#42](https://github.com/guillaume-gagnaire/escouade/issues/42) (jokers et limite de programmes), [#43](https://github.com/guillaume-gagnaire/escouade/issues/43) (outillage).

## Dépannage

Voir [docs/fr/04-troubleshooting.md](docs/fr/04-troubleshooting.md). Le journal du plugin est sur sa page, onglet **Journal**.

## Développer

| Fichier | Rôle |
| --- | --- |
| `escouade-plugin.json` | manifeste : id `ai.honore.vpn`, permissions (jokers), profils, réglages de projet |
| `src/lib.rs` | le plugin : faits reçus, lecture des profils, lancement des programmes, attente du tunnel |
| `src/pure.rs` | logique pure : TOTP, SHA-1, dates RFC 3339, fichiers, lecture du journal d'OpenVPN |
| `src/tests.rs` | tests (dont les vecteurs officiels RFC 3174 et RFC 6238) |
| `bin/vpn-profil` | état des tunnels (`--scripts`), arrêt (`--arreter`) et fichiers de repli pour Escouade < 2.2.28 sans trousseau |

```sh
cargo test                                            # logique pure et protocole
escouade-plugin validate .
escouade-plugin build .
escouade-plugin test . --wasm packs/ai.honore.vpn-<version>.wasm
```

Le SHA-1 est écrit dans le plugin : le store d'Escouade refuse les crates à script de construction (`generic-array`).

Documentation complète : [docs/fr](docs/fr/) · [docs/en](docs/en/).
