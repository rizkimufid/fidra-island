# Bukti pemeriksaan

## Baseline

Pada awal tahap ini, HEAD adalah `605fa682d8685cdf5251c65bab45e7f7f5731af2`. Workspace sudah memuat modifikasi dan berkas baru dari rekonstruksi sebelumnya. Jangan menyamakan HEAD dengan keadaan aplikasi yang diuji. Runner menyertakan status worktree dan hash berkas sumber agar hasil dapat diidentifikasi.

Inspeksi awal menemukan daftar navigasi empat halaman pada page_switcher, serta callback Preferences yang membuka DailyWindow, WidgetManager, Dock, Shelf dan ControlCenter. Ini mendukung laporan pengguna bahwa fitur belum dapat digunakan sepenuhnya di notch.

Audit Aya terdahulu ada di `docs/design/aya-audit.md`. Observasi tersebut belum mencakup alur agenda di notch secara lengkap. Jangan mengarang hasil perbandingan atau menyebut perilaku belum diamati sebagai parity.

## Hasil tahap aktif

| Pemeriksaan | Status | Bukti |
|---|---|---|
| Runner parsing PowerShell | pass | Parser PowerShell menerima scripts/check-notch.ps1 tanpa error pada 2026-12-12 |
| Runner eksekusi dan penanganan kegagalan | pass | `scripts/check-notch.ps1` selesai dengan status `passed-code-checks`; exit code 0 |
| Empat pemeriksaan Cargo | pass | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (55 lulus), `cargo doc --no-deps` dengan `RUSTDOCFLAGS=-D warnings`; seluruh exit code 0 |
| Diff whitespace | pass | `git diff --check`, exit code 0 |
| Batas sumber | pass | Seluruh `.rs`/`.slint` di bawah 500 baris fisik |
| Enumerasi dan screenshot notch | pass | Build Windows `ui-test-profile` tampil di `cua.listWindows()` dan screenshot root 680 Ã— 220 berhasil ditangkap. |
| Alur agenda, catatan dan air di notch | partial pass | Menu dan halaman tampil; catatan disimpan dari notch, air minum ditambah/undo, agenda ditambah/selesai/dihapus. Kasus yang tersisa ada di bawah. |
| Persistensi setelah restart | partial pass | Isi Catatan tetap ada setelah restart pada profil audit. Persistensi task setelah restart belum diuji. |
| Fokus, hover, pin dan click-through | pending | HWND dapat ditargetkan sekarang, tetapi fokus keyboard, hover, pin, click-through dan DPI belum diuji. |
| Review independen | pass with fixes | Reviewer independen menemukan dua masalah navigasi/interaksi; keduanya diperbaiki sebelum code checks, lihat `reviews.md` |

## Implementasi N06

- ID halaman baru: Catatan `5`, Air Minum `6`; arti ID 0â€“4 tetap. Menu fitur, carousel, pengaturan urutan/visibilitas, label dan ikon sudah diperluas.
- Isi catatan, transaksi hidrasi, target, pengingat dan history dikirim ke worker jurnal yang sama. Widget membaca snapshot `MainWindow`; DailyWindow dan launcher â€œAgenda & minumâ€ di Settings sudah dihapus.
- UI catatan memiliki mode Edit/Simpan/Batal, menjaga draft saat write gagal, dan mengunci interaksi notch saat mengedit. Air Minum menyediakan tambah cepat, undo, target, pengingat dan history.
- Verifikasi runtime build terbaru (2026-12-12): menu fitur muncul saat startup dan menyediakan Musik, Jadwal salat, Notifikasi, Waktu, Agenda, Catatan, dan Air minum. Halaman Catatan dapat dibuka, diedit, disimpan, lalu tetap berisi nilai yang sama setelah proses ditutup dan dibuka ulang. Halaman Air minum berhasil menambah 150 ml lalu undo hingga kembali 0 ml. Agenda berhasil menambah tugas untuk hari ini, menandainya selesai dan menghapusnya. Semua aktivitas tersebut dilakukan dari notch. Catatan dan tugas uji telah dibersihkan; profil audit dikembalikan ke baseline kosong.
- Dock desktop berhasil dibuka melalui jalur notch â†’ Pengaturan â†’ Dock; jendela Fidra Dock tampil dengan running apps dan kontrol dock. Konten halaman preferensi Dock sendiri belum dibuktikan karena interaksi tab Dock di jendela preferensi tidak menghasilkan perubahan visual yang teramati.
- N04â€“N06 tetap terbuka: tugas agenda belum diuji persistensinya setelah restart, tanggal lain/invalid serta kondisi gagal simpan belum dicoba; target/pengingat/riwayat air belum semuanya diuji. Belum ada screenshot runtime permanen.

## Implementasi dan runtime N07

