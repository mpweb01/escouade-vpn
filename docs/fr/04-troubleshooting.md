# Dépannage

Le journal du plugin est sur sa page, onglet **Journal** (ou dans Réglages › Plugins).

| Message | Cause et remède |
| --- | --- |
| `impossible de lancer openvpn` / `slirp4netns` | `sudo apt install openvpn slirp4netns` ; sinon, la limite de programmes du plugin est atteinte (coupe un tunnel avec `vpn-profil --arreter`) |
| `profil « … » : l'identifiant / le mot de passe / la configuration .ovpn n'est pas renseigné(e)` | Ouvre le profil (page du plugin › Réglages) et remplis le champ |
| Le formulaire du profil dit « Pas de trousseau système… le secret n'a pas été gardé » | Normal sans trousseau : clique « Garder dans un fichier lisible de toi seul » sous chaque secret (Escouade ≥ 2.2.28) ; avant la 2.2.28, crée les fichiers de repli avec `vpn-profil <nom> <fichier.ovpn>` (voir « Installer ») |
| `le profil choisi n'existe plus` | Le profil a été supprimé : choisis-en un autre dans Réglages › Projets › *projet* › Plugins |
| `deux profils portent ce nom` | Donne-leur des noms différents : le nom d'un profil sert de clé à son tunnel |
| `identifiant, mot de passe ou code TOTP refusé par le serveur` | Vérifie les trois ; si seul le TOTP échoue, l'horloge de la machine est décalée (`date` doit être exacte) |
| `la graine TOTP n'est pas du base32` | Colle la clé secrète (lettres A-Z et chiffres 2-7), pas le code à 6 chiffres |
| `délai dépassé` | Le serveur VPN est injoignable : essaie le même `.ovpn` à la main (`openvpn --config fichier.ovpn`) |
| `this Escouade (…) does not serve …` | Escouade trop ancienne : le plugin demande la 2.2.5 |
| Un projet n'a pas de VPN | Il n'a pas de profil choisi (Réglages › Projets › *projet* › Plugins) |
| `stopped: aucun agent actif depuis N min` | La coupure automatique a eu lieu : le prochain `run.sh` demande le remontage et attend (jusqu'à 90 s). Pour ne jamais couper : « Couper le VPN après … minutes » sur 0 |
| `failed: …` | Échec au montage (identifiants refusés…) : jamais retenté en boucle ; corrige la cause puis crée un agent ou `bin/vpn-profil --arreter <profil>` |
| `Could not resolve hostname <alias>` avec ssh dans le tunnel | L'espace réseau voit un utilisateur « root » : donne clé, `known_hosts` et adresse IP en explicite (voir « Utiliser › Piège SSH ») |
| Le fichier `auth` du tunnel fait 0 octet | Normal : le plugin le vide dès que le tunnel est monté, pour ne pas laisser d'identifiants sur le disque |

## Vérifier à la main

```sh
~/escouade-plugins/vpn/bin/vpn-profil --scripts       # chaque tunnel, son script et son état
sh <chemin>/run.sh ip route                           # les routes du tunnel
```

## Si l'espace réseau est refusé

Sur certaines distributions récentes, les espaces utilisateur sont restreints (Ubuntu 24.04 hors WSL : `kernel.apparmor_restrict_unprivileged_userns`). Le message d'OpenVPN dans le journal l'indique. Le plugin ne contourne pas cette règle.
