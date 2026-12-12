# Install

## 1. The two programs

On Linux or WSL (Ubuntu, Debian):

```sh
sudo apt install openvpn slirp4netns
```

This is the only command that needs `sudo`, and only once. The plugin installs nothing itself and never asks for root.

## 2. Escouade 2.2.6 or later

The plugin uses Escouade's **profiles**, command jokers and program limit, introduced in 2.2.5, and requires 2.2.6: from that version on, Escouade's data folder is readable by you alone. On an older version it refuses to start with a clear message.

## 3. Load the plugin

```sh
git clone https://github.com/mpweb01/escouade-vpn.git ~/escouade-plugins/vpn
cd ~/escouade-plugins/vpn
escouade-plugin build .        # writes packs/ai.honore.vpn-<version>.wasm
```

Then in Escouade: **Plugins › In development › Load a folder…** › `~/escouade-plugins/vpn`. The plugin is read in place and reloaded on every new build.

> Do not use "Installed › From a folder…": that button **copies** the whole folder (build output included, several GB) and expects a module at its root.

The install window shows what the plugin may run (two commands, with their jokers) and its limit ("up to 8 programs at a time, 4 without asking": two per tunnel, four VPNs at once).

## 4. Create a VPN profile

Plugin page › **Settings** tab › **Add a profile…**. A profile is one VPN:

| Field | Content |
| --- | --- |
| Profile name | Short, no spaces preferably (`ia`, `tini`…). It names the tunnel and the folder of its `run.sh` script. |
| Login | Your VPN login |
| Password | Your VPN password (kept by Escouade, never shown again) |
| TOTP seed | Optional. The base32 secret key of your one-time code |
| OpenVPN configuration | The content of your `.ovpn` file: paste it, or click **Import a file…** |

Secrets go to the system keychain. **Without a keychain (WSL)**, the form says under each secret "Pas de trousseau système sur ce poste : le secret n'a pas été gardé", with a **"Keep in a file readable by you alone"** button (Escouade ≥ 2.2.28): click it under each secret, then **Save**. The secrets go to `~/.escouade/plugin-secrets.json` (mode 600); Settings › Plugins shows and removes them, and deleting the profile erases them.

### Escouade 2.2.6 to 2.2.27 without a keychain: fallback files

Those versions did not offer that button in a profile's form (fixed in 2.2.28, issue #37). The plugin then reads what Escouade did not keep from 600-mode files, which you create with:

```sh
bin/vpn-profil <name> "/path/to/the.ovpn"
```

`<name>` is the Escouade profile's name (lower case: `tini`, `ia`…). The script asks for login, password and TOTP seed **without echoing them**; the files live in `~/.escouade/plugin-temp/ai.honore.vpn/profils/<name>/`. What Escouade keeps always comes first. **From 2.2.28 on**, keep the secrets in Escouade, then delete that folder.

### The TOTP seed

If your VPN asks for "password + 6-digit code", the plugin computes the code and appends it to your password. It needs the **seed** (secret key), not the current code: in **KeePassXC**, right-click the entry › *TOTP* › *Show TOTP…* › *Settings*, and copy the secret key. Without a seed, the plugin sends the password alone.

## 5. Pick each project's profile

**Settings › Projects › *your project* › Plugins**: choose the project's VPN profile, and set "Cut the VPN after … minutes with no active agent" (15 by default, 0 = never).

- A project **with no profile** has no VPN.
- Several projects can pick the **same profile**: they then share one tunnel (a VPN account usually allows a single session).
- A `.escouade.yml` can only **suggest** a profile by name (`profile: ia`); you choose. A cloned repository can never impose a network on you.

The tunnel comes up when an agent of the project becomes active (about ten seconds).