- ID halaman Rak & clipboard adalah `7`; ID 0â€“6 tetap. Menu notch menampilkan delapan aktivitas dalam dua baris pada lebar expanded.
- Referensi berkas lokal dapat ditambah dan dilepas dari halaman notch. Uji memakai berkas sementara di profil `ui-test-profile`, tanpa mengubah berkas asli. Perubahan disimpan ke `shelf.json`. Input path dan tombol native picker sudah diimplementasikan; picker belum diamati pada runtime.
- Riwayat clipboard di halaman notch opt-in, dibatasi ke teks hingga 32 KiB dan 20 item, hanya di memori; UI menjelaskan bahwa semua teks yang disalin, termasuk teks sensitif, akan ditangkap. Pengujian capture clipboard runtime belum dilakukan karena input manual terdeteksi saat audit UI.
- Settings â†’ Rak membuka halaman notch. Tombol Transfer & kamera membuka jendela companion lama sebagai jalur sementara sampai N08.
- Runner N07: `target/notch-checks/20261212-140408-641/result.json`; source manifest `124F1B2060945E1FF22D5F7F88542177EEA84C92B92C57E48C99B0C3EA6763A9`. Default 55 test, format, Clippy, rustdoc, whitespace dan batas file lulus. Feature audit `ui-test-profile`: Clippy, 56 test dan build terisolasi lulus.
- UI audit membuktikan menu dua baris serta tambah/hapus referensi berkas. Profil audit dikembalikan ke baseline setelah uji. Clipboard, drag-and-drop, restart persistence file reference dan companion transfer/camera belum lulus acceptance.

### Pemeriksaan setelah perbaikan penyimpanan N07

- Runner: `target/notch-checks/20261212-141547-726/result.json`, status `passed-code-checks`, selesai `2026-12-12T07:17:12Z`.
- Source manifest SHA-256: `486FEB5BF41322DE2D3239E22B8B75888FD87F2B60CEA6C497F27662111E8A74`.
- Format, Clippy, 55 test, rustdoc dengan warnings denied, `git diff --check`, dan batas <500 baris lulus. `ui/main.slint` tetap 499 baris.
- Feature audit terakhir: Clippy dan 56 test dengan `ui-test-profile` lulus. Build final lulus di `target/notch-ui-build-n07`; target berbeda dipakai karena executable audit sebelumnya masih terbuka.
- Perbaikan setelah interaksi runtime menambahkan acknowledgment sebelum draft path dibersihkan dan mempertahankan status gagal jika `shelf.json` tidak dapat dibaca. Picker native berjalan dari worker dan menjaga notch dalam status interaksi sampai ditutup. Perubahan ini sudah dikompilasi dan diuji, tetapi belum dioperasikan langsung di UI. Runtime clipboard tidak diuji karena kontrol UI dihentikan setelah input manual terdeteksi.

### Pemeriksaan sumber terbaru N07

- Runner: `target/notch-checks/20261212-142434-376/result.json`, status `passed-code-checks`, selesai `2026-12-12T07:25:37Z` (14:25 WIB).
- Source manifest SHA-256: `8DAD75C0D635C8EB9445A4748E4F407E2493912BC0A80871A167BE5504BC0F39`.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, 55 default tests, `cargo doc --no-deps`, `git diff --check`, dan batas sumber semuanya exit code 0.
- Audit feature `ui-test-profile`: Clippy lulus, 56 test lulus, dan `cargo build` selesai exit code 0 memakai target terisolasi `target/notch-ui-build-n07`.
- Runner menyatakan `ui_verification` dan `independent_review` pending. Bukti UI terdahulu hanya mencakup menu dua baris serta tambah/hapus referensi berkas via input path. Native picker dan perubahan acknowledgment belum diuji langsung; clipboard capture, drag-and-drop, dan acceptance N08 juga belum terverifikasi.

### Drag-and-drop N07

- Perubahan kode menerima `DroppedFile` pada jendela notch hanya saat halaman 7 aktif, rak siap, dan tidak ada operasi penyimpanan lain. Worker tetap memvalidasi path lokal dan menyimpan referensi; berkas asli tidak diubah.
- `cargo fmt --check` dan `cargo check --offline --features ui-test-profile` lulus setelah perubahan.
- Runner gabungan `target/notch-checks/20261212-drop-shelf/result.json` berstatus `passed-code-checks`, selesai `2026-12-12T07:32:11Z` (14:32 WIB), source manifest `82718EDB0B8A0BF2E918CBFD35854C750016D6F1811C77A75DF78C30B4D345FC`. Format, Clippy, 55 tests, rustdoc, whitespace dan source-line-limit semua exit code 0.
- Belum ada bukti runtime drag-and-drop karena interaksi UI pada sesi ini tidak tersedia. N07 tetap `in_progress`.

### Implementasi N08 di notch

- Halaman Shelf kini memiliki tab Transfer dan Cermin & dikte. QR/link, status upload dan tombol terima/tolak memakai `ShelfState`; sesi transfer tetap memakai receiver privat IPv4, token path acak, batas berkas dan persetujuan sebelum menulis.
- Kamera dan dikte sekarang mengirim state ke `ShelfState` dari worker WinRT. Pemilih tab memanggil pembatalan ketika meninggalkan Transfer/Cermin; menyembunyikan halaman Shelf atau menghentikan aplikasi juga membatalkan sesi. Perubahan ini menghapus jalur companion Shelf dari MainWindow.
- `cargo fmt --check`, `cargo check --offline --features ui-test-profile`, dan runner gabungan lulus setelah migrasi source.
- Runner `target/notch-checks/20261212-n08-shutdown/result.json`, status `passed-code-checks`, selesai `2026-12-12T07:44:53Z` (14:44 WIB), source manifest `9CCEBC6F96EFB78AC560867BD4CB256A41E87DA407003E6E83B8B228E5D3BB5C`. Format, Clippy, 55 tests, rustdoc, whitespace dan source-line-limit semuanya exit code 0.
- Runner masih mencatat observasi UI dan independent review sebagai pending. Belum diverifikasi dengan ponsel pada Wi-Fi privat, webcam, izin kamera, speech recognizer, perangkat tanpa dukungan, maupun perubahan halaman saat sesi aktif. N08 tetap `in_progress`.

