# Handoff tahap migrasi

Tahap aktif adalah penutupan acceptance N04â€“N11. Pengguna sudah menyetujui implementasi bertahap. Seluruh aktivitas utama harus dapat selesai di notch. Dock desktop diakses dan diatur dari notch.

Baseline kerja berisi implementasi terdahulu yang belum di-commit. Jangan melakukan reset, menghapus berkas baru atau menganggap seluruh diff milik tahap ini.

## Checkpoint terbaru: perbaikan N10

- Audit runtime pada build `target/dock-tabs-review-v2` menemukan dan memperbaiki bug: pemilih pin Dock sebelumnya membuang hasil ketika Dock belum aktif. Pin kini bisa dikonfigurasi lebih dulu.
- Tab Preferensi/Sematan, alur pin saat Dock nonaktif dan daftar tiga item yang dapat digulir terverifikasi. Data uji di profil `ui-test-profile` telah dipulihkan (`enabled: false`, `pins: []`; `last_page: 0`).
- Semua gate default lulus: fmt, Clippy `-D warnings`, 55 test, rustdoc, diff check, dan batas sumber. Build feature audit berhasil; 56 feature tests lulus.
- N10 tetap `review`, menunggu reviewer independen serta pemeriksaan restart. N04â€“N09 dan N11 masih punya acceptance/runtime yang tercantum di `tasks.md` dan `evidence.md`; N12 masih backlog.
- N04 mendapat bukti tambahan: tanggal salah ditolak, tugas hari ini dan `2026-12-13` tersimpan, instance baru memuat jurnal, dan judul kosong menonaktifkan Simpan. Kegagalan tulis kini diuji langsung: editor mempertahankan draft, retry berhasil, dan `.tmp` dibersihkan. Profil audit kembali kosong. Restart proses yang benar-benar berhenti telah terverifikasi pada executable audit yang sama. N04 menunggu review independen.

## Pekerjaan sesi ini

- Coordinator mengerjakan navigasi dan integrasi.
- agenda_migration mengerjakan worker agenda serta komponen agenda.
- workflow_docs menyiapkan paket dokumentasi dan runner.
- Review independen serta observasi aplikasi harus dilakukan setelah integrasi.

## Status setelah integrasi N02â€“N07 (2026-12-12)

- N01 dan N02 done; N03 done; N04 menunggu verifikasi runtime; N05 blocked pada observasi UI. Detail status ada di `tasks.md` dan `evidence.md`.
- Runner gabungan lulus. Source manifest: `6D6016D876972FA2D19F3DC3263AD83AFB3C8989DA17E65E1C3F925EAEF76A64`; artefak berada di `target/notch-checks/20261212-121720-880`.
- Reviewer independen menemukan dan menutup dua temuan navigasi/interaksi; keputusan tercatat di `reviews.md`.
- N06 menambah halaman Catatan dan Air Minum ke carousel, memindahkan sumber data widget ke MainWindow, dan menghapus DailyWindow dari navigasi pengguna.
- Audit source `ui-test-profile` lulus. Runtime menu dan halaman Catatan/Air minum/Agenda terverifikasi di notch; catatan bertahan setelah restart, air minum dapat di-undo, dan agenda dapat ditambah/diselesaikan/dihapus. Dock desktop juga berhasil dibuka lewat jalur notch. Tugas agenda setelah restart, tanggal/error, serta sebagian kontrol air masih perlu diuji.
- Profil terisolasi berada di `target/ui-audit-profile/FidraIsland`. Gunakan feature `ui-test-profile` sebelum mengirim aksi yang menulis, dan cek path dengan test khusus.
- N07â€“N09 sedang dikerjakan: Rak/clipboard, transfer/capture/dikte, Pusat kontrol dan pengelola widget memiliki kontrol di notch. Runtime clipboard, drop, transfer LAN, perangkat capture, pengaturan widget dan Top Bar masih perlu diuji. N10â€“N12 backlog. Tidak ada klaim seluruh fitur Aya sudah parity.
- Verifikasi sumber terbaru: `target/notch-checks/20261212-n09-in-notch`, manifest `D974B298E5FEBB002EEF221149C678293D86354160195920A3141E15E5B0FEF1`; format, Clippy, 55 default tests, rustdoc, whitespace dan batas sumber lulus. `cargo check --offline --features ui-test-profile` serta 56 feature tests juga lulus. Runtime acceptance dan independent review masih pending.
- Build `ui-test-profile` terbaru menampilkan menu dengan page Dock, dan halaman `Dock desktop` langsung terbuka dari menu notch. Aktivasi Dock membuka jendela `Fidra Dock`; pemilih aplikasi terbuka dari halaman notch; pin aplikasi berhasil ditambah/dilepas dan dua pin berhasil ditukar urutannya lewat panah. Toggle transparansi juga menulis state yang diharapkan ke `dock.json`. Profil audit berakhir pada `enabled: false`, `pins: []`, `soft: false`. Uji restart, opsi visual lain, DPI, serta independent review masih pending.
- N11 menghapus kategori RUANG KERJA beserta callback shortcutnya dari Settings. Build audit baru sudah menunjukkan hanya empat kelompok preferensi dan urutan/visibilitas halaman; `Halaman notch` tetap mengatur page order, bukan membuka aktivitas. Code gates lulus, N11 menunggu independent review.

