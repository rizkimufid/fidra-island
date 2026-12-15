# Kontrak integrasi

Keputusan pengguna adalah aktivitas utama selesai di notch dan Dock tetap tampil di desktop. Root OS window tetap 680 × 220 logical pixels. Editor, daftar dan pemilih tanggal memakai ruang konten notch, subhalaman atau gulir.

## Identitas dan navigasi

Pertahankan arti ID musik 0, salat 1, notifikasi 2 dan waktu 3. Coordinator memiliki penambahan ID bertipe dan serialisasinya. Jangan menggeser arti konfigurasi lama ketika menambah halaman. Semua navigasi memakai daftar yang sama untuk pemilih fitur, panah, gulir, visibilitas dan urutan.

Editor menahan notch tetap terbuka saat menerima input. Status edit bukan preferensi pin persisten. Kembalikan aturan hover setelah editor ditutup. Hit-test wajib mengikuti geometri yang terlihat dalam logical pixels.

## Agenda tahap pertama

Kontrak awal integrasi MainWindow memakai model `agenda-tasks`, `agenda-today`, `agenda-status` dan `agenda-ready`. Callback `agenda-add(title,date)` mengirim perintah, sedangkan `agenda-change(id,remove)` mengubah baris dengan ID stabil. Implementer dan coordinator wajib mendokumentasikan tambahan yang diperlukan untuk acknowledgment penyimpanan.

Komponen AgendaPage menerima state tersebut dan mengekspor status editing. Semua perubahan journal dilakukan oleh worker tunggal. Penerimaan perintah ke channel tidak berarti data berhasil disimpan. Draf hanya dibersihkan setelah acknowledgment sukses. Kesalahan penyimpanan ditampilkan dan input tetap dapat dicoba ulang.

Tanggal di input memakai YYYY-MM-DD dengan validasi tanggal kalender. Daftar dapat digulir dalam notch. Pembaruan worker kembali melalui Weak::upgrade_in_event_loop. Model agenda tidak boleh bergantung pada terbukanya DailyWindow. Data daily.json dan summary widget lama tetap kompatibel.

## Catatan dan air minum

Halaman Catatan dan Air Minum adalah ID 5 dan 6; ID 0–4 tidak berubah. Catatan hanya ditulis setelah aksi Simpan dan draft tidak dibuang jika penulisan gagal. Air minum memakai data hidrasi dan target yang telah ada, termasuk undo transaksi terakhir, riwayat per hari, serta pengingat; seluruh perubahan memakai worker jurnal yang sama. Nilai tujuan dibatasi 250–10.000 ml. Menu Settings mengelola visibilitas dan urutan halaman, sementara pengguna menyunting isi catatan dan mencatat minum dari notch.

## Rak dan clipboard

Halaman Rak & clipboard memakai ID 7 dan berbagi navigasi yang sama. Referensi berkas adalah path lokal; Fidra tidak memindahkan atau menghapus berkas asli. Pengguna dapat memasukkan path, membuka native file picker, atau menjatuhkan berkas pada notch saat halaman Rak aktif. Dialog berjalan di luar thread UI dan penyimpanan referensi di worker. Draf path tetap tersedia sampai worker mengonfirmasi simpan berhasil; kegagalan baca `shelf.json` membuat halaman nonaktif dan tidak boleh dianggap sebagai rak kosong yang dapat ditimpa. Drag-and-drop pada notch masih memerlukan verifikasi runtime.

Riwayat clipboard hanya aktif setelah pengguna menyalakannya, merekam teks sampai 32 KiB, menyimpan maksimum 20 item hanya dalam memori, dan berhenti memeriksa clipboard saat dinonaktifkan. UI menjelaskan bahwa semua teks tersalin, termasuk teks sensitif, akan ditangkap. Tab Transfer menampilkan QR/link, menerima satu unggahan maksimum 16 MiB, meminta persetujuan sebelum menulis, dan membatasi sesi ke IPv4 privat selama paling lama lima menit. Tab Cermin meminta akses kamera hanya saat dimulai; dikte memakai pengenal Windows satu ucapan. Berpindah halaman atau tab tools membatalkan sesi yang sedang berjalan. Uji perangkat nyata tetap menjadi bagian acceptance N08.

## Kontrak lintas tahap

Jangan menggandakan worker ketika halaman dibuka ulang. Pengaturan Dock dan widget berbagi model dengan tampilan desktop. Kamera berhenti saat meninggalkan halamannya. Hasil dikte terlambat diabaikan setelah pembatalan. Sesi transfer berakhir saat meninggalkan halaman transfer dengan pemberitahuan kepada pengguna. Detail tahap berikutnya dikunci sebelum penulis paralel memulai perubahan.

## Pusat kontrol N09

Pusat kontrol menjadi page ID 8 tanpa mengubah ID 0–7. Kontrol media, volume, mute, mode senyap, floating, Top Bar dan shortcut Pengaturan harus memakai callback dan state yang sama dengan implementasi lama. Top Bar tetap merupakan surface desktop; kliknya membuka page 8 di notch. Pengelolaan widget harus dapat dijalankan dari notch; widget desktop sendiri tetap window independen.

Widget settings menjadi page ID 9. Dari notch, pengguna memilih satu dari 11 widget, mengaktifkan atau menyembunyikan, mengunci posisi, mengatur always-on-top, ukuran, tema, opasitas, reset posisi, serta sumber Cuaca/Galeri. Jendela widget tetap terpisah di desktop. `widgets.json` dan posisi monitor yang sudah tersimpan tetap kompatibel.