### Implementasi N09 di notch

- Page ID `8` kini menjadi Pusat kontrol. Kontrol media, volume, mute, mode senyap, floating, Top Bar dan Pengaturan memakai callback/state yang sudah ada. Klik Top Bar mengarahkan ke page 8.
- Page ID `9` kini menjadi pengelola widget. 11 widget dapat dipilih, ditampilkan/disembunyikan, dikunci, dipin di atas, diubah ukuran/tema/opasitas, reset posisi, serta mengubah sumber cuaca/galeri dari notch. Jendela widget tetap desktop independen; `widgets.json` tidak berubah format.
- Widget controller memindahkan state UI dari `WidgetManager` companion ke global `WidgetState` pada `MainWindow`. Layout tetap dibaca di worker, window aktif tetap dipulihkan, dan penulisan tetap lewat writer berurutan. Jalur manager companion dihapus.
- Pemeriksaan gabungan `target/notch-checks/20261212-n09-in-notch/result.json` berstatus `passed-code-checks`, selesai `2026-12-12T08:06:06Z` (15:06 WIB), source manifest `D974B298E5FEBB002EEF221149C678293D86354160195920A3141E15E5B0FEF1`. Format, Clippy, 55 tests, rustdoc, whitespace dan batas sumber semuanya exit code 0. `cargo check --offline --features ui-test-profile` juga lulus.
- `cargo test --offline --features ui-test-profile`: 56 passed, 0 failed. Ini mencakup pemeriksaan migrasi konfigurasi page order dan jalur profil UI terisolasi, bukan bukti visual/runtime.
- N09 belum runtime-verified pada notch, perubahan widget, persistensi setelah restart atau Top Bar. Independent review belum dilakukan. N09 tetap `in_progress`.

### Implementasi N10 Dock dari notch

- Dock kini memiliki page notch ID `10` dan entri menu sendiri. Preferensi lama `Pengaturan â†’ Dock` diarahkan ke halaman ini; Dock desktop tetap jendela launcher terpisah.
- Halaman notch menampilkan status aktif, buka jendela Dock, aplikasi aktif, zoom, auto-hide, posisi di atas, ukuran, transparansi, sudut, tema, sematkan aplikasi, lepas pin, serta ubah urutan pin. Semua kontrol memanggil action yang sama dengan DockWindow dan memakai `dock.json` yang sama.
- ID halaman `0â€“9` dipertahankan. Migrasi order menambahkan ID `10` otomatis untuk konfigurasi lama.
- Status: implementasi selesai, N10 menunggu pemeriksaan runtime dan reviewer independen. Belum mengklaim Dock dapat digunakan penuh melalui notch sebelum interaksi UI dibuktikan.
- Runtime pass parsial (2026-12-12): binary `target/debug/fidra-island.exe` dibangun dengan `ui-test-profile` dan diuji melalui UI Windows. Menu notch memuat tombol `Dock`; pilihannya menampilkan kontrol `Dock desktop`, aktivasi mengubah state menjadi `Dock aktif` dan membuka window terpisah `Fidra Dock`. Tombol pemilih membuka native dialog `Sematkan ke Fidra Dock`; binary uji berhasil ditambahkan ke daftar pin dan tombol `Lepas` menghapusnya. Dock dimatikan kembali setelah uji. Profil yang dipakai adalah `target/ui-audit-profile/FidraIsland`; pembacaan akhir `dock.json` menunjukkan `enabled: false` dan `pins: []`, jadi state awal test dipulihkan. Tidak ada aplikasi uji yang dijalankan dari launcher.
- Belum diuji: pemulihan Dock setelah restart, Top Bar, DPI/multi-monitor, serta independent review. Pengaturan warna/ukuran selain transparansi juga belum diamati. N10 tetap `review` sampai bukti dan review tersebut lengkap.
- Pemeriksaan source setelah wiring N10 (2026-12-12, 08:14 UTC): `cargo fmt --check`, `cargo clippy --all-targets --offline -- -D warnings`, `cargo test --offline` (55 lulus), `cargo doc --no-deps --offline`, dan `git diff --check` seluruhnya lulus. `cargo build --offline --features ui-test-profile` selesai sebelum observasi runtime; konfigurasi/jurnal diarahkan ke profil audit.
- Lanjutan runtime N10 (2026-12-12): pada profil audit ditambahkan `notepad.exe` dan `cmd.exe` melalui pemilih notch. Menekan panah kanan pada pin pertama mengubah judul pertama yang terlihat dari `notepad` ke `cmd`, lalu panah kanan berikutnya mengembalikan urutan awal; `dock.json` juga menunjukkan susunan `[notepad.exe, cmd.exe]` setelah urutan dikembalikan. Toggle Transparan mengubah field `soft` dari `false` ke `true` pada `dock.json`, lalu dikembalikan ke `false`. Kedua pin dihapus, Dock dimatikan, dan `dock.json` akhir diverifikasi sebagai `enabled: false`, `pins: []`, `soft: false`. Tidak ada aplikasi uji yang dijalankan melalui Dock.

