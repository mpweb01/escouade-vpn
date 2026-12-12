# VPN

Relie les agents d'un projet à un VPN **OpenVPN**, sans `sudo` et sans toucher au reste de ta machine. Le tunnel vit dans un espace réseau réservé : ton navigateur, tes autres programmes et les projets qui n'ont pas ce VPN ne le voient pas. Tu n'as plus à gérer le VPN sur ton poste.

## Pour qui

Pour toi si un agent doit atteindre des serveurs derrière un VPN (SSH, HTTP, base de données…) et que tu ne veux pas monter le VPN pour tout ton poste.

## Ce qu'il faut

- Linux ou WSL (Windows). Pas macOS : il faut les espaces réseau d'utilisateur de Linux.
- Escouade 2.2.6 ou plus.
- Une fois, la commande `sudo apt install openvpn slirp4netns` (ou l'équivalent de ta distribution).
- Le fichier `.ovpn` de ton VPN et ton identifiant (avec, si ton VPN le demande, la graine TOTP).

## Ce qu'il fait

- Tu crées un **profil VPN** (nom, identifiant, mot de passe, graine TOTP, configuration `.ovpn` importée) sur la page du plugin, puis chaque projet **choisit son profil** dans ses réglages.
- Quand un agent du projet devient actif, il monte le tunnel du profil (une seule fois par profil : les projets qui partagent un profil partagent son tunnel).
- Il dépose un script `run.sh` par tunnel dans son dossier (`vpn-profil --scripts` le montre) : `sh <chemin>/run.sh ssh mon-serveur` lance la commande **dans** le tunnel.
- Il coupe le tunnel après un délai sans agent actif, ou à la fermeture du projet, ou avec Escouade.
- Jusqu'à quatre VPN en parallèle.

## Ce qu'il ne fait pas

Il ne rend pas le VPN transparent : seules les commandes passées par `run.sh` utilisent le tunnel. C'est ce qui le garde réservé aux projets qui le choisissent.

## En savoir plus

Sa documentation a cinq pages : **Installer**, **Utiliser**, **Permissions**, **Dépannage** et **Développer**.