## Cara melanjutkan

1. Baca README, tasks, contracts, evidence dan reviews.
2. Periksa live git status dan pesan coordinator untuk perubahan kepemilikan.
3. Jalankan runner setelah penulis selesai mengubah sumber.
4. Jalankan acceptance task aktif pada build yang sama dan catat hash-nya.
5. Catat hasil aktual, temuan, perbaikan dan pemeriksaan ulang.
6. Perbarui status tugas dan handoff sebelum sesi berakhir.

Lanjutkan task berstatus `in_progress` atau `review` dari `tasks.md`; rujuk bukti dan batasnya di `evidence.md`. N04 restart sudah diverifikasi; N04, N06, N10 dan N11 menunggu review independen, sementara DPI/perangkat dan acceptance N08 masih terbuka. Jangan menyatakan seluruh migrasi selesai.


## Checkpoint terbaru: N06 Air minum

- Self-review runtime menemukan panel tersembunyi tetap mengambil tinggi di Slint dan menyembunyikan target/riwayat. Layout diubah agar stretch mengikuti halaman aktif; status simpan/gagal tampil di notch.
- Air minum diuji: tambah, undo, target +/-, toggle pengingat, riwayat; kegagalan atomic write menampilkan pesan dan retry berhasil setelah tujuan dipulihkan.
- Profil `ui-test-profile` dipulihkan: `daily.json` kosong, `desktop.last_page: 0`, Dock nonaktif tanpa pin. Semua empat gate default lulus; source manifest dan binary hash ada di evidence.
- N06 berstatus `review`, menunggu reviewer independen. Pengingat periodik, pergantian tengah malam, dan audit integrasi N12 masih belum diuji.

## Progress N07: Rak & clipboard

- Runtime notch menambah dan melepas referensi absolut `Cargo.toml`; file tetap di tempat, dan `shelf.json` kembali `{}`. Tab clipboard dan penjelasan opt-in terlihat.
- Clipboard capture tidak dinyalakan pada host karena akan menginspeksi semua teks clipboard sesi pengguna. Uji capture menggunakan konten dummy khusus masih perlu dilakukan di profil terisolasi tanpa menyentuh clipboard host; drag-and-drop serta native picker juga pending.

## Progress N09: Control Center dan Widget

- Runtime membuka Control Center dan Widget dari menu notch. Daftar 11 widget dapat digulir; Jam dapat ditampilkan dan disembunyikan sebagai desktop window. Lock, always-on-top, ukuran, tema/opasitas, serta Mode senyap diuji dan dipulihkan.
- Transport media/volume host dan Top Bar tidak diuji. Widget source, DPI/multi-monitor, dan review independen masih pending. Profil audit dikembalikan ke baseline tanpa `widgets.json` atau jendela widget aktif.

## Progress N10: opsi Dock dan lifecycle restart

- Runtime menguji opsi running, magnification, auto-hide, always-on-top, ukuran, transparansi, sudut dan tint dari notch. Dock window tampil sebagai surface desktop terpisah; tidak ada aplikasi yang dijalankan.
- Alt+F4 pada root menutup notch tetapi meninggalkan Dock. Alt+F4 pada Dock menjalankan aksi off dan menutup jendela. Restart proses belum dibuktikan; CIM/tasklist tidak dapat dipakai dari shell audit.
- Konfigurasi profil audit dipulihkan tepat ke snapshot baseline (Dock off, tanpa pin, opsi default, last page 0). Lanjutkan N10 dengan review independen serta verifikasi shutdown/restart melalui jalur Quit tray.

## Progress N08: halaman transfer dan capture

- Tab Transfer dan Cermin & dikte teramati dari notch. UI menyebut batas 16 MiB dan bahwa izin Windows baru diminta saat kamera/dikte digunakan.
- Sesi transfer/server, upload consent, kamera dan mikrofon tidak diaktifkan; alur perangkat, jaringan, stop/cancel, izin dan QR tetap pending acceptance N08.
- Profil audit dikembalikan ke default setelah observasi. Jangan menganggap UI-only audit sebagai bukti alur transfer/capture berfungsi.