### Audit N11 Settings

- Sidebar ruang kerja `Widget`, `Dock`, `Rak & clipboard`, dan `Pusat kontrol` telah dihapus dari Preferences. Settings tidak lagi menyediakan pintasan menuju aktivitas; pengguna membuka seluruh aktivitas dari menu **Fitur notch**. Widget dan Dock tetap mengatur jendela desktop independen.
- Tutorial Preferences diperbarui agar menjelaskan lokasi aktivitas melalui menu notch. Callback launch dan dispatcher di bootstrap dihapus karena sudah tidak memiliki pemanggil.
- Source search tidak menemukan `DailyWindow`, `WidgetManager`, `ShelfWindow`, `RUANG KERJA`, ataupun `preferences.on_launch` di source/UI. Pemeriksaan compile dan alur UI Settings dilanjutkan di bawah; status N11 kini `review` menunggu reviewer independen.
- Pemeriksaan source N11 lulus: formatter, Clippy `-D warnings`, 55 test, rustdoc, whitespace, dan batas 500 baris (89 sumber) seluruhnya exit code 0. Build UI audit terisolasi `target/n11-ui-build/debug/fidra-island.exe` berhasil.
- Panggilan wrapper `scripts/check-notch.ps1 -OutputDirectory target/notch-checks/20261212-n11-settings` ditolak PowerShell sebelum isi skrip berjalan (`AuthorizationManager check failed`). Gate yang sama tetap dijalankan langsung di atas dan seluruhnya lulus; tidak ada policy sistem yang diubah.
- Runtime N11 (2026-12-12): Settings dibuka dari menu notch pada build audit. Sidebar menampilkan hanya `Tampilan`, `Jadwal salat`, `Panduan`, dan `Halaman notch`; bagian `Tampilan` berisi preferensi visual/sistem, sedangkan `Halaman notch` menampilkan urutan dan visibilitas 11 halaman termasuk Dock. Tidak ada pintasan agenda, widget, Dock, rak, atau pusat kontrol di Settings. Aktivitas tetap dapat dibuka dari menu Fitur notch. N11 dipindah ke `review`; independent review masih pending.

### Perbaikan ergonomi Dock dari notch

- Audit sumber menemukan daftar pin bersaing dengan seluruh kontrol preferensi pada tinggi panel notch, sehingga baris pin setelah item pertama terpotong. `ui/components/dock_page.slint` kini memisahkan **Preferensi** dari **Sematan (N)**; daftar sematan menggunakan `ListView` bergulir, dengan aksi `Ke kiri`, `Ke kanan`, dan `Lepas` tetap berada pada setiap item.
- Verifikasi source sesudah perubahan: `cargo fmt --check`, `cargo clippy --all-targets --offline -- -D warnings`, `cargo test --offline` (55 lulus), `cargo doc --no-deps --offline`, `git diff --check`, dan batas ukuran sumber (<500 baris) lulus. Build UI `cargo build --offline --features ui-test-profile` berhasil dengan `CARGO_TARGET_DIR=target/dock-tabs-review` karena executable di target sebelumnya sedang digunakan.
- Batas verifikasi pada saat catatan awal dibuat: perubahan tab dan scroll belum dioperasikan. Runtime ulang setelahnya tercatat di bawah; pemulihan setelah restart dan independent review masih pending. `git diff --check` hanya memberi peringatan normal konversi LF/CRLF.

### Runtime ulang Dock setelah koreksi pin ketika nonaktif

- Build uji terbaru: `target/dock-tabs-review-v2/debug/fidra-island.exe` dengan `ui-test-profile`.
- Menu **Fitur notch â†’ Dock â†’ Sematan** dan perpindahan ke **Preferensi** diamati pada runtime. Saat Dock berstatus nonaktif, tombol Sematkan aplikasi membuka native picker dan hasilnya muncul sebagai pin; perilaku ini sebelumnya gagal karena callback membuang hasil picker saat Dock nonaktif serta membiarkan indikator `picking` tertahan.
- Tiga executable Windows (Notepad, Command Prompt, Windows PowerShell) dipilih sebagai data sementara. Hitungan tab berubah 0 â†’ 1 â†’ 2 â†’ 3, label dan kontrol setiap pin muncul. Scroll roda mouse di dalam daftar menggeser isi sehingga item pertama naik keluar viewport dan item selanjutnya terlihat; ini membuktikan viewport `ListView` dapat digulir.
- Profil uji dipulihkan: `dock.json` kembali `enabled: false`, `pins: []`, serta preferensi semula. `config.json` hanya dikembalikan `desktop.last_page` ke 0; label lokasi audit yang sudah ada dipertahankan. Tidak ada aplikasi pin yang dijalankan.
- Gate sesudah koreksi: `cargo fmt --check`, Clippy all-targets `-D warnings`, 55 default tests, rustdoc, whitespace check dan batas sumber lulus. Build Windows dengan `ui-test-profile` berhasil di target baru `target/dock-tabs-review-v2`.
- Status N10 tetap `review`: runtime tab, pin saat nonaktif dan scroll lulus; uji restart serta review independen oleh reviewer berbeda belum dilakukan. Self-audit menemukan dan menutup bug pin nonaktif, tetapi bukan pengganti independent review.

