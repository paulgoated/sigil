# Sigil

<img src="assets/logo-sigil/logo_256.png" width="128" alt="Logo Sigil">

> Rebuild tidak resmi dari [Riff](https://github.com/rootscripts/riff) karya **rootscripts**, ditulis ulang dalam Rust.
> Tidak berafiliasi dengan proyek aslinya. Ide, tampilan, dan perilaku aplikasi berasal dari Riff.

Pemutar musik desktop full Rust: egui/eframe untuk UI, rodio untuk audio.

## Fitur

- Musik lokal: folder sebagai playlist, Liked songs, Jump back in, Now Playing, Queue.
- Streaming YouTube Music dan SoundCloud: ketik di kotak search, pilih tab sumber.
- Playlist sendiri: Create, lalu New playlist. Klik kanan lagu untuk Add to playlist, Play next, atau Add to queue.
- Import playlist dari link YouTube, YouTube Music, SoundCloud, atau Spotify: Create, lalu Import playlist from link.
- Efek (ikon slider di kiri bawah): preset Riff (Slowed + reverb, Nightcore, dll.), speed, pitch, reverb, echo, 8D, distortion, EQ 10 band.
- Lirik sinkron dari LRCLIB (ikon mic). Klik baris untuk lompat ke bagian itu.
- Settings (ikon gear): warna aksen, background, visualizer, Discord Rich Presence, Last.fm scrobble, cache.

## Syarat streaming

Lagu dari YouTube dan SoundCloud butuh yt-dlp, ffmpeg, dan Node.js. Sigil bisa mendownload yang belum ada (paling banyak 119 MB): tekan tombol Download yang muncul saat memutar lagu, atau buka Settings, Storage.

File-nya masuk ke folder `tools` di sebelah `Sigil.exe` setelah SHA-256-nya dicek. Sumbernya [yt-dlp](https://github.com/yt-dlp/yt-dlp), [ffmpeg dari Shaka Project](https://github.com/shaka-project/static-ffmpeg-binaries), dan [Node.js](https://nodejs.org). Kalau program itu sudah ada di PATH, Sigil memakainya.

Kalau lagu tiba-tiba gagal dimuat, tekan Update yt-dlp di halaman yang sama.

## Update

Sigil mengecek versi baru saat dibuka. Update dipasang dari Settings, About.

## Build

    cargo build --release

Toolchain GNU butuh MinGW di PATH (`scoop install mingw`). `windres` dari MinGW juga dipakai untuk memasang ikon ke exe.

## Rilis

Naikkan `version` di `Cargo.toml`, lalu:

    .\release.ps1 -Notes "Isi perubahan"

## Lisensi

[MIT](LICENSE). Hak cipta Riff asli milik rootscripts.
