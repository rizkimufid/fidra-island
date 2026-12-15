//! Short-lived phone uploads. Never expose the shelf or serve local content.
use crate::{MainWindow, ShelfState};
use qrcodegen::{QrCode, QrCodeEcc};
use slint::{ComponentHandle, Image, Rgb8Pixel, SharedPixelBuffer};
use std::{
    cell::RefCell,
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    net::{IpAddr, TcpListener, TcpStream, UdpSocket},
    rc::Rc,
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    time::{Duration, Instant},
};

const MAX: usize = 16 * 1024 * 1024;
const PAGE: &str = r#"<!doctype html><html lang=id><meta name=viewport content="width=device-width, initial-scale=1">
<title>Fidra Island</title><style>body{background:#161618;color:white;font:16px system-ui;padding:24px}input,button{margin:12px 0;padding:12px;max-width:90%}</style>
<h1>Rak Fidra</h1><p>Kirim satu berkas hingga 16 MiB ke PC. Transfer memakai HTTP tanpa enkripsi; gunakan Wi-Fi privat tepercaya. PC akan meminta persetujuan sebelum menyimpan.</p>
<input type=file><br><button>Kirim ke PC</button><p id=msg></p>
<script>const btn=document.querySelector('button');btn.onclick=async()=>{
const f=document.querySelector('input').files[0];if(!f||!f.size||f.size>16777216){msg.textContent='Pilih berkas berukuran 1 byte hingga 16 MiB';return}
btn.disabled=true;msg.textContent='Menunggu persetujuan di PC...';
try {const r=await fetch(location.pathname,{method:'POST',headers:{'X-File':f.name.replace(/[^a-zA-Z0-9._ -]/g,'_').slice(-100)},body:f});msg.textContent=await r.text()}catch{msg.textContent='Koneksi terputus'}finally{btn.disabled=false}
}</script></html>"#;
enum Control {
    Stop,
    Decision(bool),
}
#[derive(Default, Clone)]
pub(super) struct Session(Rc<RefCell<Option<Sender<Control>>>>);
impl Session {
    pub(super) fn stop(&self) {
        if let Some(tx) = self.0.borrow().as_ref() {
            let _ = tx.send(Control::Stop);
        }
    }
    pub(super) fn answer(&self, yes: bool) {
        if let Some(tx) = self.0.borrow().as_ref() {
            let _ = tx.send(Control::Decision(yes));
        }
    }
    pub(super) fn toggle(&self, w: slint::Weak<MainWindow>) {
        let Some(p) = w.upgrade() else { return };
        if p.global::<ShelfState>().get_sharing() {
            self.stop();
            return;
        }
        let (tx, rx) = mpsc::channel();
        *self.0.borrow_mut() = Some(tx);
        let state = p.global::<ShelfState>();
        state.set_sharing(true);
        state.set_message("Menyiapkan sesi...".into());
        std::thread::spawn(move || {
            let message = if serve(&w, &rx).is_err() {
                "Sesi gagal. Periksa jaringan privat dan folder tujuan."
            } else {
                "Sesi selesai"
            };
            let _ = w.upgrade_in_event_loop(move |p| {
                let state = p.global::<ShelfState>();
                state.set_link(Default::default());
                state.set_code(Image::default());
                state.set_incoming(Default::default());
                state.set_sharing(false);
                state.set_message(message.into());
            });
        });
    }
}

fn serve(w: &slint::Weak<MainWindow>, rx: &Receiver<Control>) -> io::Result<()> {
    let route = UdpSocket::bind("0.0.0.0:0")?;
    // UDP connect resolves the outbound interface without sending a datagram.
    route.connect("192.0.2.1:80")?;
    let IpAddr::V4(ip) = route.local_addr()?.ip() else {
        return Err(io::ErrorKind::AddrNotAvailable.into());
    };
    if !ip.is_private() {
        return Err(io::ErrorKind::AddrNotAvailable.into());
    }
    let listener = TcpListener::bind((ip, 0))?;
    listener.set_nonblocking(true)?;
    let mut key = [0u8; 16];
    getrandom::getrandom(&mut key).map_err(|_| io::ErrorKind::Other)?;
    let path = format!("/{:032x}", u128::from_le_bytes(key));
    let host = listener.local_addr()?.to_string();
    let url = format!("http://{host}{path}");
    let qr =
        QrCode::encode_text(&url, QrCodeEcc::Medium).map_err(|_| io::ErrorKind::InvalidData)?;
    let size = (qr.size() + 8) as u32;
    let mut pixels = SharedPixelBuffer::<Rgb8Pixel>::new(size, size);
    for (i, pixel) in pixels.make_mut_slice().iter_mut().enumerate() {
        let shade = if qr.get_module((i as u32 % size) as i32 - 4, (i as u32 / size) as i32 - 4) {
            0
        } else {
            255
        };
        *pixel = Rgb8Pixel::new(shade, shade, shade);
    }
    let _ = w.upgrade_in_event_loop(move |p| {
        let state = p.global::<ShelfState>();
        state.set_link(url.into());
        state.set_code(Image::from_rgb8(pixels));
        state.set_message("Pindai kode dengan ponsel di jaringan yang sama.".into());
    });
    let end = Instant::now() + Duration::from_secs(300);
    let mut number = 0u32;
    while Instant::now() < end {
        if !matches!(rx.try_recv(), Err(TryRecvError::Empty)) {
            break;
        }
        let (mut stream, peer) = match listener.accept() {
            Ok(pair) => pair,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(150));
                continue;
            }
            Err(e) => return Err(e),
        };
        if !matches!(peer.ip(),IpAddr::V4(a) if a.is_private()) {
            continue;
        }
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_millis(800)))?;
        stream.set_write_timeout(Some(Duration::from_secs(2)))?;
        let Some((header, mut bytes)) = request(&mut stream, end, rx)? else {
            continue;
        };
        if !header
            .lines()
            .any(|l| l.eq_ignore_ascii_case(&format!("Host: {host}")))
        {
            continue;
        }
        if header.starts_with(&format!("GET {path} HTTP/1.1\r\n")) {
            reply(&mut stream, PAGE);
            continue;
        }
        let Some((name, length)) = upload(&header, &path) else {
            continue;
        };
        let until = end.min(Instant::now() + Duration::from_secs(35));
        let mut buf = [0; 16384];
        while bytes.len() < length && Instant::now() < until {
            if !matches!(rx.try_recv(), Err(TryRecvError::Empty)) {
                return Ok(());
            }
            match stream.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => bytes.extend_from_slice(&buf[..n]),
            }
        }
        if bytes.len() != length || Instant::now() >= end {
            continue;
        }
        let label = format!("{name}  ({} KiB)", length.div_ceil(1024));
        let _ =
            w.upgrade_in_event_loop(move |p| p.global::<ShelfState>().set_incoming(label.into()));
        let wait = end
            .saturating_duration_since(Instant::now())
            .min(Duration::from_secs(60));
        let decision = rx.recv_timeout(wait);
        let _ =
            w.upgrade_in_event_loop(|p| p.global::<ShelfState>().set_incoming(Default::default()));
        match decision {
            Ok(Control::Stop) => break,
            Ok(Control::Decision(true)) if Instant::now() < end => {
                let folder = crate::config::config_path().with_file_name("Transfers");
                fs::create_dir_all(&folder)?;
                number += 1;
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis();
                let target = folder.join(format!("{stamp}-{number}-{name}.received"));
                let mut file = OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(&target)?;
                file.write_all(&bytes)?;
                let _ = w.upgrade_in_event_loop(move |p| {
                    p.global::<ShelfState>()
                        .set_message(format!("Tersimpan di {}", target.display()).into())
                });
                reply(&mut stream, "Berkas tersimpan di PC");
            }
            _ => reply(&mut stream, "Berkas ditolak atau waktu habis"),
        }
    }
    Ok(())
}