### Pemeriksaan akhir sumber N06

- Waktu pemeriksaan: 2026-12-12, 06:48 UTC (13:48 WIB), HEAD `605fa682d8685cdf5251c65bab45e7f7f5731af2`.
- Source manifest SHA-256: `1FD69966DCC3468BEA683000D79F46285906890F40DFDE4CDBB315892BE12E52`.
- Runner: `target/notch-checks/20261212-134805-317/result.json`, status `passed-code-checks`; format, clippy, tests, rustdoc, whitespace dan batas sumber seluruhnya exit code 0.
- Default test run: 55 passed, 0 failed. `ui/main.slint` adalah berkas terpanjang pada 499 baris; seluruh sumber memenuhi batas <500.
- Feature audit: `cargo clippy --all-targets --offline --features ui-test-profile -- -D warnings`, `cargo test --offline --features ui-test-profile` (56 passed, termasuk test isolasi path), dan build feature lulus dengan `CARGO_TARGET_DIR=target/notch-ui-build`. Build ke target default sempat gagal menghapus executable lama (Access denied), jadi runner isolasi dipakai untuk menyelesaikan build audit.
- Pemeriksaan interaksi dilakukan pada build `target/notch-ui-build/debug/fidra-island.exe` dengan profil terisolasi; jendela sekarang berhasil diinventaris setelah diluncurkan melalui CUA. Interaksi dan persistensi yang lulus/masih tersisa dirinci di atas.
- Pemeriksaan awal lewat `Start-Process` tidak menampilkan jendela pada inventaris saat itu; peluncuran melalui `cua.computer.launch_app` kemudian berhasil. Tidak ada perubahan kode startup yang diperlukan dari temuan tersebut.
- Profil test terpisah berada di `target/ui-audit-profile/FidraIsland`; berkas konfigurasi test dikembalikan ke onboarding saja. Tidak ada catatan/tugas/minum yang disimpan sebagai data uji.

### Runtime N04: validasi tanggal dan pemuatan jurnal ulang

- Waktu pengamatan: 2026-12-12 15:59 WIB. HEAD `605fa682d8685cdf5251c65bab45e7f7f5731af2`; binary `target/dock-tabs-review-v2/debug/fidra-island.exe`, SHA-256 `3F18412B3615F0312A460D46B8A2D3CEE440ED05634B81F064C22989CE0C7C31` (build `ui-test-profile`).
- Source manifest SHA-256 `51DCA08EF11609270C676130E8DE44FE019B5956C0A6D64FB1B8CC6C8621C3B9`, disimpan di `target/notch-checks/20261212-n04-persist/source-manifest.json`. Manifest dibuat dengan path filter runner; runner sendiri tidak sempat membuat result/log karena PowerShell menolak pemanggilannya.
- Dengan profil audit awal `daily.json` kosong, buka **Fitur notch â†’ Agenda â†’ Tambah tugas**. Judul `Fidra audit persistence` dengan tanggal `2026-02-30` tetap berada di editor setelah Simpan ditekan dan tidak menghasilkan baris. Setelah tanggal dikosongkan (hari ini, `2026-12-12`), tugas tersimpan dengan ID stabil `1` dan tampil di notch.
- Jurnal di disk menunjukkan satu tugas tanggal hari ini. Fidra baru diluncurkan dengan executable yang sama; instance yang baru dibuka juga menampilkan `Fidra audit persistence` setelah masuk Agenda. Ini membuktikan pembacaan ulang data persisten oleh instance baru; belum dianggap sebagai bukti pengujian *restart* pada proses yang sama.
- Profil uji dipulihkan dari cadangan yang dibuat sebelum menulis: `daily.json` kembali kosong dan `desktop.last_page` kembali `0`; lokasi audit `Bukittinggi` dipertahankan. Tidak ada data pengguna yang dipakai.
- Gate yang berlaku untuk source binary tersebut lulus: fmt, Clippy default dan `ui-test-profile` dengan `-D warnings`, 55 tes default, 56 tes `ui-test-profile`, rustdoc tanpa warning, build feature, `git diff --check`, dan batas sumber. Wrapper `scripts/check-notch.ps1` kembali ditolak sebelum eksekusi oleh `AuthorizationManager check failed`; gate dijalankan langsung. Peringatan diff hanya LF/CRLF.
- N04 tetap `review`: tanggal lain, judul kosong, dan kegagalan simpan sudah diuji di bawah; *restart* setelah proses benar-benar berhenti masih belum diverifikasi.

### Runtime N04 tambahan: tanggal lain dan judul kosong

