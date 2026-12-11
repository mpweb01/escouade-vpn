# VPN

Connects a project's agents to an **OpenVPN** VPN, without `sudo` and without touching the rest of your machine. The tunnel lives in a reserved network namespace: your browser, your other programs and the projects that do not have this VPN do not see it. You no longer manage the VPN on your computer.

## Who it is for

For you if an agent must reach servers behind a VPN (SSH, HTTP, database…) and you do not want to bring the VPN up for your whole computer.

## What it needs

- Linux or WSL (Windows). Not macOS: it needs Linux user network namespaces.
- Escouade 2.2.5 or later; 2.2.28 recommended without a system keychain (WSL).
- Once, the command `sudo apt install openvpn slirp4netns` (or your distribution's equivalent).
- Your VPN's `.ovpn` file and your login (and, if your VPN asks for it, the TOTP seed).

## What it does

- You create a **VPN profile** (name, login, password, TOTP seed, imported `.ovpn` configuration) on the plugin's page, then each project **picks its profile** in its settings.
- When an agent of the project becomes active, it brings up the profile's tunnel (once per profile: projects sharing a profile share its tunnel).
- It leaves a `run.sh` script per tunnel in its own folder (`vpn-profil --scripts` shows it): `sh <path>/run.sh ssh my-server` runs the command **inside** the tunnel. If the tunnel was cut, `run.sh` asks the plugin to bring it back and waits.
- It cuts the tunnel after a delay with no active agent, when the project is closed, or with Escouade.
- Up to four VPNs at once.

## What it does not do

It does not make the VPN transparent: only commands passed through `run.sh` use the tunnel. That is what keeps the VPN reserved to the projects that choose it.

## Learn more

Its documentation has five pages: **Install**, **Use**, **Permissions**, **Troubleshooting** and **Develop**.
