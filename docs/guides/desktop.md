# Panduan desktop Fidra Island

Saat pertama membuka aplikasi, pilih **Mulai menggunakan Fidra**. Arahkan kursor ke jam untuk membuka notch. Pilih **Fidra** di bagian atas, atau **Pengaturan Fidra** dari menu tray, untuk kembali ke pengaturan. Panah, titik navigasi dan gulir mengikuti urutan di **Halaman notch**.

## Pengaturan

- **Tampilan** mengatur posisi melayang, mode senyap, detail jam, cincin baterai, pengurangan gerakan dan indikator. Mode senyap berlaku di Fidra. Pusat notifikasi tetap menerima riwayat bila diaktifkan di tray.
- **Jadwal salat** menyediakan enam pilihan kota. Pilih kota untuk mempertahankan lokasinya saat mulai ulang. Deteksi lokasi di panel salat menggunakan layanan lokasi berbasis IP. Untuk jadwal manual, masukkan enam waktu berurutan, misalnya `04:30 05:45 12:00 15:15 18:00 19:15`. Kosongkan kolom untuk kembali menghitung jadwal lokal. Untuk adzan, masukkan lokasi absolut WAV lokal yang berhak kamu gunakan. Terbit tidak memicu audio.
- Agenda, Catatan dan Air Minum dikelola dari menu **Fitur notch**. Halaman ini menyimpan tugas bertanggal, catatan dan riwayat minum; pengingat per jam bersifat opsional dan berhenti saat target tercapai.
- **Widget**, **Dock**, **Rak & clipboard**, dan **Pusat kontrol** dibuka dari menu **Fitur notch**, bukan dari Settings. Widget dan Dock mengelola jendela desktop independen; aktivitas lain diselesaikan di notch. Baca [panduan widget](widgets.md).
- Halaman **Dock** mengatur jendela peluncur desktop melalui tab **Preferensi** dan **Sematan**. Pin dapat disiapkan saat Dock belum aktif; tab Sematan menampilkan daftar yang dapat digulir untuk mengubah urutan atau melepas aplikasi. **Buka desktop** menampilkan launcher terpisah. Halaman **Pusat kontrol** menyediakan pemutaran, volume master, mute, mode senyap, posisi melayang dan Top Bar. Aktifkan Top Bar untuk menampilkan waktu, judul dan baterai; klik bar untuk kembali ke halaman notch.

## Rak dan privasi

Buka halaman notch **Rak & clipboard**, lalu seret berkas ke notch saat halaman itu aktif, ketik lokasi berkas, atau gunakan pemilih berkas. Rak menyimpan hingga 100 referensi. **Lepas** hanya menghapus referensi. **Salin lokasi** menulis jalur ke clipboard.

Riwayat clipboard mati saat aplikasi dimulai. Jika diaktifkan, hingga 20 salinan teks baru berukuran maksimal 32 KiB dapat muncul di tab Clipboard, termasuk teks sensitif. Matikan riwayat untuk menghentikan pemantauan dan menghapus isi dari memori aplikasi.

Cermin menggunakan kamera selama pratinjau. Hentikan dengan tombol **Hentikan**, pindah tab, atau tinggalkan halaman notch. Dikte memproses satu ucapan melalui Windows dan dapat menggunakan pengenalan online sesuai pengaturan sistem. Fidra tidak menyimpan rekaman suara atau video.

## Transfer ponsel ke PC

1. Sambungkan kedua perangkat ke jaringan privat tepercaya. Transfer memakai HTTP tanpa enkripsi. Siapa pun yang melihat tautan dapat mengirim permintaan selama sesi berlangsung.
2. Pilih halaman notch **Rak & clipboard**, buka tab **Transfer**, lalu tekan **Mulai**. Pindai QR menggunakan ponsel. Sesi memiliki jalur acak dan berlaku lima menit.
3. Kirim satu berkas hingga 16 MiB. Nama dinormalisasi di halaman pengirim. Periksa nama dan ukuran di PC sebelum memilih **Terima** atau **Tolak** dalam 60 detik.
4. Fidra menampung kiriman dalam memori sebelum persetujuan. Berkas yang diterima disimpan di `%APPDATA%\FidraIsland\Transfers` dengan akhiran `.received`. Periksa sumber dan jenis berkas sebelum mengganti nama. Aplikasi tidak membuka kiriman secara otomatis.
5. Pilih **Akhiri** atau tinggalkan halaman Rak. Dukungan bergantung pada rute IPv4 privat dan kebijakan jaringan Windows.

## Penyimpanan

Di bawah `%APPDATA%\FidraIsland`, preferensi berada di `config.json`, data harian di `daily.json`, referensi di `shelf.json`, dan tata letak di `widgets.json` serta `dock.json`. Catatan dan referensi berkas disimpan sebagai teks biasa. Tidak ada integrasi Keuangan Ayasa.
