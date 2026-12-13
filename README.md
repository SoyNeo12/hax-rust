# PandaRust

Cliente nativo de HaxBall escrito en Rust para Windows. El juego se dibuja con
Macroquad, usando la GPU. Sólo se abre una ventana WebView2
temporal cuando el servidor pide un captcha (se cierra al terminar el captcha, asi que no consume memoria).

## Qué incluye

- Salas públicas, invitaciones por enlace y exportación de replays `.hbr2` a `MP4/MOV/WEBP` y más.
- Canchas custom, plugins (si sos hoster) y mucho más.
- Música integrada, sin anuncios y sin costo.
- Rich Presence y actualizador contra las nuevas versiones de la app.

## Compilar

Hace falta Rust, MSYS2 MINGW64 y el SDK compartido de FFmpeg 6.1. En
PowerShell, desde la raíz del repositorio:

```powershell
.\tools\windows-gnu.ps1
cargo run --release --locked -p hb-app
```

El binario queda en `target\release\panda-hb.exe`. Si lo vas a mover a otra
carpeta, copiá también `version.txt`, las DLL de FFmpeg y
`WebView2Loader.dll`.

## Licencia

MIT - [LICENSE](LICENSE).
