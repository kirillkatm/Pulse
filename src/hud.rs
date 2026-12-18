use super::*;
#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetWindowRect(h: H, r: &mut Rect) -> i32;
    fn GetSystemMetrics(k: i32) -> i32;
    fn SetWindowLongPtrW(h: H, index: i32, v: H) -> H;
    fn SetWindowPos(h: H, after: H, x: i32, y: i32, w: i32, height: i32, flags: u32) -> i32;
    fn GetForegroundWindow() -> H;
    fn GetWindowThreadProcessId(h: H, p: &mut u32) -> u32;
    fn SetLayeredWindowAttributes(h: H, key: u32, alpha: u8, flags: u32) -> i32;
    fn RegisterHotKey(h: H, id: i32, mods: u32, key: u32) -> i32;
}
static mut EDIT: bool = false;
static mut STYLE: usize = usize::MAX;
static mut HUD: H = 0;
pub fn setup(main: H, instance: H) {
    unsafe {
        STATE.key = RegisterHotKey(main, 1, 0x4000, 0x77) != 0;
        let name = wide("PulseOverlay");
        let class = Class {
            style: 0,
            proc: paint,
            extra: 0,
            win: 0,
            instance,
            icon: 0,
            cursor: 0,
            bg: 0,
            menu: null(),
            name: name.0.as_ptr(),
        };
        if RegisterClassW(&class) == 0 {
            return;
        }
        HUD = CreateWindowExW(
            0x080800a8,
            name.0.as_ptr(),
            name.0.as_ptr(),
            0x80000000,
            (GetSystemMetrics(0) - 402).max(0),
            12,
            386,
            92,
            0,
            0,
            instance,
            0,
        );
        if HUD != 0 {
            STATE.overlay = SetLayeredWindowAttributes(HUD, 0, 224, 2) != 0;
            preferences(false);
        }
    }
}
pub fn update() {
    unsafe {
        if HUD == 0 {
            return;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        let edit = STATE.page == 3 && pid == frames::GetCurrentProcessId();
        let style = STATE.alpha + 4 * STATE.font + 16 * edit as usize;
        if STYLE != style {
            STYLE = style;
            EDIT = edit;
            SetWindowLongPtrW(HUD, -20, if edit { 0x08080088 } else { 0x080800a8 });
            SetLayeredWindowAttributes(HUD, 0, panel::OPACITY[STATE.alpha], 2);
            SetWindowPos(HUD, -1, 0, 0, 386, 92, 0x33);
        }
        if STATE.overlay && (edit || (STATE.active && pid != 0 && pid == STATE.pid)) {
            if desktop::IsWindowVisible(HUD) == 0 {
                ShowWindow(HUD, 4);
            }
            InvalidateRect(HUD, null(), 0);
        } else if desktop::IsWindowVisible(HUD) != 0 {
            ShowWindow(HUD, 0);
        }
    }
}
unsafe extern "system" fn paint(h: H, m: u32, w: usize, l: H) -> H {
    unsafe {
        if m == 0x232 {
            preferences(true);
        }
        if m == 0x84 {
            return if EDIT { 2 } else { -1 };
        }
        if m != 15 {
            return DefWindowProcW(h, m, w, l);
        }
        let mut ps = [0u64; 12];
        let dc = BeginPaint(h, ps.as_mut_ptr());
        let d = Canvas(dc);
        let s = &*(&raw const STATE);
        let c = panel::COLORS[s.color];
        let size = panel::FONT[s.font];
        d.rect(0, 0, 386, 92, BG);
        d.rect(0, 0, 3, 92, c);
        SetBkMode(dc, 1);
        if EDIT {
            d.label(13, 4, size, c, format_args!("Перетащи меня   ·   Pulse"));
        } else {
            d.label(
                13,
                4,
                size,
                c,
                format_args!(
                    "FPS {}    AVG {}    1% LOW {}",
                    Metric(positive(s.frames.current)),
                    Metric(positive(s.frames.fps)),
                    Metric(positive(s.frames.low))
                ),
            );
        }
        d.label(
            13,
            28,
            size - 2,
            WHITE,
            format_args!(
                "CPU {}%    GPU {}%    {} °C    {} МиБ",
                s.history[(s.count + 120) % 121][0],
                Metric(s.gpu.usage),
                Metric(s.gpu.temp),
                Metric(s.gpu.memory)
            ),
        );
        let f = &s.frames;
        let n = f.samples.min(121);
        d.rect(13, 83, 360, 1, PANEL);
        for i in 0..n {
            let v = f.plot[(f.samples - n + i) % 121][1];
            let ht = (v.min(500) * 30 / 500).max(1) as i32;
            d.rect(
                373 - (n - 1 - i) as i32 * 3,
                83 - ht,
                2,
                ht,
                if v >= 330 { 0xffa484 } else { c },
            );
        }
        EndPaint(h, ps.as_ptr());
        0
    }
}
pub fn plot(d: &Canvas, f: &frames::Frames) {
    let n = f.samples.min(121);
    let latest = f.plot[(f.samples + 120) % 121][1];
    d.label(
        24,
        194,
        15,
        MINT,
        format_args!("FPS   {}     /     0–200", Metric(positive(f.current))),
    );
    d.label(
        306,
        194,
        15,
        BLUE,
        format_args!(
            "Время кадра   {}.{} мс    /    0–50",
            latest / 10,
            latest % 10
        ),
    );
    for j in 0..5 {
        d.rect(24, 232 + j * 30, 600, 1, 0x273043);
    }
    if n == 0 {
        d.label(42, 275, 16, DIM, format_args!("Ожидание кадров игры"));
        return;
    }
    for (j, c, limit) in [(0, MINT, 200), (1, BLUE, 500)] {
        unsafe {
            let pen = CreatePen(0, 2, color(c));
            let old = SelectObject(d.0, pen);
            for k in 0..n {
                let x = 624 - (n - 1 - k) as i32 * 5;
                let v = f.plot[(f.samples - n + k) % 121][j].min(limit);
                let y = 352 - (v * 120 / limit) as i32;
                if k == 0 {
                    MoveToEx(d.0, x, y, 0);
                } else {
                    LineTo(d.0, x, y);
                }
                if k + 1 == n {
                    d.rect(x - 3, y - 3, 6, 6, c);
                }
            }
            SelectObject(d.0, old);
            DeleteObject(pen);
        }
    }
}

pub fn preferences(save: bool) {
    unsafe {
        if HUD == 0 {
            return;
        }
        let Some(p) = desktop::local(r"\Pulse-hud-v4.bin") else {
            return;
        };
        let h = desktop::CreateFileW(
            p.0.as_ptr(),
            if save { 0x40000000 } else { 0x80000000 },
            1,
            0,
            if save { 2 } else { 3 },
            128,
            0,
        );
        if h == -1 {
            return;
        }
        let mut n = 0;
        let mut r = Rect(0, 0, 0, 0);
        GetWindowRect(HUD, &mut r);
        let mut data = [
            r.0,
            r.1,
            STATE.color as i32,
            STATE.font as i32,
            STATE.alpha as i32,
            STATE.overlay as i32,
        ];
        if save {
            desktop::WriteFile(h, data.as_ptr().cast(), 24, &mut n, 0);
        } else if desktop::ReadFile(h, data.as_mut_ptr().cast(), 24, &mut n, 0) != 0 && n == 24 {
            STATE.color = data[2] as usize % 4;
            STATE.font = data[3] as usize % 3;
            STATE.alpha = data[4] as usize % 4;
            STATE.overlay = data[5] != 0;
            let x = data[0].clamp(0, (GetSystemMetrics(0) - 386).max(0));
            let y = data[1].clamp(0, (GetSystemMetrics(1) - 92).max(0));
            SetWindowPos(HUD, -1, x, y, 386, 92, 0x10);
        }
        CloseHandle(h);
    }
}