- Waktu: 2026-12-12 16:41 WIB. Build audit `target/n04-agenda-reload.exe`, salinan binary feature `ui-test-profile` yang sama dengan build v2; SHA-256 `3F18412B3615F0312A460D46B8A2D3CEE440ED05634B81F064C22989CE0C7C31`. Source manifest tetap `51DCA08EF11609270C676130E8DE44FE019B5956C0A6D64FB1B8CC6C8621C3B9` karena tidak ada perubahan source sejak manifest sebelumnya.
- Mulai pada instance baru dengan profil audit kosong. **Agenda â†’ Tambah tugas** menyimpan judul `Tugas tanggal lain` dengan tanggal `2026-12-13`; baris tampil di notch dengan tanggal tersebut. Membuka form lagi tanpa judul membuat tombol **Simpan** nonaktif.
- Profil dipulihkan dari cadangan: `daily.json` kosong dan `desktop.last_page` `0`; `dock.json` tetap `enabled: false`, `pins: []`. Tidak ada aplikasi eksternal yang diluncurkan.
- N04 tetap `review`. Sisa acceptance spesifik: restart setelah proses uji benar-benar dihentikan. Kegagalan tulis jurnal dicatat di bawah.

### Runtime N04: kegagalan simpan, draft dan retry

- Waktu: 2026-12-12 16:49 WIB; HEAD `605fa682d8685cdf5251c65bab45e7f7f5731af2`. Binary terbaru `target/n04-save-failure-build/debug/fidra-island.exe`, SHA-256 `061A273BE08B886CFBCB244D6FD504BAC7482F8F37074FB62E572F65FD418094`, dibangun dengan `ui-test-profile`.
- Source manifest SHA-256 `7E2F918942517D54829778182CFBB746EFA14662BB9214DB439B57A53C0619B3`, disimpan di `target/notch-checks/20261212-n04-failure/source-manifest.json`.
- Pada instance baru dengan jurnal audit kosong, buka form tugas dan isi `Retry after write failure`. Setelah worker memuat data, `daily.json` dipindahkan ke backup sementara dan direktori kosong dibuat dengan nama `daily.json`, sehingga rename atomik ke tujuan gagal secara deterministik. Menekan Simpan meninggalkan form terbuka dengan judul draft yang sama; tugas tidak muncul sebagai tersimpan.
- `daily.json.tmp` tidak tertinggal sesudah gagal rename. Direktori penghalang kemudian dipulihkan menjadi file jurnal kosong; tanpa mengetik ulang, menekan Simpan lagi menutup editor dan menampilkan tugas. File berisi judul serta tanggal hari ini, dan tidak ada `.tmp` sesudah retry.
- Profil audit dipulihkan dari cadangan: `daily.json` kosong, `desktop.last_page` `0`, Dock tetap nonaktif tanpa pin. Skenario memakai hanya `target/ui-audit-profile`; tidak menyentuh jurnal pengguna.
- Gate source: `cargo fmt --check`, Clippy all-targets `-D warnings`, 56 tes default, 57 tes `ui-test-profile`, rustdoc dan build feature lulus. Uji `config::tests::failed_atomic_rename_removes_temporary_file` memastikan rename gagal juga membersihkan temp. Wrapper runner tidak menghasilkan artefak pada sesi ini; gate dijalankan langsung. Pemeriksaan restart proses dibuktikan pada entri runtime N04: restart proses terverifikasi di bawah.

## Hasil integrasi N02â€“N05

- Pemeriksaan: 2026-12-12, 05:17â€“05:18 UTC (12:17â€“12:18 WIB), HEAD `605fa682d8685cdf5251c65bab45e7f7f5731af2`.
- Source manifest SHA-256: `6D6016D876972FA2D19F3DC3263AD83AFB3C8989DA17E65E1C3F925EAEF76A64`.
- Artifact: `target/notch-checks/20261212-121720-880/result.json`, log per pemeriksaan berada di direktori yang sama.
- `cargo test`: 55 passed, 0 failed. Runner dan pemeriksaan baris selesai dengan exit code 0.
- `cargo build --offline`: selesai exit code 0 setelah runner; binary terbaru berada di `target/debug/fidra-island.exe`.
- Peluncuran: proses GUI menghasilkan HWND berjudul â€œFidra Islandâ€ di sisi Windows, tetapi tidak muncul dalam `cua.listWindows()` dan `cua.getApp({windowId})` menolak ID-nya sebagai tidak tersedia. Maka visual, klik, dan alur persistence tidak terverifikasi. Tidak ada perubahan data agenda yang dibuat.
- Batas bukti: seluruh hasil kode berlaku untuk source manifest di atas; pemeriksaan interaksi UI tidak lulus dan tetap menjadi blocker penerimaan milestone.

## Format entri bukti

Catat ID tugas, UTC dan zona waktu pengguna, HEAD, hash source-manifest, binary/hash bila relevan, perintah atau urutan tindakan, konfigurasi, hasil harapan, hasil aktual, status pass/fail/blocked dan lokasi log atau screenshot. Sertakan keterbatasan perangkat dan hal yang tidak diuji.

