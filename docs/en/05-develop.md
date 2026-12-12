# Develop

Files: `escouade-plugin.json` (manifest: id `ai.honore.vpn`, permissions with jokers, profiles, per-project settings), `src/lib.rs` (facts, profile reads, programs, waiting for the tunnel), `src/pure.rs` (TOTP, SHA-1, RFC 3339, files, OpenVPN log parsing), `src/tests.rs`, `bin/vpn-profil` (tunnel state and stop).

Flow: `agent.created`/`agent.status` → `profile_of(project, "profile")` (none: no VPN) → `profiles/get` (name, login) and `secrets/get` with `profile` (password, TOTP, `.ovpn`) → TOTP computed here → files in `tunnels/<profile name>/` of the plugin's temp folder → `unshare -Urn openvpn … --writepid` (the namespace is held by OpenVPN itself) → wait for the pid file (OpenVPN is then **running inside its new namespace**), then `slirp4netns … {pid} tap0` (without that guard it could attach to `unshare` before it leaves the machine's network) → wait for "Initialization Sequence Completed" → empty `auth` and `client.ovpn`, write `up <pid>` → leave `run.sh` and `LISEZMOI.md` (`nsenter -U -n -t <pid>`).

One tunnel per **profile**, shared by the projects that choose it: a VPN account usually allows a single session. SHA-1 is written in the plugin: the store refuses crates with a build script (`generic-array`).

```sh
cargo test
escouade-plugin validate .
escouade-plugin build .        # writes packs/ai.honore.vpn-<version>.wasm
escouade-plugin test . --wasm packs/ai.honore.vpn-<version>.wasm
```

The bench also plays profiles, multi-line secrets, jokers and the program limit. "In development › Load a folder" reads the module in `packs/`, copying nothing.

Known limits (0.2.3): a tunnel that drops by itself is not remounted in a loop (the TOTP lasts 30 s; it comes back at the next `run.sh` command, and a mount failure is never retried alone); Escouade ≥ 2.2.6; the VPN is not transparent (only commands passed through `run.sh` use it, see Escouade issue #41); the SSH pitfall (the user is "root" inside the namespace).
