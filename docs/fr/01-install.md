# Installer

## 1. Les deux programmes

Sur Linux ou WSL (Ubuntu, Debian) :

```sh
sudo apt install openvpn slirp4netns
```

C'est la seule commande qui demande `sudo`, et une seule fois. Le plugin n'installe rien lui-même et ne demande jamais de droits root.

Vérifier : `openvpn --version` et `slirp4netns --version` répondent.

## 2. Escouade 2.2.6 ou plus

Le plugin utilise les **profils** d'Escouade, les jokers de commandes et la limite de programmes, apparus dans la 2.2.5, et demande la 2.2.6 : c’est à partir d’elle que le dossier de données d’Escouade n’est lisible que par toi. Sur une version plus ancienne, il refuse de démarrer avec un message clair.

## 3. Charger le plugin

```sh
git clone https://github.com/mpweb01/escouade-vpn.git ~/escouade-plugins/vpn
cd ~/escouade-plugins/vpn
escouade-plugin build .        # écrit packs/ai.honore.vpn-<version>.wasm
```

Puis dans Escouade : **Plugins › En développement › Charger un dossier…** › `~/escouade-plugins/vpn`. Le plugin est lu en place et rechargé à chaque nouvelle construction.

> N'utilise pas « Installés › Depuis un dossier… » : ce bouton **copie** tout le dossier (compilation comprise, plusieurs Go) et attend un module à sa racine.

À l'installation, la fenêtre montre ce que le plugin pourra lancer (deux commandes, avec leurs jokers) et sa limite (« jusqu'à 8 programmes à la fois, 4 sans le demander » : deux par tunnel, quatre VPN en parallèle).

## 4. Créer un profil VPN

Page du plugin › onglet **Réglages** › **Ajouter un profil…**. Un profil, c'est un VPN :

| Champ | Contenu |
| --- | --- |
| Nom du profil | Court, sans espace de préférence (`ia`, `tini`…). Il nomme le tunnel et le dossier du script `run.sh`. |
| Identifiant | Ton login VPN |
| Mot de passe | Ton mot de passe VPN (gardé par Escouade, jamais relu) |
| Graine TOTP | Facultatif. La clé secrète en base32 de ton code à usage unique |
| Configuration OpenVPN | Le contenu de ton fichier `.ovpn` : colle-le ou clique sur **Importer un fichier…** |

Les secrets vont dans le trousseau du système. **Sans trousseau (WSL)**, le formulaire affiche sous chaque secret « Pas de trousseau système sur ce poste : le secret n'a pas été gardé », avec le bouton **« Garder dans un fichier lisible de toi seul »** (Escouade ≥ 2.2.28) : clique-le sous chaque secret, puis **Enregistrer**. Les secrets vont dans `~/.escouade/plugin-secrets.json` (droits 600) ; Réglages › Plugins les montre et les retire, et supprimer le profil les efface.

### Escouade 2.2.6 à 2.2.27 sans trousseau : les fichiers de repli

Ces versions ne proposaient pas ce bouton dans le formulaire d'un profil (corrigé en 2.2.28, issue #37). Le plugin lit alors ce qu'Escouade n'a pas gardé dans des fichiers en droits 600, que tu crées avec :

```sh
bin/vpn-profil <nom> "/chemin/vers/le.ovpn"
```

`<nom>` est le nom du profil Escouade (en minuscules : `tini`, `ia`…). Le script demande l'identifiant, le mot de passe et la graine TOTP **sans les afficher** ; les fichiers sont dans `~/.escouade/plugin-temp/ai.honore.vpn/profils/<nom>/`. Ce qu'Escouade garde passe toujours devant. **Dès la 2.2.28**, garde les secrets dans Escouade puis supprime ce dossier.

### La graine TOTP

Si ton VPN demande « mot de passe + code à 6 chiffres », le plugin calcule le code lui-même et le colle derrière ton mot de passe. Il lui faut la **graine** (la clé secrète), pas le code du moment :

- dans **KeePassXC** : clic droit sur l'entrée › *TOTP* › *Afficher le TOTP…* › *Paramètres*, et copie la clé secrète ;
- ou la clé affichée par l'application d'authentification au moment de l'enrôlement.

Sans graine, le plugin envoie le mot de passe seul.

## 5. Choisir le profil de chaque projet

**Réglages › Projets › *ton projet* › Plugins** : choisis le profil VPN du projet, et règle « Couper le VPN après … minutes sans agent actif » (15 par défaut, 0 = jamais).

- Un projet **sans profil** n'a pas de VPN.
- Plusieurs projets peuvent choisir le **même profil** : ils partagent alors le même tunnel (un compte VPN n'ouvre en général qu'une session).
- Un `.escouade.yml` peut seulement **proposer** un profil par son nom (`profile: ia`) ; c'est toi qui choisis. Un dépôt cloné ne peut jamais t'imposer un réseau.

Le tunnel se monte quand un agent du projet devient actif (une dizaine de secondes).
