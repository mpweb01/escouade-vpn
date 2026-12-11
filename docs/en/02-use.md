# Use

## Send a command through the VPN

Once the tunnel is up, the plugin leaves a `run.sh` script per profile in its own folder: `~/.escouade/plugin-temp/ai.honore.vpn/tunnels/<profile>/run.sh`. `vpn-profil --scripts` lists them with their full path, and the plugin journal prints it too:

```sh
sh <path>/run.sh ssh my-server uptime
sh <path>/run.sh curl -sS http://10.0.0.1/
```

The script waits for the tunnel (90 s at most), then runs the command **inside** its network namespace. Without it, the command uses the normal network and cannot reach the VPN.

## Tell the agent

Escouade gives plugins no way to write in an agent's folder, so the plugin cannot tell the agent itself. Add a line to the project's `CLAUDE.md` (or `AGENTS.md`), with the path from `vpn-profil --scripts`: *Servers behind the VPN are reached with `sh <path>/run.sh <command>`.* A `LISEZMOI.md` beside `run.sh` can be read by the agent. The path holds only the project id and stays the same between sessions.

## Pitfall: SSH, scp and rsync

To configure the network without root, the namespace presents your user as "root" (a user namespace). SSH therefore looks in `/root/.ssh`: it finds neither `~/.ssh/config` (an alias such as `ia` is not recognised), nor your keys, nor `known_hosts`. Give everything explicitly, with absolute paths:

```sh
sh <path>/run.sh ssh -F /dev/null -o BatchMode=yes -o IdentitiesOnly=yes \
  -i /home/<you>/.ssh/<key> -o UserKnownHostsFile=/home/<you>/.ssh/known_hosts \
  <user>@<ip address> <command>
```

The same options apply to `scp` and `rsync`. `curl`, `ping` and clients that do not use your home folder are unaffected. The plugin cannot fix this: it would need the `uidmap` tool, installed with root rights.

## Cut the VPN

There is no button: a third-party plugin has no screen of its own in Escouade. Four ways to cut it, from the gentlest to the most radical:

| Way | Effect |
| --- | --- |
| **Automatic**: no active agent in the project | An agent is "active" while it works (`running`) or waits for your answer (`waiting`); `idle`, `done` and `error` do not count. After `idle_minutes` minutes with no active agent (15 by default, a plugin setting or the project's `.escouade.yml`; `0` = never), the tunnel is cut. If an agent resumes, the cut is cancelled. |
| **Close the project** in Escouade | The tunnel is cut at once, unless another open project uses the same profile. |
| **`vpn-profil --arreter [name]`** | Cuts one profile's tunnel, or all with no argument. Only stops the process if it really is an `openvpn`. |
| **Disable or reload the plugin** | Cuts every tunnel of every project (the programs die with the plugin). |

A tunnel cut for inactivity comes back by itself: `run.sh` asks the plugin to remount it and waits up to 90 s. While a command runs through `run.sh`, the cut is postponed. A tunnel that failed to mount (`failed: …`, e.g. credentials refused) is not retried: fix the cause, then create an agent.


One tunnel per VPN profile, shared by every project using that profile and by their agents. A VPN account usually allows a single session: two tunnels of the same account would push each other out (the server gives both the same address and only one works). Other projects, your browser and your programs cannot use it. It stops with Escouade or when the project is closed.

## Change profile or setting

In **Settings › Projects › *project* › Plugins**, change the profile or the cut delay. The profile is read when the tunnel comes up: to make a project switch VPN at once, close the project, or cut the tunnel with `vpn-profil --arreter <name>`.