Log runner lokal berada di target/notch-checks dan biasanya tidak dilacak Git. Simpan ringkasan hasil serta hash manifest di dokumen ini agar agent berikutnya mengetahui pemeriksaan yang pernah dilakukan. Jika perlu berbagi log di luar komputer, salin artefak yang relevan setelah memastikan tidak memuat data pribadi.

Hasil yang hanya berasal dari unit test tidak membuktikan fokus Windows, geometri, atau interaksi visual. Hasil dari build lama hanya berlaku pada build tersebut.


### Runtime N04: restart proses terverifikasi

- Waktu: 2026-12-12; binary `target/n04-save-failure-build/debug/fidra-island.exe`, SHA-256 `061A273BE08B886CFBCB244D6FD504BAC7482F8F37074FB62E572F65FD418094`; source manifest `7E2F918942517D54829778182CFBB746EFA14662BB9214DB439B57A53C0619B3`.
- Pada profil audit, simpan tugas `Persist through process restart`. Tutup instance (Alt+F4), jalankan ulang executable yang sama, buka **Fitur notch â†’ Agenda**. Tugas tampil kembali dengan tanggal hari ini. Ini merupakan verifikasi UI setelah proses ditutup dan dimulai ulang, bukan sekadar instance baru dengan proses lama.
- Profil audit dipulihkan dari cadangan: jurnal kosong, `desktop.last_page` 0; Dock nonaktif dan tanpa pin. Tidak ada data pengguna yang disentuh.
- Acceptance teknis N04 lengkap untuk skenario yang tercatat. Status tetap `review` hingga reviewer independen memeriksa perubahan.

### Runtime N06: Air minum, layout dan kegagalan simpan

- Waktu: 2026-12-12; HEAD `605fa682d8685cdf5251c65bab45e7f7f5731af2`. Binary audit `target/n06-water-build/debug/fidra-island.exe`, SHA-256 `304022F780019FCF8B73478D06AD35BD8217CAF253DC8711257D9AB121EF5CDD`; source manifest `target/n06-water-build/source-manifest.json`, SHA-256 `79413D3F27A5E3D358C34560F400BEFCE5A8B796D19A14D962755F29CD9750F3`.
- Self-review menemukan halaman Air minum memotong tombol target dan daftar riwayat: panel Catatan tersembunyi tetap mengambil ruang layout. Perbaikan mengalokasikan stretch/tinggi hanya untuk panel aktif, memadatkan jarak, dan meletakkan status simpan pada baris Target.
- Verifikasi UI di notch: total dan progress; tambah 150 ml; target +250 dan -250; status pengingat aktif/mati; undo; riwayat tanggal dan total; pesan `Tersimpan`; status `Perubahan gagal disimpan. Coba lagi.` terlihat saat atomic write dipaksa gagal. Setelah file jurnal dipulihkan, klik ulang berhasil dan total tampil.
- Uji gagal dibuat setelah worker membaca jurnal kosong: tujuan `daily.json` sementara diganti direktori sehingga rename atomik gagal. Draft aksi tidak mengubah total; setelah tujuan dipulihkan aksi yang sama dapat diulang. Jurnal audit dikembalikan kosong, `desktop.last_page` 0, Dock tetap nonaktif tanpa pin, dan `daily.json.tmp` tidak tertinggal.
- Gate source terakhir lulus: `cargo fmt --check`, `cargo clippy --all-targets --offline -- -D warnings`, `cargo test --offline` (56 passed), `cargo doc --no-deps --offline`; build `ui-test-profile` berhasil. `git diff --check` lulus setelah pembaruan dokumen.
- Batas: uji jadwal pengingat per jam dan pergantian tengah malam tidak dilakukan. N06 berstatus `review` sampai reviewer independen menilai diff; bukti ini dibuat coordinator.
- Runner gabungan setelah perubahan UI menghasilkan `target/notch-checks/20261212-n06-runner-review/result.json` dengan status `passed-code-checks`; semua exit code 0 dan batas sumber lulus. Source manifest SHA-256 `148D0D88B6383AFFD39FAEC37F03A812C0A09C7D8B467F4E40362A692B148F51`. Log stderr dipisahkan dari stdout sehingga pesan stderr normal tidak lagi muncul sebagai `NativeCommandError` palsu.

### Runtime N07: referensi berkas dan opt-in clipboard

- Waktu: 2026-12-12; binary audit `target/n06-water-build/debug/fidra-island.exe`, SHA-256 `304022F780019FCF8B73478D06AD35BD8217CAF253DC8711257D9AB121EF5CDD`; source manifest binary `79413D3F27A5E3D358C34560F400BEFCE5A8B796D19A14D962755F29CD9750F3`.
- Dari **Fitur notch → Rak & clipboard → Berkas**, ketik path absolut repo `C:\Developers\PERSONAL\Fullstack\fidra-island\Cargo.toml`, pilih **Tambah**. Path tampil pada daftar sebagai referensi lokal; tombol **Lepas** menghapus baris tanpa memindahkan berkas asli. Sesudahnya `shelf.json` kembali `{}`.
- Tab **Clipboard** dari notch menampilkan tombol **Aktifkan riwayat**, **Bersihkan** serta peringatan bahwa semua teks tersalin termasuk teks sensitif akan direkam dan hanya disimpan di memori. Capture tidak diaktifkan dalam sesi ini agar clipboard host tidak ikut dibaca tanpa pilihan langsung pemilik; verifikasi capture/berhenti tetap pending.
- Profil dipulihkan setelah uji: `shelf.json` `{}`, `daily.json` kosong, `desktop.last_page` 0 dan Dock nonaktif tanpa pin. Drag-and-drop serta native picker belum diuji pada runtime ini. N07 tetap `in_progress`.

