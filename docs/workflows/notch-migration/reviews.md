# Review independen

## Review integrasi N02–N04

| ID | Tugas | Versi/hash | Dampak | Temuan dan cara reproduksi | Pemilik perbaikan | Bukti pemeriksaan ulang | Status |
|---|---|---|---|---|---|---|---|
| R-N04-01 | N04 | Source manifest `6D6016D876972FA2D19F3DC3263AD83AFB3C8989DA17E65E1C3F925EAEF76A64` | sedang | Toggle pin menggunakan state snapshot `is_pinned` dari callback. Saat editor aktif, perubahan pin dapat dibatalkan oleh snapshot stale. | coordinator | Kondisi diubah untuk membaca `w.get_is_pinned()` langsung; `cargo clippy`, tests dan build lulus sesudahnya. | fixed |
| R-N02-01 | N02 | Source manifest `6D6016D876972FA2D19F3DC3263AD83AFB3C8989DA17E65E1C3F925EAEF76A64` | sedang | Prioritas lebar prayer-page mengalahkan menu fitur yang terbuka; item menu dapat terpotong pada halaman Salat. | coordinator | Prioritas layout menu-open dipindah di atas prayer-page; pemeriksaan kode gabungan lulus. Visual belum dapat diamati. | fixed, runtime pending |

Keputusan reviewer independen: dua temuan kode ditutup. Tidak ada temuan kode berstatus tinggi atau sedang yang tersisa dari review yang dilakukan. Keputusan ini tidak mengesahkan alur runtime, penyimpanan setelah restart, atau parity visual; N04/N05 tetap belum done sampai blocker UI di `evidence.md` terselesaikan.

Reviewer harus berbeda dari penulis implementasi. Baca kontrak, diff terhadap baseline kerja, bukti dan batas verifikasi sebelum memberikan keputusan.

## Catatan self-audit N10 (bukan review independen)

- Audit runtime menemukan alur tidak konsisten: tombol **Sematkan aplikasi** tampak aktif saat Dock nonaktif, tetapi hasil native picker dibuang oleh pemeriksaan `settings.enabled`; state `picking` juga tidak dirender kembali ke notch. Ini dapat direproduksi pada build N10 sebelum koreksi dengan Dock `enabled: false`.
- Perbaikan melepas syarat aktivasi Dock saat menyimpan pin dan hanya menolak hasil jika pengaturan belum selesai dimuat; state picker dan status tetap dirender. Setelah koreksi, alur pin Notepad dari notch tersimpan saat Dock nonaktif. Pin kedua dan ketiga juga tersimpan.
- Setelah diff terbaru, audit runtime mengonfirmasi tab Preferensi/Sematan, daftar tiga pin, serta wheel scroll pada daftar. Kode gate dan feature build lulus; profil audit dipulihkan.
- Ini pemeriksaan oleh coordinator yang juga membuat perubahan. Belum ada reviewer berbeda yang memeriksa diff terbaru; karenanya N10 tidak mendapat keputusan independen dan tetap `review`.

## Hal yang diperiksa

- Alur pengguna selesai dari notch.
- Fokus keyboard dan dismissal sesuai status editor.
- Model worker tidak bergantung pada jendela terpisah.
- Tidak ada UI blocking, worker duplikat, pembaruan terlambat yang merusak state atau pelanggaran geometri.
- Persistensi mempertahankan data lama dan tidak menghapus draf sebelum penyimpanan berhasil.
- ID halaman dan urutan konfigurasi kompatibel.
- Pemeriksaan otomatis mencakup versi gabungan, bukan hanya berkas salah satu agent.
- Dokumentasi menyebut hasil dan keterbatasan secara akurat.

## Format temuan

| ID | Tugas | Versi/hash | Dampak | Temuan dan cara reproduksi | Pemilik perbaikan | Bukti pemeriksaan ulang | Status |
|---|---|---|---|---|---|---|---|

Dampak tinggi memblokir penggunaan, menyebabkan kehilangan data atau melanggar invariant. Dampak sedang merusak alur utama atau menghasilkan bukti yang menyesatkan. Dampak rendah mencakup ketidakkonsistenan tampilan yang tidak menghalangi aktivitas.

Temuan tinggi dan sedang harus diselesaikan sebelum done. Jika lingkungan mencegah pemeriksaan, catat blocked atau pending beserta alasannya. Jangan menutup temuan hanya karena penulis mengaku telah memperbaikinya.

Keputusan akhir mencatat reviewer, tanggal, hash sumber yang diperiksa, temuan tersisa dan apakah tugas memenuhi penerimaan.


## Self-audit N06 (belum independen)

- Diff `ui/components/productivity_page.slint` diperiksa bersama hasil screenshot runtime. Temuan sedang: panel Catatan yang tidak terlihat tetap menerima stretch sehingga halaman Air minum memotong target dan riwayat. Perubahan tinggi/stretch bersyarat berdasarkan page ID memperbaiki tampilan; setelahnya tombol tambah/undo, target, pengingat, status, riwayat dan retry setelah write failure terlihat dan berfungsi di notch.
- Code runner setelah perubahan: `target/notch-checks/20261212-n06-runner-review`, status `passed-code-checks`, manifest `148D0D88B6383AFFD39FAEC37F03A812C0A09C7D8B467F4E40362A692B148F51`. Pemilik perubahan juga melakukan audit ini; keputusan independen masih pending dan N06 tidak ditandai done.
- Audit N10 tambahan mengubah dan mengembalikan opsi running, magnification, auto-hide, top, size, transparency, radius, dan tint dari notch serta membuka Dock desktop. Percobaan restart memperlihatkan Alt+F4 pada root menyisakan Dock; proses tidak dapat dihentikan dari harness shell yang menolak CIM/tasklist. Ini bukti lifecycle yang pending, bukan kelulusan restart.
