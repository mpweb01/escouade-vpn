# Utiliser

## Faire passer une commande par le VPN

Quand le tunnel est monté, le plugin dépose un script `run.sh` dans son dossier, un par profil : `~/.escouade/plugin-temp/ai.honore.vpn/tunnels/<profil>/run.sh`. `vpn-profil --scripts` les liste avec leur chemin complet, et le journal du plugin l'indique aussi (« tunnel monté… `sh <chemin> <commande>` »). Pour atteindre un serveur derrière le VPN :

```sh
sh <chemin>/run.sh ssh mon-serveur uptime
sh <chemin>/run.sh curl -sS http://10.0.0.1/
sh <chemin>/run.sh ping -c 2 10.0.0.1
```

Le script attend que le tunnel soit monté (90 s au plus), puis exécute la commande **dans** son espace réseau. Sans lui, la commande passe par le réseau normal et n'atteint pas le VPN.

## Dire à l'agent de s'en servir

Escouade ne donne pas au plugin le moyen d'écrire dans le dossier d'un agent : le plugin ne peut pas prévenir l'agent lui-même. Ajoute une ligne dans le `CLAUDE.md` (ou `AGENTS.md`) du projet, avec le chemin donné par `vpn-profil --scripts` :

> Les serveurs derrière le VPN s'atteignent par `sh <chemin>/run.sh <commande>` (ssh, curl, scp…).

À côté de `run.sh`, le plugin dépose un `LISEZMOI.md` que l'agent peut lire. Le chemin ne contient que l'id du projet et reste le même d'une session à l'autre.

## Piège : SSH, scp et rsync

Pour pouvoir configurer le réseau sans root, l'espace réseau présente ton utilisateur comme « root » (espace utilisateur). SSH cherche donc `/root/.ssh` : il ne retrouve ni `~/.ssh/config` (un alias comme `ia` n'est pas reconnu), ni tes clés, ni `known_hosts`. Donne tout en explicite, avec des chemins absolus :

```sh
sh <chemin>/run.sh ssh -F /dev/null -o BatchMode=yes -o IdentitiesOnly=yes \
  -i /home/<toi>/.ssh/<clé> -o UserKnownHostsFile=/home/<toi>/.ssh/known_hosts \
  <utilisateur>@<adresse IP> <commande>
```

Les mêmes options valent pour `scp` et `rsync`. `curl`, `ping` et les clients qui n'utilisent pas ton dossier personnel ne sont pas concernés. Le plugin ne peut pas le corriger : il faudrait l'outil `uidmap`, installé avec des droits root.

## Couper le VPN

Il n'y a pas de bouton : un plugin tiers n'a pas d'écran à lui dans Escouade. Quatre façons de couper, de la plus douce à la plus radicale :

| Façon | Effet |
| --- | --- |
| **Automatique** : plus aucun agent actif dans le projet | Un agent est « actif » quand il travaille (`running`) ou attend ta réponse (`waiting`) ; `idle`, `done` et `error` ne comptent pas. Après `idle_minutes` minutes sans agent actif (15 par défaut, réglage du plugin ou du `.escouade.yml` du projet ; `0` = jamais), le tunnel est coupé. Si un agent reprend, la coupure est annulée. |
| **Fermer le projet** dans Escouade | Le tunnel est coupé tout de suite, sauf si un autre projet ouvert utilise le même profil. |
| **`vpn-profil --arreter [nom]`** | Coupe le tunnel d'un profil, ou de tous sans argument. N'arrête que si le processus est bien un `openvpn`. |
| **Désactiver ou recharger le plugin** | Coupe tous les tunnels de tous les projets (les programmes meurent avec le plugin). |

Un tunnel coupé (inactivité) se remonte tout seul : `run.sh` le demande au plugin et attend jusqu'à 90 s. Tant qu'une commande passe par `run.sh`, la coupure est repoussée. Un tunnel en échec au montage (`failed: …`, par exemple identifiants refusés) n'est pas retenté : corrige la cause, puis crée un agent.

## Ce qui est partagé, ce qui ne l'est pas

- **Un tunnel par profil VPN**, partagé par tous les projets qui utilisent ce profil et par leurs agents. Un compte VPN n'ouvre en général qu'une session : deux tunnels du même compte se chasseraient l'un l'autre (le serveur donne la même adresse aux deux et un seul fonctionne).
- Les autres projets, ton navigateur et tes programmes n'ont pas accès au tunnel.
- Le tunnel s'arrête avec Escouade ou à la fermeture du projet.

## Changer de profil ou de réglage

Dans **Réglages › Projets › *projet* › Plugins**, change le profil ou le délai de coupure. Le profil est lu quand le tunnel se monte : pour qu'un projet change de VPN tout de suite, ferme le projet, ou coupe le tunnel avec `vpn-profil --arreter <nom>`.
