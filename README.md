# Ruztpi Typing (`rtype`)

Aplikasi belajar mengetik sepuluh jari untuk Raspberry Pi 1 / Zero (ARMv6, Alpine, X11).
Bagian dari [Ruztpi OS](https://github.com/sutriadi/ruztpi-os).

- **Profil:** sampai 8 pelajar. Dipilih setiap aplikasi dibuka (F9 untuk ganti). Tiap profil punya bintang,
  progres, pengaturan, dan rekornya sendiri, yang bisa dibandingkan di tab Progres.
- **Pelajaran:** 20 tahap dari F dan J sampai kalimat, dengan 1 sampai 5 bintang. Akurasi dinilai lebih dulu.
- **Latihan pintar:** mulai dari 6 huruf tersering. Huruf baru terbuka bila semua huruf sudah mencapai target
  kecepatan, dan kata latihannya memuat huruf yang paling lambat.
- **Tes kecepatan:** 15, 30, atau 60 detik, dengan grafik per detik dan huruf yang paling sering salah.
- **Permainan Panen Kata:** ketik kata pada buah beri sebelum jatuh. Sepuluh rekor terbaik per bahasa
  disimpan beserta nama profil, gabungan semua pemain.
- **Progres:** grafik 60 sesi terakhir dan peta huruf lambat atau cepat.
- Papan ketik di layar berwarna per jari, petunjuk jari dan Shift (F2 untuk menyembunyikan).
- Latihan tersedia dalam **bahasa Indonesia dan Inggris**: tombol ID/EN di layar utama atau F7. Antarmuka mengikuti `LANG`.

KPM = kata per menit, satu kata dihitung 5 huruf. Data tiap profil disimpan di `~/.local/share/rtype/profiles/`.
Progres dari versi sebelum 0.3.0 masuk ke profil pertama yang dibuat.

## Membangun

```sh
cargo test
rustup target add arm-unknown-linux-musleabihf
sh armv6/build-armv6-musl.sh
```

Butuh `font-dejavu` saat dijalankan. Untuk Pi 1, tata letak yang didukung adalah US QWERTY.
