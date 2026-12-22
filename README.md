# riff-rs

<img src="assets/logo-sigil/logo_256.png" width="128" alt="Logo riff-rs">

> Rebuild tidak resmi dari [Riff](https://github.com/rootscripts/riff) karya **rootscripts**, ditulis ulang dalam Rust.
> Tidak berafiliasi dengan proyek aslinya. Ide, tampilan, dan perilaku aplikasi berasal dari Riff.

Riff (pemutar musik desktop) versi full Rust: egui/eframe untuk UI, rodio untuk audio.

## Fitur

- Musik lokal: folder sebagai playlist, Liked songs, Jump back in, Now Playing, Queue.
- Streaming YouTube Music dan SoundCloud: ketik di kotak search, pilih tab sumber.
- Playlist sendiri: Create, lalu New playlist. Klik kanan lagu untuk Add to playlist, Play next, atau Add to queue.
- Import playlist dari link YouTube, YouTube Music, SoundCloud, atau Spotify: Create, lalu Import playlist from link.
- Efek (ikon slider di kiri bawah): preset Riff (Slowed + reverb, Nightcore, dll.), speed, pitch, reverb, echo, 8D, distortion, EQ 10 band.
- Lirik sinkron dari LRCLIB (ikon mic). Klik baris untuk lompat ke bagian itu.
- Settings (ikon gear): warna aksen, background, visualizer, Discord Rich Presence, Last.fm scrobble, cache.

## Syarat streaming

Butuh yt-dlp, ffmpeg, dan Node.js di PATH, atau taruh `yt-dlp.exe` dan `ffmpeg.exe` di sebelah `Riff.exe`:

    scoop install yt-dlp ffmpeg nodejs

## Update

Riff mengecek versi baru saat dibuka. Update dipasang dari Settings, About.

## Build

    cargo build --release

Toolchain GNU butuh MinGW di PATH (`scoop install mingw`). `windres` dari MinGW juga dipakai untuk memasang ikon ke exe.

## Rilis

Naikkan `version` di `Cargo.toml`, lalu:

    .\release.ps1 -Notes "Isi perubahan"

## Lisensi

[MIT](LICENSE). Hak cipta Riff asli milik rootscripts.
