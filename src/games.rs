use super::*;
#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    fn EnumWindows(cb: unsafe extern "system" fn(H, H) -> i32, data: H) -> i32;
    fn GetWindowTextLengthW(h: H) -> i32;
    fn GetWindowThreadProcessId(h: H, p: &mut u32) -> u32;
    fn GetForegroundWindow() -> H;
    fn CreatePopupMenu() -> H;
    fn AppendMenuW(menu: H, flags: u32, id: usize, name: *const u16) -> i32;
    fn TrackPopupMenu(menu: H, flags: u32, x: i32, y: i32, r: i32, h: H, rect: H) -> u32;
    fn DestroyMenu(menu: H) -> i32;
    fn GetCursorPos(p: *mut i32) -> i32;
}
#[derive(Copy, Clone)]
pub struct Target {
    pub pid: u32,
    name: [u8; 48],
    len: usize,
}
impl Target {
    pub const EMPTY: Self = Self {
        pid: 0,
        name: [0; 48],
        len: 0,
    };
    pub fn name(&self) -> &str {
        core::str::from_utf8(&self.name[..self.len]).unwrap_or("?")
    }
    pub fn short(&self) -> &str {
        let s = self.name().trim_end_matches(".exe");
        &s[..s.len().min(16)]
    }
    fn known(&self) -> bool {
        if cfg!(feature = "bench") {
            return self.name() == "pulsebench.exe";
        }
        matches!(
            self.name(),
            "cs2.exe"
                | "dota2.exe"
                | "gta5.exe"
                | "gta5_enhanced.exe"
                | "valorant-win64-shipping.exe"
                | "fortniteclient-win64-shipping.exe"
                | "r5apex.exe"
                | "r5apex_dx12.exe"
                | "overwatch.exe"
                | "rocketleague.exe"
                | "league of legends.exe"
                | "robloxplayerbeta.exe"
                | "minecraft.windows.exe"
                | "terraria.exe"
                | "rustclient.exe"
                | "witcher3.exe"
                | "cyberpunk2077.exe"
                | "rainbowsix.exe"
                | "tslgame.exe"
                | "warframe.x64.exe"
                | "eurotrucks2.exe"
                | "war3.exe"
                | "pubg.exe"
                | "genshinimpact.exe"
                | "eldenring.exe"
                | "aces.exe"
                | "worldoftanks.exe"
                | "tanks.exe"
                | "beamng.drive.x64.exe"
                | "hl2.exe"
                | "csgo.exe"
                | "tf_win64.exe"
                | "deadlock.exe"
                | "forzahorizon5.exe"
                | "osu!.exe"
                | "geometrydash.exe"
        ) || self.name().ends_with("-win64-shipping.exe")
    }
}
struct List {
    pids: [u32; 256],
    len: usize,
}
unsafe extern "system" fn collect(h: H, ctx: H) -> i32 {
    unsafe {
        let l = &mut *(ctx as *mut List);
        if desktop::IsWindowVisible(h) != 0 && GetWindowTextLengthW(h) > 0 && l.len < 256 {
            let mut pid = 0;
            GetWindowThreadProcessId(h, &mut pid);
            if pid != frames::GetCurrentProcessId() && !l.pids[..l.len].contains(&pid) {
                l.pids[l.len] = pid;
                l.len += 1;
            }
        }
        1
    }
}
pub fn scan(manual: Target, seen: u32, menu: H) -> Option<Target> {
    unsafe {
        let mut list = List {
            pids: [0; 256],
            len: 0,
        };
        if menu != 0 {
            EnumWindows(collect, (&raw mut list) as H);
        }
        let mut fg = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut fg);
        let h = frames::CreateToolhelp32Snapshot(2, 0);
        if h == -1 {
            return None;
        }
        let mut e = [568u64; 71];
        let p = e.as_mut_ptr().cast::<u32>();
        let mut ok = frames::Process32FirstW(h, p);
        let mut best = Target::EMPTY;
        while ok != 0 {
            let pid = *p.add(2);
            let mut t = Target {
                pid,
                ..Target::EMPTY
            };
            let name = p.cast::<u16>().add(22);
            for i in 0..48 {
                let c = *name.add(i);
                if c == 0 {
                    break;
                }
                let byte = c as u8;
                t.name[i] = if c < 128
                    && (byte.is_ascii_alphanumeric() || b"._- !".contains(&byte))
                    && !(i == 0 && byte == 45)
                {
                    byte.to_ascii_lowercase()
                } else {
                    b'_'
                };
                t.len += 1;
            }
            if menu != 0 {
                if list.pids[..list.len].contains(&pid) {
                    let mut label = wide("");
                    let _ = write!(label, "{}     ·     PID {}", t.name(), pid);
                    AppendMenuW(
                        menu,
                        if manual.pid == pid { 8 } else { 0 },
                        pid as usize,
                        label.0.as_ptr(),
                    );
                }
            } else if manual.pid != 0 {
                if manual.pid == pid && (manual.len == 0 || manual.name() == t.name()) {
                    best = t;
                    break;
                }
            } else if t.known() {
                if pid == fg {
                    best = t;
                    break;
                }
                if best.pid == 0 || pid == seen {
                    best = t;
                }
            }
            ok = frames::Process32NextW(h, p);
        }
        CloseHandle(h);
        Some(best)
    }
}
pub fn choose(h: H) -> Option<Target> {
    unsafe {
        let m = CreatePopupMenu();
        if m == 0 {
            return None;
        }
        AppendMenuW(
            m,
            if STATE.manual.pid == 0 { 8 } else { 0 },
            1,
            wide("Автоопределение игр").0.as_ptr(),
        );
        AppendMenuW(m, 0x800, 0, null());
        scan(STATE.manual, 0, m);
        let mut pt = [0; 2];
        GetCursorPos(pt.as_mut_ptr());
        let pid = TrackPopupMenu(m, 0x102, pt[0], pt[1], 0, h, 0);
        DestroyMenu(m);
        match pid {
            0 => None,
            1 => Some(Target::EMPTY),
            _ => scan(
                Target {
                    pid,
                    ..Target::EMPTY
                },
                0,
                0,
            )
            .filter(|t| t.pid != 0),
        }
    }
}
