#![no_std]
#![no_main]
#![windows_subsystem = "windows"]
#![allow(non_snake_case)]
use core::ffi::c_void;
use core::{
    fmt::{Arguments, Write},
    ptr::null,
};
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    unsafe { ExitProcess(2) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn memset(p: *mut c_void, c: i32, n: usize) -> *mut c_void {
    for i in 0..n {
        unsafe { p.cast::<u8>().add(i).write_volatile(c as u8) }
    }
    p
}
#[unsafe(no_mangle)]
unsafe extern "C" fn memcpy(p: *mut c_void, s: *const c_void, n: usize) -> *mut c_void {
    for i in 0..n {
        unsafe {
            p.cast::<u8>()
                .add(i)
                .write_volatile(s.cast::<u8>().add(i).read_volatile())
        }
    }
    p
}
mod desktop;
mod frames;
mod games;
mod gpu;
mod hud;
mod panel;
fn positive(v: u64) -> Option<u32> {
    (v > 0).then_some(v as u32)
}
struct Metric(Option<u32>);
impl core::fmt::Display for Metric {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        match self.0 {
            Some(x) => write!(f, "{}", x),
            None => f.write_str("—"),
        }
    }
}
type H = isize;
type Proc = unsafe extern "system" fn(H, u32, usize, H) -> H;
#[repr(C)]
struct Class {
    style: u32,
    proc: Proc,
    extra: i32,
    win: i32,
    instance: H,
    icon: H,
    cursor: H,
    bg: H,
    menu: *const u16,
    name: *const u16,
}
#[repr(C)]
struct Rect(i32, i32, i32, i32);
#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn CloseHandle(h: H) -> i32;
    fn ExitProcess(code: u32) -> !;
    fn GetModuleHandleW(name: *const u16) -> H;
    fn GetSystemTimes(idle: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
    fn GlobalMemoryStatusEx(data: *mut u64) -> i32;
    fn GetTickCount64() -> u64;

}
#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    fn RegisterClassW(c: &Class) -> u16;
    fn LoadCursorW(h: H, id: usize) -> H;
    fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: H,
        menu: H,
        instance: H,
        param: H,
    ) -> H;
    fn AdjustWindowRect(r: &mut Rect, style: u32, menu: i32) -> i32;
    fn DefWindowProcW(h: H, m: u32, w: usize, l: H) -> H;
    fn GetMessageW(msg: *mut u64, h: H, a: u32, b: u32) -> i32;
    fn DispatchMessageW(msg: *const u64) -> H;
    fn SetTimer(h: H, id: usize, ms: u32, proc: H) -> usize;
    fn InvalidateRect(h: H, r: *const Rect, erase: i32) -> i32;
    fn BeginPaint(h: H, p: *mut u64) -> H;
    fn EndPaint(h: H, p: *const u64) -> i32;
    fn FillRect(dc: H, r: &Rect, brush: H) -> i32;
    fn ShowWindow(h: H, command: i32) -> i32;
    fn IsIconic(h: H) -> i32;
}
#[link(name = "gdi32", kind = "raw-dylib")]
unsafe extern "system" {
    fn CreateSolidBrush(rgb: u32) -> H;
    fn DeleteObject(o: H) -> i32;
    fn SelectObject(dc: H, obj: H) -> H;
    fn SetTextColor(dc: H, c: u32) -> u32;
    fn SetBkMode(dc: H, mode: i32) -> i32;
    fn CreateFontW(
        height: i32,
        width: i32,
        esc: i32,
        orient: i32,
        weight: i32,
        it: u32,
        under: u32,
        strike: u32,
        charset: u32,
        out: u32,
        clip: u32,
        q: u32,
        pitch: u32,
        name: *const u16,
    ) -> H;
    fn TextOutW(dc: H, x: i32, y: i32, t: *const u16, n: i32) -> i32;
    fn CreatePen(style: i32, width: i32, color: u32) -> H;
    fn MoveToEx(dc: H, x: i32, y: i32, old: H) -> i32;
    fn LineTo(dc: H, x: i32, y: i32) -> i32;
    fn CreateCompatibleDC(dc: H) -> H;
    fn CreateCompatibleBitmap(dc: H, w: i32, h: i32) -> H;
    fn BitBlt(dc: H, x: i32, y: i32, w: i32, h: i32, src: H, a: i32, b: i32, op: u32) -> i32;
    fn DeleteDC(dc: H) -> i32;
}
struct Text([u16; 256], usize);
impl Write for Text {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for c in s.encode_utf16() {
            if self.1 >= 255 {
                return Err(core::fmt::Error);
            }
            self.0[self.1] = c;
            self.1 += 1
        }
        Ok(())
    }
}
fn wide(s: &str) -> Text {
    let mut t = Text([0; 256], 0);
    let _ = t.write_str(s);
    t
}
fn color(c: u32) -> u32 {
    c.swap_bytes() >> 8
}
const WHITE: u32 = 0xf4f6fc;
const MINT: u32 = 0x64edc0;
const BLUE: u32 = 0x9daaff;
const DIM: u32 = 0xa7b1c7;
const BG: u32 = 0x0e111a;
const PANEL: u32 = 0x191f2d;
struct Canvas(H);
impl Canvas {
    fn rect(&self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        unsafe {
            let b = CreateSolidBrush(color(c));
            FillRect(self.0, &Rect(x, y, x + w, y + h), b);
            DeleteObject(b);
        }
    }
    fn label(&self, x: i32, y: i32, size: i32, c: u32, args: Arguments) {
        let mut t = wide("");
        let _ = t.write_fmt(args);
        unsafe {
            let font = CreateFontW(
                -size,
                0,
                0,
                0,
                if size >= 18 { 650 } else { 500 },
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                wide("Segoe UI").0.as_ptr(),
            );
            let old = SelectObject(self.0, font);
            SetTextColor(self.0, color(c));
            TextOutW(self.0, x, y, t.0.as_ptr(), t.1 as i32);
            SelectObject(self.0, old);
            DeleteObject(font);
        }
    }
}
struct Stats {
    manual: games::Target,
    target: games::Target,
    session: games::Target,
    cores: panel::Cores,
    color: usize,
    font: usize,
    alpha: usize,
    page: u8,
    key: bool,
    overlay: bool,
    gpu: gpu::Gpu,
    frames: frames::Frames,
    pid: u32,
    seen: u32,
    gmax: Option<u32>,
    vmax: Option<u32>,
    tmax: Option<u32>,
    peak_mib: u64,
    saved: Option<bool>,
    prev: [u64; 3],
    history: [[u8; 2]; 121],
    count: usize,
    used: u64,
    total: u64,
    active: bool,
    start: u64,
    elapsed: u64,
    n: u64,
    sum: u64,
    peak: u8,
    max_mem: u64,
    valid: bool,
}
static mut STATE: Stats = Stats {
    manual: games::Target::EMPTY,
    target: games::Target::EMPTY,
    session: games::Target::EMPTY,
    cores: panel::Cores::new(),
    color: 0,
    font: 0,
    alpha: 0,
    page: 0,
    key: false,
    overlay: false,
    gpu: gpu::Gpu::new(),
    frames: frames::Frames::new(),
    pid: 0,
    seen: 0,
    gmax: None,
    vmax: None,
    tmax: None,
    peak_mib: 0,
    saved: None,
    prev: [0; 3],
    history: [[0; 2]; 121],
    count: 0,
    used: 0,
    total: 0,
    active: false,
    start: 0,
    elapsed: 0,
    n: 0,
    sum: 0,
    peak: 0,
    max_mem: 0,
    valid: false,
};
impl Stats {
    fn tick(&mut self) {
        self.gpu.tick();
        self.cores.tick();
        if let Some(t) = games::scan(self.manual, self.seen, 0) {
            let pid = t.pid;
            if pid == 0 {
                self.manual = games::Target::EMPTY;
            }
            self.target = t;
            if pid != self.seen {
                if self.active && (self.pid != 0 || pid != 0) {
                    self.toggle()
                }
                self.seen = pid;
                if pid != 0 {
                    self.toggle()
                }
            }
        }
        if self.active {
            self.frames.poll();
        }
        let mut times = [0u64; 3];
        let mut mem = [0u64; 8];
        mem[0] = 64;
        self.valid = false;
        unsafe {
            if GetSystemTimes(&mut times[0], &mut times[1], &mut times[2]) == 0
                || GlobalMemoryStatusEx(mem.as_mut_ptr()) == 0
            {
                return;
            }
        }
        let [idle, k, u] = times;
        let [i0, k0, u0] = self.prev;
        self.prev = times;
        let dt = (k + u).saturating_sub(k0 + u0);
        if dt == 0 || k0 == 0 || mem[1] == 0 {
            return;
        }
        let cpu = (100 * dt.saturating_sub(idle.saturating_sub(i0)) / dt) as u8;
        let used = mem[1] - mem[2];
        self.used = used * 10 >> 30;
        self.total = mem[1] * 10 >> 30;
        self.history[self.count % 121] = [cpu, (used * 100 / mem[1]) as u8];
        self.count += 1;
        self.valid = true;
        if self.active {
            self.gmax = self.gmax.max(self.gpu.usage);
            self.vmax = self.vmax.max(self.gpu.memory);
            self.tmax = self.tmax.max(self.gpu.temp);
            self.peak_mib = self.peak_mib.max(used >> 20);
            self.n += 1;
            self.sum += cpu as u64;
            self.peak = self.peak.max(cpu);
            self.max_mem = self.max_mem.max(self.used);
            self.elapsed = (unsafe { GetTickCount64() } - self.start) / 1000;
        }
    }
    fn toggle(&mut self) {
        self.active = !self.active;
        if self.active {
            self.session = self.target;
            self.pid = self.seen;
            self.frames.start(self.pid);
            if self.page < 2 {
                self.page = if self.pid > 0 { 1 } else { 0 };
            }
            self.gmax = None;
            self.vmax = None;
            self.tmax = None;
            self.peak_mib = 0;
            self.saved = None;
            self.start = unsafe { GetTickCount64() };
            self.elapsed = 0;
            self.sum = 0;
            self.peak = 0;
            self.n = 0;
            self.max_mem = 0;
        } else {
            self.frames.stop();
            self.elapsed = (unsafe { GetTickCount64() } - self.start) / 1000;
            if self.n > 0 {
                self.saved = Some(desktop::save(self));
            }
        }
    }
    fn draw(&self, d: Canvas) {
        macro_rules! txt{($x:expr,$y:expr,$s:expr,$c:expr,$($a:tt)*)=>{d.label($x,$y,$s,$c,format_args!($($a)*))}}
        d.rect(0, 0, 648, 660, BG);
        unsafe {
            SetBkMode(d.0, 1);
        }
        for (i, h) in [10, 24, 16, 30, 12].iter().enumerate() {
            d.rect(24 + i as i32 * 6, 37 - h / 2, 4, *h, MINT)
        }
        txt!(66, 15, 29, WHITE, "Pulse");
        txt!(156, 27, 14, DIM, "0.4");
        for (id, x, title) in [(0, 213, "Система"), (1, 317, "Кадры"), (2, 407, "История")]
        {
            txt!(
                x,
                25,
                16,
                if self.page == id { MINT } else { DIM },
                "{}",
                title
            );
            if self.page == id {
                d.rect(x, 51, 62, 2, MINT);
            }
        }
        txt!(
            501,
            25,
            16,
            if self.page == 3 { MINT } else { WHITE },
            "Игра и HUD"
        );
        if self.page == 3 {
            d.rect(501, 51, 91, 2, MINT);
            panel::draw(self, &d);
            return;
        }
        if self.page == 2 {
            desktop::history(&d);
            return;
        }
        let now = self.history[(self.count + 120) % 121];
        for (j, x, c, title) in [(0, 24, MINT, "ПРОЦЕССОР"), (1, 332, BLUE, "ПАМЯТЬ")]
        {
            d.rect(x, 72, 292, 104, PANEL);
            txt!(x + 18, 85, 14, c, "{}", title);
            if self.valid {
                txt!(x + 16, 103, 38, WHITE, "{}%", now[j]);
                if j == 1 {
                    txt!(
                        x + 116,
                        124,
                        15,
                        DIM,
                        "{}.{}/{}.{} ГиБ",
                        self.used / 10,
                        self.used % 10,
                        self.total / 10,
                        self.total % 10
                    );
                }
                d.rect(x + 18, 157, 256, 4, 0x313a50);
                d.rect(x + 18, 157, 256 * now[j] as i32 / 100, 4, c);
            } else {
                txt!(x + 18, 114, 18, DIM, "Нет данных");
            }
        }
        if self.page == 1 {
            hud::plot(&d, &self.frames);
        } else {
            txt!(24, 194, 16, WHITE, "Нагрузка за 2 минуты");
            txt!(479, 195, 14, MINT, "●  CPU");
            txt!(564, 195, 14, BLUE, "●  RAM");
            for j in 0..5 {
                d.rect(24, 232 + j * 30, 600, 1, 0x273043);
            }
            for (j, c) in [(1, BLUE), (0, MINT)] {
                unsafe {
                    let pen = CreatePen(0, 2, color(c));
                    let old = SelectObject(d.0, pen);
                    let n = self.count.min(121);
                    for a in 0..n {
                        let x = 624 - (n - 1 - a) as i32 * 5;
                        let y =
                            352 - self.history[(self.count - n + a) % 121][j] as i32 * 120 / 100;
                        if a == 0 {
                            MoveToEx(d.0, x, y, 0);
                        } else {
                            LineTo(d.0, x, y);
                        }
                        if a + 1 == n {
                            d.rect(x - 3, y - 3, 6, 6, c);
                        }
                    }
                    SelectObject(d.0, old);
                    DeleteObject(pen);
                }
            }
        }
        d.rect(24, 376, 600, 86, PANEL);
        let g = &self.gpu;
        txt!(41, 387, 16, MINT, "{}    {} %", g.name(), Metric(g.usage));
        txt!(240, 387, 16, WHITE, "VRAM   {} МиБ", Metric(g.memory));
        txt!(477, 387, 16, WHITE, "GPU   {} °C", Metric(g.temp));
        let f = &self.frames;
        if f.failed && f.fps == 0 {
            txt!(
                41,
                423,
                15,
                DIM,
                "PresentMon недоступен   ·   замер CPU и GPU продолжается"
            );
        } else if self.pid == 0 {
            txt!(41, 423, 15, DIM, "FPS и 1% Low появятся при запуске игры");
        } else {
            txt!(
                41,
                423,
                16,
                BLUE,
                "FPS   {}",
                Metric(if self.active {
                    positive(f.current)
                } else {
                    None
                })
            );
            txt!(240, 423, 16, WHITE, "Средний   {}", Metric(positive(f.fps)));
            txt!(477, 423, 16, WHITE, "1% Low   {}", Metric(positive(f.low)));
        }
        d.rect(24, 478, 600, 106, PANEL);
        if self.page == 1 {
            txt!(
                24,
                593,
                15,
                BLUE,
                "Без пауз ≥ 500 мс    ·    {} FPS    ·    1% Low {}    ·    пропущено {}",
                Metric(positive(f.clean)),
                Metric(positive(f.clean_low)),
                f.skipped
            );
        }
        txt!(
            24,
            624,
            14,
            DIM,
            "{}",
            if self.key {
                "F8   Старт / стоп"
            } else {
                "F8 занята  ·  Пробел в окне"
            }
        );
        txt!(
            259,
            624,
            14,
            DIM,
            "{}",
            match self.saved {
                Some(true) => "Сохранено",
                Some(false) => "Ошибка CSV",
                None =>
                    if self.seen > 0 {
                        "Игра запущена"
                    } else {
                        "Автовыбор игры"
                    },
            }
        );
        txt!(481, 624, 14, MINT, "История  →");
        let status = if self.active {
            if self.pid != 0 {
                self.session.short()
            } else {
                "Идёт замер"
            }
        } else if self.n > 0 {
            "Итог сессии"
        } else {
            "Игровая сессия"
        };
        txt!(
            42,
            493,
            20,
            WHITE,
            "{}    {:02}:{:02}",
            status,
            self.elapsed / 60,
            self.elapsed % 60
        );
        if self.n > 0 {
            txt!(
                42,
                535,
                15,
                DIM,
                "CPU в среднем {}%   ·   пик {}%   ·   RAM до {}.{} ГиБ",
                self.sum / self.n,
                self.peak,
                self.max_mem / 10,
                self.max_mem % 10
            );
        } else {
            txt!(42, 535, 15, DIM, "Запусти игру или начни замер вручную.");
        }
        d.rect(448, 507, 156, 48, if self.active { 0xffac91 } else { MINT });
        txt!(
            467,
            519,
            17,
            BG,
            "{}",
            if self.active {
                "Остановить"
            } else {
                "Начать замер"
            }
        );
    }
}
// Only the window thread accesses STATE. No borrow spans message dispatch.
unsafe extern "system" fn window(h: H, m: u32, w: usize, l: H) -> H {
    unsafe {
        match m {
            2 => {
                if STATE.active {
                    (*(&raw mut STATE)).toggle();
                }
                desktop::tray(h, 2);
                ExitProcess(0)
            }
            5 if w == 1 => {
                if desktop::tray(h, 0) {
                    ShowWindow(h, 0);
                }
            }
            0x8001 if l == 0x202 || l == 0x205 => {
                desktop::tray(h, 2);
                ShowWindow(h, 9);
                desktop::SetForegroundWindow(h);
            }
            0x201 if (12..61).contains(&(l >> 16)) => {
                match l & 65535 {
                    200..=303 => STATE.page = 0,
                    304..=393 => STATE.page = 1,
                    394..=491 => STATE.page = 2,
                    492..=633 => STATE.page = 3,
                    _ => {}
                }
                hud::update();
                InvalidateRect(h, null(), 0);
            }
            0x201 if STATE.page == 3 => {
                let x = l & 65535;
                let y = l >> 16;
                if (97..145).contains(&y) && (438..607).contains(&x) {
                    if let Some(t) = games::choose(h) {
                        STATE.manual = t;
                        (*(&raw mut STATE)).tick();
                    }
                } else if (231..291).contains(&y) {
                    match x {
                        24..=146 => STATE.overlay = !STATE.overlay,
                        154..=276 => STATE.color = (STATE.color + 1) % 4,
                        284..=432 => STATE.alpha = (STATE.alpha + 1) % 4,
                        440..=624 => STATE.font = (STATE.font + 1) % 3,
                        _ => {}
                    }
                }
                hud::preferences(true);
                hud::update();
                InvalidateRect(h, null(), 0);
            }
            0x201 if (465..624).contains(&(l & 65535)) && (590..656).contains(&(l >> 16)) => {
                if STATE.page == 2 {
                    desktop::open()
                } else {
                    STATE.page = 2;
                    InvalidateRect(h, null(), 0);
                }
            }
            0x312 if w == 1 => {
                (*(&raw mut STATE)).toggle();
                hud::update();
                InvalidateRect(h, null(), 0);
            }
            0x113 => {
                (*(&raw mut STATE)).tick();
                hud::update();
                if IsIconic(h) == 0 && desktop::IsWindowVisible(h) != 0 {
                    InvalidateRect(h, null(), 0);
                }
            }
            0x201 | 0x100 => {
                if (STATE.page != 2
                    && m == 0x201
                    && (448..604).contains(&(l & 65535))
                    && (507..555).contains(&(l >> 16)))
                    || (m == 0x100 && w == 32 && l & (1 << 30) == 0)
                {
                    (*(&raw mut STATE)).toggle();
                    InvalidateRect(h, null(), 0);
                }
            }
            15 => {
                let mut paint = [0u64; 12];
                let dc = BeginPaint(h, paint.as_mut_ptr());
                let buf = CreateCompatibleDC(dc);
                let bitmap = CreateCompatibleBitmap(dc, 648, 660);
                let old = SelectObject(buf, bitmap);
                (*(&raw const STATE)).draw(Canvas(buf));
                BitBlt(dc, 0, 0, 648, 660, buf, 0, 0, 0xcc0020);
                SelectObject(buf, old);
                DeleteObject(bitmap);
                DeleteDC(buf);
                EndPaint(h, paint.as_ptr());
            }
            _ => return DefWindowProcW(h, m, w, l),
        }
        0
    }
}
#[unsafe(no_mangle)]
pub extern "system" fn entry() -> ! {
    unsafe {
        let instance = GetModuleHandleW(null());
        let name = wide("Pulse");
        let class = Class {
            style: 0,
            proc: window,
            extra: 0,
            win: 0,
            instance,
            icon: desktop::icon(),
            cursor: LoadCursorW(0, 32512),
            bg: 0,
            menu: null(),
            name: name.0.as_ptr(),
        };
        if RegisterClassW(&class) == 0 {
            ExitProcess(3)
        }
        let mut r = Rect(0, 0, 648, 660);
        let style = 0x10ca0000;
        AdjustWindowRect(&mut r, style, 0);
        let h = CreateWindowExW(
            0,
            name.0.as_ptr(),
            name.0.as_ptr(),
            style,
            i32::MIN,
            0,
            r.2 - r.0,
            r.3 - r.1,
            0,
            0,
            instance,
            0,
        );
        if h == 0 || SetTimer(h, 1, 1000, 0) == 0 {
            ExitProcess(4)
        }
        (*(&raw mut STATE)).tick();
        hud::setup(h, instance);
        ShowWindow(h, 5);
        ShowWindow(h, 5);
        let mut msg = [0u64; 8];
        while GetMessageW(msg.as_mut_ptr(), 0, 0, 0) > 0 {
            DispatchMessageW(msg.as_ptr());
        }
        ExitProcess(0)
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn memcmp(a: *const c_void, b: *const c_void, n: usize) -> i32 {
    for i in 0..n {
        unsafe {
            let diff = a.cast::<u8>().add(i).read_volatile() as i32
                - b.cast::<u8>().add(i).read_volatile() as i32;
            if diff != 0 {
                return diff;
            }
        }
    }
    0
}
