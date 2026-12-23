# Sigil

<img src="assets/logo-sigil/logo_256.png" width="128" alt="Logo Sigil">

Pemutar musik desktop full Rust: egui/eframe untuk UI, rodio untuk audio.

## Fitur

- Musik lokal: folder sebagai playlist, Liked songs, Jump back in, Now playing, antrean.
- Streaming YouTube Music dan SoundCloud: buka Search, ketik, pilih tab sumber.
- Playlist sendiri: tombol + di Library, lalu Create playlist. Klik kanan lagu untuk Add to playlist, Play next, atau Add to queue.
- Import playlist dari link YouTube, YouTube Music, SoundCloud, atau Spotify: tombol + di Library, lalu Import playlist.
- Efek (Settings and audio di kiri bawah): preset (Slowed + reverb, Nightcore, dll.), speed, pitch, reverb, echo, 8D, distortion, EQ 10 band.
- Lirik sinkron dari LRCLIB (ikon lirik di pemutar). Klik baris, atau garis lengkung di tepi cover, untuk lompat ke bagian itu.
- Settings: warna aksen, background, visualizer, Discord Rich Presence, Last.fm scrobble, cache.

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

[MIT](LICENSE). Font [Inter](https://rsms.me/inter/) memakai [SIL Open Font License](assets/ui/OFL.txt).
