# Daftar tugas

Status yang digunakan adalah `todo`, `ready`, `in_progress`, `review`, `blocked` dan `done`. Coordinator memperbarui tabel setelah membaca bukti. Setiap tugas memiliki satu pemilik. Jangan menandai done karena build berhasil saja.

| ID | Status awal | Pemilik | Dependensi | Hasil penerimaan |
|---|---|---|---|---|
| N00 | done | coordinator | â€” | HEAD dan perubahan lama tercatat. Tidak ada reset atau penghapusan perubahan terdahulu |
| N01 | done | coordinator + workflow_docs | N00 | Paket workflow dan audit Aya tersedia; temuan terverifikasi dibedakan dari area yang belum diamati |
| N02 | done | coordinator | N01 | Menu fitur dan navigasi berbasis ID, kompatibel dengan ID halaman lama |
| N03 | done | coordinator + agenda_migration | N02 | Worker agenda menerbitkan snapshot ke notch melalui event loop, tanpa membuka DailyWindow |
| N04 | review | coordinator + agenda_migration | N03 | Tugas hari ini dan tanggal lain tersimpan; tugas dimuat ulang pada instance Fidra baru. Tanggal kalender tidak valid ditolak, judul kosong menonaktifkan Simpan, dan draft bertahan serta dapat dicoba ulang setelah gagal simpan. Restart proses ditutup dan executable audit yang sama dijalankan ulang; tugas kembali tampil. Menunggu review independen |
| N05 | in_progress | verifier | N02â€“N04 | Runner code checks dan review kode lulus; menu/notch serta aktivitas utama sudah diuji langsung, sisa checklist runtime dicatat di evidence |
| N06 | review | coordinator | N03 | Catatan tersimpan setelah restart; air minum tambah/undo, target, pengingat, riwayat, status gagal simpan dan retry terverifikasi di notch. Menunggu review independen |
| N07 | in_progress | coordinator | N05 | Jalur Rak di notch terverifikasi menambah/melepas referensi Cargo.toml tanpa memindahkan berkas asli; UI clipboard dan peringatan opt-in diamati. Capture clipboard dan drag-and-drop masih perlu verifikasi runtime |
| N08 | in_progress | coordinator | N07 | Tab Transfer dan Cermin & dikte dari notch terverifikasi secara visual; batas satu file 16 MiB dan opt-in izin dijelaskan. QR/session, persetujuan upload, stop, kamera, mikrofon/dikte dan izin perangkat tetap pending |
| N09 | in_progress | coordinator | N05, N08 | Control Center page ID 8 dan pengelola 11 widget page ID 9 dibuka dari notch; daftar widget digulir, Jam ditampilkan/disembunyikan, dan kontrol lock, always-on-top, ukuran, tema, opasitas serta Mode senyap diuji lalu dipulihkan. Top Bar, pengaturan sumber, integrasi perangkat dan review independen masih pending |
| N10 | review | coordinator | N05 | Aktivasi, tambah pin sebelum Dock aktif, lepas pin, ubah urutan, scroll dan opsi visual/posisi Dock sudah diamati dari notch. Profil audit kembali ke baseline; uji restart proses dan review independen masih pending |
| N11 | review | coordinator | N06â€“N10 | Runtime Settings hanya menampilkan kategori preferensi; aktivitas dibuka dari menu notch. Review independen masih pending |
| N12 | todo | belum ditugaskan | N11 | Pemeriksaan integrasi, DPI, perangkat, performa, dokumentasi dan rilis |

## Kepemilikan berkas tahap pertama

- Coordinator mengubah navigasi, MainWindow, bootstrap, preferensi, hit-test dan dokumentasi arsitektur.
- agenda_migration mengubah `src/app/daily.rs`, submodul daily dan komponen agenda.
- workflow_docs mengubah paket dokumen ini dan runner pemeriksaan.
- Reviewer tidak mengubah berkas implementasi sebelum berkoordinasi dengan pemilik.

## Bukti wajib N04â€“N05

- Mulai dari notch ringkas dan buka Agenda tanpa Settings.
- Tambah tugas untuk tanggal hari ini dan tanggal lain.
- Tandai selesai, kembali dan buka lagi.
- Hapus berdasarkan ID stabil, tanpa memengaruhi baris lain.
- Restart proses uji dan konfirmasi persistensi.
- Uji tanggal salah, judul kosong dan kegagalan penyimpanan. Draf tidak hilang saat gagal.
- Pastikan fokus keyboard dan gulir daftar tidak memicu perpindahan halaman atau penutupan mendadak.
- Tutup editor dan pastikan pin, hover serta click-through berfungsi kembali.
- Catat regresi musik, lirik, salat, notifikasi dan timer.

Status runtime dari harness ini dicatat di `evidence.md`; jangan mengubah N04/N05 menjadi done sampai alur di atas bisa diamati pada jendela Fidra.