### Runtime N09: Control Center dan pengelola widget di notch

- Waktu: 2026-12-12; binary audit `target/n06-water-build/debug/fidra-island.exe`, SHA-256 `304022F780019FCF8B73478D06AD35BD8217CAF253DC8711257D9AB121EF5CDD`; source manifest saat build `79413D3F27A5E3D358C34560F400BEFCE5A8B796D19A14D962755F29CD9750F3`.
- **Fitur notch → Pusat kontrol** menampilkan waktu/baterai/media, slider volume, Mode senyap, Melayang, Top Bar dan Pengaturan. Mode senyap ditoggle lalu dikembalikan ke nilai awal. Transport media, volume master dan Top Bar tidak disentuh pada host.
- **Fitur notch → Widget** menampilkan manager. Scroll pada daftar memperlihatkan Jam, Tanggal, Baterai, Musik, Salat, Timer, Cuaca, Galeri, Catatan, Tugas dan Minum. Jam ditampilkan sebagai jendela `Fidra · Jam`, lalu disembunyikan dari notch. Kunci, always-on-top, ukuran, tema terang dan opasitas berubah; setiap nilai dikembalikan ke awal sebelum Jam disembunyikan.
- Setelah instance ditutup, profil audit dipulihkan: `widgets.json` kembali tidak ada, `desktop.last_page` 0, mode senyap/Top Bar mati, Dock nonaktif tanpa pin; tidak ada jendela audit widget tersisa.
- Batas: Top Bar, pengubahan sumber Cuaca/Galeri, perpindahan widget lintas monitor/DPI dan review independen masih pending. Karena itu N09 tetap `in_progress`.

### Runtime N10 lanjutan: opsi Dock dan batas restart proses

- Waktu: 2026-12-12; binary `target/n06-water-build/debug/fidra-island.exe`, SHA-256 `304022F780019FCF8B73478D06AD35BD8217CAF253DC8711257D9AB121EF5CDD`; manifest saat build `79413D3F27A5E3D358C34560F400BEFCE5A8B796D19A14D962755F29CD9750F3`.
- Dari menu notch dibuka **Dock desktop**. Opsi aplikasi aktif, magnification, auto-hide, always-on-top, ukuran besar, transparansi, radius dan tint diubah lalu dikembalikan melalui UI; Dock diaktifkan dan jendela `Fidra Dock` tampil terpisah dengan daftar running apps. Tidak ada aplikasi launcher yang diluncurkan.
- Upaya restart mengungkapkan Alt+F4 pada root menutup notch tetapi Dock independen tetap tampil. Alt+F4 pada Dock memicu callback `off` dan menutup Dock. Proses tidak direstart: enumerasi proses dari PowerShell diblokir (`Get-CimInstance`: access denied; `tasklist.exe`: user name/password error), dan harness CUA hanya mengonfirmasi jendela Dock masih terbuka setelah penutupan root. Karena itu penerimaan restart tetap pending; tidak ada klaim restart lulus.
- Audit profile dipulihkan dari snapshot `target/n06-water-build/dock-before.json`: `enabled:false`, `pins:[]`, `running:true`, `zoom:true`, `auto_hide:false`, `large:false`, `soft:false`, `rounded:true`, `tint:0`, `top:false`; `desktop.last_page:0`. Jendela Dock audit ditutup. N10 tetap `review` sambil menunggu restart terverifikasi dan review independen.

### Runtime N08: tab Transfer dan Cermin & dikte di notch

- Waktu: 2026-12-12; binary audit `target/n06-water-build/debug/fidra-island.exe`, SHA-256 `304022F780019FCF8B73478D06AD35BD8217CAF253DC8711257D9AB121EF5CDD`; source manifest build `79413D3F27A5E3D358C34560F400BEFCE5A8B796D19A14D962755F29CD9750F3`.
- Dari **Fitur notch → Rak & clipboard**, tab **Transfer** menampilkan batas satu berkas sampai 16 MiB dan tombol **Mulai**. Tab **Cermin & dikte** menampilkan penjelasan pratinjau kamera lokal, satu ucapan, dan permintaan izin Windows saat fitur dipakai; kontrol **Cermin** dan **Dikte** tersedia di notch.
- Sesi transfer tidak dimulai, QR/link tidak dibuat, tidak ada unggahan yang dikirim/diterima, dan tombol kamera/mikrofon tidak ditekan. Ini sengaja membatasi observasi pada UI; penerimaan jaringan privat, alur izin, perangkat, penghentian dan retry belum dibuktikan runtime.
- Profil audit dipulihkan: `desktop.last_page: 0`, quiet/Top Bar mati, Dock off tanpa pin, `shelf.json` kosong (`[]`), jurnal kosong. Tidak ada sesi jaringan atau capture yang tertinggal. N08 tetap `in_progress`.
