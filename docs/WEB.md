# Animatra in the browser

```sh
animatra web                               # this computer only, port 8787
animatra web --listen 192.168.1.20:8787    # also reachable from your network
```

![Animatra in the browser](web.png)

It prints a link with a private key. The browser remembers the key, so afterwards the address without it is
enough. The page works on computers, tablets and phones, in English, Spanish and French.

The page has three sections: **Project** (title, style, video size, voices, music, saved projects and the disk space of each file), **Editing** (script,
film, cameras and timeline) and **Characters** (the cast, their look, and improvements with AI).

The browser draws the film with the graphics card of the device where you open it (WebGL 2). Projects,
sounds, exports and the assistant stay on the computer that runs Animatra. If the application is already
open, with or without a window, the page works on that same project; if not, it starts one without a window.

| In the page | On the computer |
|---|---|
| Projects and saving | The `Animatra` folder of your user, and the folder of the open project |
| Export video | Saved next to the project; then you can download it |
| Disk space | The files of the open project by folder: project, videos, voices and sounds. It marks what is missing and what is no longer used, which you can delete |
| Assistant | Claude Code of that computer, limited to the tools of Animatra |

## Safety

- **Whoever has the link can edit your projects** and use the assistant with your account. Do not share it.
- By default it listens only on this computer. With `--listen`, choose the address of a private network or
  VPN. The connection is not encrypted: to publish it on the Internet, put it behind a server with HTTPS.
- To change the key, stop it, delete `web.key` from the settings folder (`~/.config/animatra` on Linux) and
  start it again.
