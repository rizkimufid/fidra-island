# Migrasi aktivitas ke notch

Tujuan pengguna adalah menyelesaikan seluruh aktivitas utama di notch. Dock tetap berada di desktop dengan aktivasi dan pengaturan dari notch. Settings menampung preferensi. Dialog pemilih berkas dan izin Windows tetap diperbolehkan.

Tahap aktif adalah penutupan acceptance N04–N11. N07 menambahkan halaman Rak & clipboard di notch; N08 memindahkan kontrol transfer ponsel, kamera dan dikte ke tab notch; N09 memindahkan Pusat kontrol dan pengelola widget ke halaman notch; N10 menambahkan pengelolaan Dock desktop dari notch; N11 menjaga Settings sebagai ruang preferensi. N12 tetap backlog hingga pemeriksaan integrasi selesai. Tidak ada klaim kesetaraan seluruh fitur Aya pada tahap ini.

## Urutan membaca

1. Baca AGENTS.md di root.
2. Baca dokumen ini, tasks.md dan contracts.md.
3. Baca evidence.md, reviews.md dan handoff.md sebelum melanjutkan pekerjaan.
4. Periksa git status serta berkas terkait. Workspace memuat perubahan terdahulu yang belum di-commit.

## Workflow

```mermaid
flowchart TD
    A[Ambil tugas ready dan catat pemilik] --> B[Implementasi sesuai kontrak]
    B --> C[Runner pemeriksaan kode]
    C --> D[Verifikasi alur dalam aplikasi]
    D --> E[Catat bukti dan versi]
    E --> F[Review oleh agent berbeda]
    F --> G{Temuan penghambat}
    G -->|Ada| B
    G -->|Tidak| H[Periksa integrasi gabungan]
    H --> I[Done dan handoff]
```

Coordinator memiliki navigasi, kontrak bersama dan integrasi. Implementer memiliki berkas fitur yang ditugaskan. Reviewer membaca hasil secara independen. Verifier menjalankan pemeriksaan dan mencatat hasil aktual. Satu berkas hanya memiliki satu penulis aktif.

Runner `scripts/check-notch.ps1` menyimpan log, exit code dan hash sumber di `target/notch-checks`. Ia berhenti pada kegagalan. Hasil kode yang lulus tidak menggantikan observasi runtime maupun review. Perubahan sumber selama pemeriksaan membatalkan hasil. Setelah perubahan baru, ulangi pemeriksaan yang terdampak dan pemeriksaan integrasi wajib. Pada Windows, build `--features ui-test-profile` dapat ditargetkan alat inspeksi UI; semua berkas profil (konfigurasi dan jurnal) dialihkan ke `target/ui-audit-profile/FidraIsland`.

Tidak ada pembatasan buatan berupa persetujuan pengguna untuk tiap tugas. Lanjutkan pekerjaan yang sudah diotorisasi. Tulis blocker teknis atau kebutuhan izin nyata dengan jelas.

