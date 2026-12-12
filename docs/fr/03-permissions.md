# Permissions

Ce que le plugin fait sur ta machine, et ce qu'il ne peut pas faire.

## Ce qu'il lance

Seulement deux commandes, déclarées dans son manifeste. Chaque mot qui varie est vérifié par Escouade, et chaque lancement est journalisé :

| Commande | Ce que les jokers admettent |
| --- | --- |
| `unshare -Urn openvpn --config {path:temp} --script-security 1 --auth-user-pass {path:temp} --auth-nocache --writepid {path:temp} --verb 3` | trois fichiers du dossier temporaire du plugin (configuration, identifiants, fichier de pid) |
| `slirp4netns --configure --mtu=65520 --disable-host-loopback {pid} tap0` | le pid d'un programme que le plugin a lui-même lancé |

Aucun shell, aucun `sudo`. `--script-security 1` interdit les scripts que la configuration `.ovpn` pourrait demander.

**Jusqu'à 8 programmes à la fois** (deux par tunnel, quatre tunnels) : au-delà de 4, la fenêtre d'installation te le dit et te demande ton accord.

## Ce qu'il écrit

- Dans le dossier temporaire du plugin (`~/.escouade/plugin-temp/ai.honore.vpn/tunnels/<profil>/`) : la configuration `.ovpn` et le fichier d'identifiants (vidés dès que le tunnel est monté), le fichier de pid, l'état du tunnel, `run.sh` et `LISEZMOI.md`.
- Le plugin n'écrit **rien** dans les dossiers des agents ni dans tes projets.

## Les secrets

Ton mot de passe, ta graine TOTP et ta configuration `.ovpn` sont des secrets d'un profil, gardés par Escouade (trousseau du système, ou fichier à ton seul compte si tu l'as choisi). Le plugin ne lit que les profils choisis par un projet, et les secrets du genre « VPN » : `permissions.secrets` ne contient que `profile:vpn`. Les identifiants passent à OpenVPN par un fichier, **jamais** par la ligne de commande (lisible par tous les utilisateurs de la machine).

Le journal du plugin dit « a reçu le secret `password` du profil `ia` », jamais la valeur.

## L'avertissement d'OpenVPN sur le fichier d'identifiants

OpenVPN écrit dans le journal « WARNING: file '…/auth' is group or others accessible » : Escouade ne laisse pas un plugin choisir les droits d'un fichier qu'il écrit. Ce fichier reste pourtant inaccessible aux autres comptes de la machine : il est sous le dossier de données d'Escouade (`~/.escouade`), qu'Escouade met en droits 700 depuis la 2.2.6 (la version minimale du plugin) : personne d'autre que toi ne peut y entrer. Il est vidé dès que le tunnel est monté.

## Les fichiers de repli (Escouade 2.2.6 à 2.2.27)

Sans trousseau et avant la 2.2.28, les secrets d'un profil sont lus dans `~/.escouade/plugin-temp/ai.honore.vpn/profils/<nom>/` (droits 600, dossier en 700), créés par `vpn-profil`. Ils restent en clair sur le disque, lisibles par ton utilisateur et donc par les agents qui tournent sous lui : interdis-en la lecture dans les règles de permission de l'agent si tu veux l'éviter.

## Qui peut lire quoi

- Le fichier d'identifiants et la configuration `.ovpn` (qui porte la clé privée du client) sont écrits en clair dans le dossier temporaire **le temps du lancement** : le plugin vide la configuration **dès qu'OpenVPN l'a lue** (avant même le montage), et le fichier d'identifiants **dès que le tunnel est monté** ; en cas d'échec, les deux sont vidés aussi. Pendant ces quelques secondes, ils sont lisibles par ton utilisateur, donc par les agents d'Escouade qui tournent sous lui (comme tes clés SSH).
- Pour l'éviter, interdis la lecture de `~/.escouade/plugin-temp/ai.honore.vpn/tunnels/` dans les règles de permission de l'agent, et préfère un compte VPN aux droits limités.

## Ce que le VPN peut faire

Le tunnel donne accès à tout ce que ton VPN autorise, **pour les commandes passées par `run.sh`**. Un agent qui peut lancer des commandes peut donc atteindre tout le réseau du VPN : choisis le profil seulement pour les projets où c'est voulu.

## Ce qu'il ne peut pas faire

- lancer un autre programme que ces deux commandes, ni avec un mot qui n'a pas la forme de son joker (une option, `..`, un chemin absolu, le pid d'un autre processus) ;
- obtenir les droits root, ou modifier le réseau ou les routes de ta machine ;
- lire un secret d'un autre genre, ou un profil qu'aucun projet n'a choisi pour l'agent concerné ;
- laisser le VPN actif après l'arrêt d'Escouade.
