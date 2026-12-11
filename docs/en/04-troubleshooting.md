# Troubleshooting

The plugin's journal is on its page, **Journal** tab (or in Settings › Plugins).

| Message | Cause and fix |
| --- | --- |
| `impossible de lancer openvpn` / `slirp4netns` | `sudo apt install openvpn slirp4netns`; otherwise the plugin's program limit is reached (cut a tunnel with `vpn-profil --arreter`) |
| `profil « … » : l'identifiant / le mot de passe / la configuration .ovpn n'est pas renseigné(e)` | Open the profile (plugin page › Settings) and fill the field |
| The profile form says "Pas de trousseau système… le secret n'a pas été gardé" | Normal without a keychain: click "Keep in a file readable by you alone" under each secret (Escouade ≥ 2.2.28); before 2.2.28, create the fallback files with `vpn-profil <name> <file.ovpn>` (see "Install") |
| `le profil choisi n'existe plus` | The profile was deleted: pick another in Settings › Projects › *project* › Plugins |
| `deux profils portent ce nom` | Give them different names: a profile's name is its tunnel's key |
| `identifiant, mot de passe ou code TOTP refusé par le serveur` | Check all three; if only the TOTP fails, the machine's clock is off (`date` must be exact) |
| `la graine TOTP n'est pas du base32` | Paste the secret key (A-Z and 2-7), not the 6-digit code |
| `délai dépassé` | The VPN server is unreachable: try the same `.ovpn` by hand |
| `this Escouade (…) does not serve …` | Escouade too old: the plugin needs 2.2.5 |
| A project has no VPN | It has no profile chosen (Settings › Projects › *project* › Plugins) |
| `stopped: aucun agent actif depuis N min` | The automatic cut happened: the next `run.sh` asks for a remount and waits (up to 90 s). To never cut, set the delay to 0 |
| `failed: …` | Mount failure (credentials refused…): never retried in a loop; fix the cause, then create an agent or run `bin/vpn-profil --arreter <profile>` |
| `Could not resolve hostname <alias>` with ssh in the tunnel | The namespace sees a "root" user: give key, `known_hosts` and IP address explicitly (see "Use › SSH pitfall") |
| The tunnel's `auth` file is 0 bytes | Normal: the plugin empties it once the tunnel is up |

If the namespace is refused (restricted user namespaces, e.g. Ubuntu 24.04 outside WSL: `kernel.apparmor_restrict_unprivileged_userns`), OpenVPN's message in the journal says so; the plugin does not work around that rule.
