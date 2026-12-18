use super::*;
#[link(name = "shell32", kind = "raw-dylib")]
unsafe extern "system" {
    fn Shell_NotifyIconW(op: u32, data: *const u64) -> i32;
    fn ShellExecuteW(h: H, op: *const u16, file: *const u16, args: H, dir: H, show: i32) -> H;
}
#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    fn CreateIcon(
        instance: H,
        w: i32,
        h: i32,
        planes: u8,
        bits: u8,
        and: *const u8,
        xor: *const u8,
    ) -> H;
    fn MessageBoxW(h: H, text: *const u16, title: *const u16, flags: u32) -> i32;
    pub fn SetForegroundWindow(h: H) -> i32;
    pub fn IsWindowVisible(h: H) -> i32;
}
#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetEnvironmentVariableW(key: *const u16, buf: *mut u16, n: u32) -> u32;
    pub fn CreateFileW(
        path: *const u16,
        access: u32,
        share: u32,
        attrs: H,
        mode: u32,
        flags: u32,
        template: H,
    ) -> H;
    pub fn WriteFile(h: H, p: *const u8, len: u32, n: &mut u32, o: H) -> i32;
    fn GetFileSize(h: H, high: H) -> u32;
    fn GetLocalTime(t: *mut u16);
}
pub fn tray(h: H, op: u32) -> bool {
    unsafe {
        let mut a = [0u64; 122];
        a[0] = 976;
        a[1] = h as u64;
        a[2] = 1 | (7 << 32);
        a[3] = 0x8001;
        a[4] = icon() as u64;
        let text = wide("Pulse  •  Нажми, чтобы открыть");
        core::ptr::copy_nonoverlapping(text.0.as_ptr(), a.as_mut_ptr().add(5).cast(), text.1);
        Shell_NotifyIconW(op, a.as_ptr()) != 0
    }
}
fn path() -> Option<Text> {
    local(r"\Pulse-sessions.csv")
}
pub fn local(suffix: &str) -> Option<Text> {
    unsafe {
        let mut p = wide("");
        let n = GetEnvironmentVariableW(wide("LOCALAPPDATA").0.as_ptr(), p.0.as_mut_ptr(), 240);
        if n == 0 || n >= 235 {
            return None;
        }
        p.1 = n as usize;
        let _ = p.write_str(suffix);
        Some(p)
    }
}
pub fn open() {
    if let Some(p) = path() {
        unsafe {
            let result = ShellExecuteW(0, wide("open").0.as_ptr(), p.0.as_ptr(), 0, 0, 1);
            if result <= 32 {
                let msg = if result == 2 || result == 3 {
                    "Заверши первый замер, чтобы открыть историю."
                } else {
                    r"Открой файл %LOCALAPPDATA%\Pulse-sessions.csv в текстовом редакторе."
                };
                MessageBoxW(0, wide(msg).0.as_ptr(), wide("Pulse").0.as_ptr(), 64);
            }
        }
    }
}
pub fn save(s: &Stats) -> bool {
    unsafe {
        let Some(p) = path() else { return false };
        let f = CreateFileW(p.0.as_ptr(), 4 | 0x80, 3, 0, 4, 128, 0);
        if f == -1 {
            return false;
        }
        let mut t = [0u16; 8];
        GetLocalTime(t.as_mut_ptr());
        let mut line = wide("");
        if GetFileSize(f, 0) == 0 {
            let _=line.write_str("end_local;mode;seconds;cpu_avg_pct;cpu_peak_pct;ram_peak_MiB;gpu_peak_pct;vram_peak_MiB;gpu_peak_C;avg_fps;low_1_pct\r\n");
        }
        let _ = write!(
            line,
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02};{};{};{};{};{}",
            t[0],
            t[1],
            t[3],
            t[4],
            t[5],
            t[6],
            if s.pid > 0 {
                s.session.name()
            } else {
                "manual"
            },
            s.elapsed,
            s.sum / s.n.max(1),
            s.peak,
            s.peak_mib
        );
        for v in [
            s.gmax,
            s.vmax,
            s.tmax,
            positive(s.frames.fps),
            positive(s.frames.low),
        ] {
            let _ = line.write_str(";");
            if let Some(x) = v {
                let _ = write!(line, "{}", x);
            }
        }
        let _ = line.write_str("\r\n");
        let mut buf = [0u8; 256];
        for (x, y) in buf.iter_mut().zip(line.0) {
            *x = y as u8
        }
        let mut n = 0;
        let ok = WriteFile(f, buf.as_ptr(), line.1 as u32, &mut n, 0);
        CloseHandle(f);
        ok != 0 && n == line.1 as u32
    }
}
#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn SetFilePointer(h: H, d: i32, high: H, mode: u32) -> u32;
    pub fn ReadFile(h: H, b: *mut u8, n: u32, read: &mut u32, o: H) -> i32;
}
static mut LOG: [u8; 16384] = [0; 16384];
pub fn history(d: &Canvas) {
    d.label(24, 82, 23, WHITE, format_args!("Последние замеры"));
    for (x, t) in [
        (30, "Дата и время"),
        (200, "Режим"),
        (295, "Сек."),
        (360, "FPS"),
        (438, "1% Low"),
        (548, "GPU °C"),
    ] {
        d.label(x, 121, 14, DIM, format_args!("{}", t));
    }
    let mut row = 0;
    unsafe {
        if let Some(p) = path() {
            let h = CreateFileW(p.0.as_ptr(), 0x80000000, 7, 0, 3, 128, 0);
            if h != -1 {
                if GetFileSize(h, 0) > 16384 {
                    SetFilePointer(h, -16384, 0, 2);
                }
                let mut n = 0;
                let ptr = (&raw mut LOG).cast::<u8>();
                ReadFile(h, ptr, 16384, &mut n, 0);
                CloseHandle(h);
                for bytes in core::slice::from_raw_parts(ptr, n as usize).rsplit(|&b| b == 10) {
                    let Ok(line) = core::str::from_utf8(bytes) else {
                        continue;
                    };
                    if !line.as_bytes().first().is_some_and(u8::is_ascii_digit) {
                        continue;
                    }
                    let mut fields = [""; 12];
                    for (dst, v) in fields.iter_mut().zip(line.trim().split(';')) {
                        *dst = v
                    }
                    let y = 151 + row * 39;
                    if row % 2 == 0 {
                        d.rect(24, y, 600, 38, PANEL)
                    }
                    for (i, x) in [(0, 30), (1, 200), (2, 295), (9, 360), (10, 438), (8, 548)] {
                        let mut val = fields[i];
                        if i == 1 {
                            val = val.trim_end_matches(".exe");
                            if val.len() > 10 {
                                val = val.get(..10).unwrap_or("…");
                            }
                        }
                        d.label(
                            x,
                            y + 8,
                            15,
                            if i == 9 { MINT } else { WHITE },
                            format_args!(
                                "{}",
                                if val.is_empty() || val.len() > 22 {
                                    "—"
                                } else {
                                    val
                                }
                            ),
                        );
                    }
                    row += 1;
                    if row >= 11 {
                        break;
                    }
                }
            }
        }
    }
    if row == 0 {
        d.label(
            40,
            195,
            17,
            DIM,
            format_args!("Здесь появятся завершённые замеры."),
        );
    }
    d.label(
        24,
        607,
        15,
        DIM,
        format_args!("Исходные данные за всю сессию"),
    );
    d.label(484, 607, 16, MINT, format_args!("Открыть CSV ↗"));
}

static mut ICON: H = 0;
pub fn icon() -> H {
    unsafe {
        if ICON == 0 {
            let mut rgba = [0u32; 24 * 24];
            for y in 0..24 {
                for x in 0..24 {
                    if (2..22).contains(&x) || (2..22).contains(&y) {
                        let bar = (2..22).contains(&x)
                            && (x - 2) % 4 < 3
                            && ((y as i32) - 12).abs() < [4, 9, 6, 11, 5][(x - 2) / 4];
                        rgba[y * 24 + x] = 0xff000000 | if bar { MINT } else { BG };
                    }
                }
            }
            ICON = CreateIcon(
                GetModuleHandleW(null()),
                24,
                24,
                1,
                32,
                [0u8; 96].as_ptr(),
                rgba.as_ptr().cast(),
            );
        }
        ICON
    }
}
