# Permissions

What the plugin does on your machine, and what it cannot do.

## What it launches

Only two commands, declared in its manifest. Escouade checks every word that varies, and journals every launch:

| Command | What the jokers admit |
| --- | --- |
| `unshare -Urn openvpn --config {path:temp} --script-security 1 --auth-user-pass {path:temp} --auth-nocache --writepid {path:temp} --verb 3` | three files of the plugin's temporary folder (configuration, credentials, pid file) |
| `slirp4netns --configure --mtu=65520 --disable-host-loopback {pid} tap0` | the pid of a program the plugin launched itself |

No shell, no `sudo`. `--script-security 1` forbids the scripts the `.ovpn` configuration might ask for. **Up to 8 programs at a time** (two per tunnel, four tunnels): above 4, the install window says so and asks for your agreement.

## What it writes

In the plugin's temporary folder (`~/.escouade/plugin-temp/ai.honore.vpn/tunnels/<profile>/`): the `.ovpn` configuration and the credentials file (both emptied once the tunnel is up), the pid file, the tunnel state, `run.sh` and `LISEZMOI.md`. It writes **nothing** in agents' folders or in your projects.

## Secrets

Your password, TOTP seed and `.ovpn` configuration are secrets of a profile, kept by Escouade (system keychain, or a file for your account alone if you chose it). The plugin only reads profiles a project has chosen, and secrets of the "VPN" kind (`permissions.secrets` holds only `profile:vpn`). Credentials reach OpenVPN through a file, **never** through the command line. The plugin journal says "was given the secret `password` of profile `ia`", never the value.

## OpenVPN's warning about the credentials file

OpenVPN logs "WARNING: file '…/auth' is group or others accessible": Escouade does not let a plugin choose the mode of a file it writes. The file still stays out of reach of the machine's other accounts: it sits under Escouade's data folder (`~/.escouade`), which Escouade sets to mode 700 since 2.2.6 (the plugin's minimum version): nobody but you can enter it. It is emptied as soon as the tunnel is up.

## Fallback files (Escouade 2.2.6 to 2.2.27)

Without a keychain and before 2.2.28, a profile's secrets are read from `~/.escouade/plugin-temp/ai.honore.vpn/profils/<name>/` (mode 600, folder 700), created by `vpn-profil`. They stay in clear on disk, readable by your user and so by the agents running as it: deny reading them in the agent's permission rules if you want to avoid that.

## Who can read what

The credentials file and the `.ovpn` configuration (which carries the client's private key) are written in clear in the temporary folder **while the tunnel starts**: the plugin empties the configuration **as soon as OpenVPN has read it** (before the tunnel is even up), and the credentials file **once the tunnel is up**; on failure both are emptied too. For those few seconds they are readable by your user, hence by Escouade's agents running as it (like your SSH keys). To avoid that, deny reading `~/.escouade/plugin-temp/ai.honore.vpn/tunnels/` in the agent's permission rules, and prefer a VPN account with limited rights.

## What the VPN can do

The tunnel gives access to whatever your VPN allows, **for commands passed through `run.sh`**. An agent that can run commands can reach the whole VPN network: choose a profile only for projects where that is intended.

## What it cannot do

Launch any other program, or with a word that does not fit its joker (an option, `..`, an absolute path, another process's pid); get root, or change your machine's network or routes; read a secret of another kind; leave the VPN up after Escouade stops.
