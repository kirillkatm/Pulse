use super::*;
#[link(name = "ntdll", kind = "raw-dylib")]
unsafe extern "system" {
    fn NtQuerySystemInformation(class: u32, buf: *mut i64, len: u32, out: &mut u32) -> i32;
}
pub struct Cores {
    prev: [[i64; 6]; 64],
    count: usize,
    load: [u8; 64],
    pub max: u8,
}
impl Cores {
    pub const fn new() -> Self {
        Self {
            prev: [[0; 6]; 64],
            count: 0,
            load: [0; 64],
            max: 0,
        }
    }
    pub fn tick(&mut self) {
        let mut now = [[0i64; 6]; 64];
        let mut bytes = 0;
        if unsafe { NtQuerySystemInformation(8, now.as_mut_ptr().cast(), 3072, &mut bytes) } != 0 {
            return;
        }
        self.max = 0;
        for (i, v) in now.iter().take(bytes as usize / 48).enumerate() {
            let old = self.prev[i];
            self.prev[i] = *v;
            let dt = v[1] + v[2] - old[1] - old[2];
            if old[1] > 0 && dt > 0 {
                self.load[i] = ((dt - v[0] + old[0]) * 100 / dt).clamp(0, 100) as u8;
                self.max = self.max.max(self.load[i]);
                self.count = i + 1;
            }
        }
    }
}
pub const COLORS: [u32; 4] = [MINT, 0xffbe70, 0x86cbff, 0xfba2cb];
pub const OPACITY: [u8; 4] = [224, 255, 144, 185];
pub const FONT: [i32; 3] = [16, 19, 14];
pub fn draw(s: &Stats, d: &Canvas) {
    macro_rules! label{($x:expr,$y:expr,$sz:expr,$c:expr,$($arg:tt)*)=>{d.label($x,$y,$sz,$c,format_args!($($arg)*))}}
    d.rect(24, 71, 600, 105, PANEL);
    label!(
        40,
        83,
        14,
        DIM,
        "{}",
        if s.manual.pid == 0 {
            "АВТООПРЕДЕЛЕНИЕ"
        } else {
            "РУЧНОЙ ВЫБОР"
        }
    );
    if s.seen == 0 {
        label!(40, 111, 20, WHITE, "Ожидание игры");
    } else {
        label!(
            40,
            111,
            20,
            WHITE,
            "{}   ·   PID {}",
            s.target.short(),
            s.seen
        );
    }
    label!(
        40,
        144,
        14,
        DIM,
        "Для другой игры выбери её окно из списка."
    );
    d.rect(438, 97, 169, 47, MINT);
    label!(455, 108, 17, BG, "Выбрать игру  ▾");
    label!(24, 193, 20, WHITE, "Оверлей");
    let accent = COLORS[s.color];
    for (x, w, name) in [
        (24, 122, "HUD"),
        (154, 122, "Цвет"),
        (284, 148, "Плотность"),
        (440, 184, "Шрифт"),
    ] {
        d.rect(x, 231, w, 59, PANEL);
        label!(x + 12, 237, 13, DIM, "{}", name);
        match x {
            24 => label!(
                x + 12,
                257,
                16,
                accent,
                "{}",
                if s.overlay { "Вкл" } else { "Выкл" }
            ),
            154 => {
                d.rect(x + 12, 266, 87, 6, accent);
            }
            284 => label!(
                x + 12,
                257,
                16,
                WHITE,
                "{} %",
                OPACITY[s.alpha] as u32 * 100 / 255
            ),
            _ => label!(x + 12, 257, 16, WHITE, "{} px", FONT[s.font]),
        }
    }
    label!(
        24,
        306,
        15,
        DIM,
        "Нажми на параметр для смены. Перетащи панель мышью в этом режиме."
    );
    label!(24, 350, 19, WHITE, "Логические процессоры");
    let c = &s.cores;
    if c.count == 0 {
        label!(24, 395, 15, DIM, "Нет данных");
    }
    let n = c.count.min(64);
    let cols = if n > 24 { 8 } else { 4 };
    let rows = n.div_ceil(cols).max(1);
    let height = (148 / rows as i32).min(55);
    for i in 0..n {
        let x = 24 + (i % cols) as i32 * (600 / cols as i32);
        let y = 389 + (i / cols) as i32 * height;
        let w = 600 / cols as i32 - 10;
        let v = c.load[i] as i32;
        label!(
            x,
            y,
            if height < 26 { 11 } else { 14 },
            WHITE,
            "#{}   {}%",
            i + 1,
            v
        );
        d.rect(x, y + height - 5, w, 3, PANEL);
        d.rect(
            x,
            y + height - 5,
            w * v / 100,
            3,
            if v >= 90 { 0xffac91 } else { accent },
        );
    }
    d.rect(24, 547, 600, 91, PANEL);
    label!(
        40,
        559,
        15,
        accent,
        "{}",
        if s.frames.current > 0 && s.active {
            "Сейчас  ·  возможное ограничение"
        } else {
            "Диагностика"
        }
    );
    let note = if s.frames.current == 0 || !s.active {
        "Запусти игру и начни замер для анализа нагрузки."
    } else if s.gpu.usage.is_some_and(|v| v >= 95) {
        "GPU загружен почти полностью. Проверь снижение разрешения."
    } else if c.max >= 92 {
        "Высокая нагрузка на поток CPU. Проверь фоновые приложения."
    } else if s.history[(s.count + 120) % 121][1] >= 94 {
        "Мало свободной памяти. Проверь потребление RAM."
    } else {
        "Явной перегрузки нет. Проверь лимит FPS и время кадра."
    };
    label!(40, 590, 15, WHITE, "{}", note);
}