fn request(
    stream: &mut TcpStream,
    end: Instant,
    rx: &Receiver<Control>,
) -> io::Result<Option<(String, Vec<u8>)>> {
    let mut data = vec![];
    let mut buf = [0; 2048];
    let until = end.min(Instant::now() + Duration::from_secs(4));
    while data.len() < 8192 && Instant::now() < until {
        if !matches!(rx.try_recv(), Err(TryRecvError::Empty)) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => data.extend_from_slice(&buf[..n]),
        }
        if let Some(idx) = data.windows(4).position(|b| b == b"\r\n\r\n") {
            let body = data.split_off(idx + 4);
            return Ok(String::from_utf8(data).ok().map(|head| (head, body)));
        }
    }
    Ok(None)
}

fn upload(header: &str, path: &str) -> Option<(String, usize)> {
    let mut lines = header.lines();
    if lines.next()? != format!("POST {path} HTTP/1.1") {
        return None;
    }
    let mut size = None;
    let mut name = None;
    for (k, v) in lines.filter_map(|s| s.split_once(':')) {
        match k.to_ascii_lowercase().as_str() {
            "content-length" if size.is_none() => size = Some(v.trim().parse::<usize>().ok()?),
            "x-file" => name = Some(v.trim()),
            "content-length" | "transfer-encoding" => return None,
            _ => (),
        }
    }
    let (n, len) = (name?, size?);
    if !(1..=MAX).contains(&len)
        || n.is_empty()
        || n.len() > 100
        || !n
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._- ".contains(&b))
    {
        return None;
    }
    Some((n.into(), len))
}
#[test]
fn split_http_header_preserves_bytes_already_read() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut sender = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (mut reader, _) = listener.accept().unwrap();
    reader
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let (_tx, rx) = mpsc::channel();
    let header = format!(
        "POST /k HTTP/1.1\r\nX-File: a.txt\r\nContent-Length: 4\r\nX-Padding: {}\r\n\r\n",
        "x".repeat(2050)
    );
    sender
        .write_all(format!("{header}data").as_bytes())
        .unwrap();
    let (h, mut body) = request(&mut reader, Instant::now() + Duration::from_secs(3), &rx)
        .unwrap()
        .unwrap();
    assert_eq!(upload(&h, "/k"), Some(("a.txt".into(), 4)));
    let n = body.len();
    body.resize(4, 0);
    reader.read_exact(&mut body[n..]).unwrap();
    assert_eq!(body, b"data");
}

fn reply(stream: &mut TcpStream, body: &str) {
    let _=write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",body.len(),body);
}
#[test]
fn accepts_only_bounded_named_uploads_for_the_session() {
    let h = "POST /key HTTP/1.1\r\nContent-Length: 4\r\nX-File: a.txt\r\n";
    assert_eq!(upload(h, "/key"), Some(("a.txt".into(), 4)));
    assert!(upload(h, "/other").is_none());
    assert!(upload(&h.replace("a.txt", "../x"), "/key").is_none());
    assert!(upload(&h.replace(": 4", ": 16777217"), "/key").is_none());
}
