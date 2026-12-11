# Développer

| Fichier | Rôle |
| --- | --- |
| `escouade-plugin.json` | Le manifeste : id `ai.honore.vpn`, permissions (jokers), profils, réglages de projet |
| `src/lib.rs` | Le plugin : faits reçus, lecture des profils, lancement des programmes, attente du tunnel |
| `src/pure.rs` | La logique pure : TOTP, SHA-1, date RFC 3339, fichiers, lecture du journal d'OpenVPN |
| `src/tests.rs` | Les tests (dont les vecteurs officiels RFC 3174 et RFC 6238) |
| `bin/vpn-profil` | État des tunnels (`--scripts`) et arrêt (`--arreter`) |

## Le principe

1. `agent.created` / `agent.status` → `profile_of(projet, "profile")` : le profil que le projet a choisi (ou rien : pas de VPN).
2. `profiles/get` (nom, identifiant) puis `secrets/get` avec `profile` (mot de passe, TOTP, `.ovpn`). Le TOTP est calculé ici.
3. Écrit `client.ovpn`, `auth`, `openvpn.pid`, `state` dans `tunnels/<nom du profil>/` du dossier temporaire du plugin.
4. `unshare -Urn openvpn …` : l'espace réseau est tenu par OpenVPN lui-même (`--writepid` donne son numéro).
5. Attend que le fichier de pid soit écrit (OpenVPN est alors **exécuté dans son nouvel espace réseau**), puis lance `slirp4netns … {pid} tap0`. Sans cette garde, `slirp4netns` pourrait s'attacher à `unshare` avant qu'il quitte le réseau de la machine.
6. Attend « Initialization Sequence Completed », vide `auth`, écrit `up <pid>` dans `state`.
7. Dépose `run.sh` et `LISEZMOI.md` (`nsenter -U -n -t <pid>`). Le dossier d'un agent n'est pas accessible à un plugin tiers.

Un tunnel par **profil**, partagé par les projets qui le choisissent : un compte VPN n'ouvre en général qu'une session.

Le SHA-1 est écrit dans le plugin : le store refuse les crates à script de construction (`generic-array`).

## Tests

```sh
cargo test                                            # logique pure et protocole
escouade-plugin validate .
escouade-plugin build .                               # écrit packs/ai.honore.vpn-<version>.wasm
escouade-plugin test . --wasm packs/ai.honore.vpn-<version>.wasm
```

Le banc d'Escouade joue aussi les profils, les secrets multi-lignes, les jokers et la limite de programmes. « En développement › Charger un dossier » lit le module dans `packs/`, sans copie.

## Limites connues (0.2.0)

- Un tunnel qui tombe de lui-même n'est pas remonté en boucle (le code TOTP ne vaut que 30 s) : il remonte à la prochaine commande passée par `run.sh`. Un échec au montage n'est jamais retenté seul.
- Escouade ≥ 2.2.5 (profils, jokers, `limits.processes`).
- Le VPN n'est pas transparent : seules les commandes passées par `run.sh` l'utilisent (voir l'issue #41 d'Escouade).
- Le piège SSH : dans l'espace réseau, l'utilisateur est « root ».
