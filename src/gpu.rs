use super::*;
#[repr(C)]
struct Request {
    adapter: u32,
    kind: u32,
    data: *mut u32,
    len: u32,
}
#[link(name = "gdi32", kind = "raw-dylib")]
unsafe extern "system" {
    fn D3DKMTEnumAdapters(data: *mut u32) -> i32;
    fn D3DKMTQueryAdapterInfo(data: &Request) -> i32;
    fn D3DKMTCloseAdapter(h: &u32) -> i32;
}
#[link(name = "pdh", kind = "raw-dylib")]
unsafe extern "system" {
    fn PdhOpenQueryW(file: H, ctx: H, q: &mut H) -> u32;
    fn PdhAddEnglishCounterW(q: H, path: *const u16, ctx: H, c: &mut H) -> u32;
    fn PdhCollectQueryData(q: H) -> u32;
    fn PdhGetFormattedCounterArrayW(
        c: H,
        fmt: u32,
        size: &mut u32,
        n: &mut u32,
        data: *mut u64,
    ) -> u32;
}
#[repr(C)]
struct Item {
    name: *const u16,
    status: u32,
    value: i64,
}
static mut BUF: [u64; 131072] = [0; 131072];
pub struct Gpu {
    q: H,
    load: H,
    ram: H,
    h: u32,
    id: u32,
    luid: [u32; 2],
    pub usage: Option<u32>,
    pub memory: Option<u32>,
    pub temp: Option<u32>,
}
impl Gpu {
    pub const fn new() -> Self {
        Self {
            q: 0,
            load: 0,
            ram: 0,
            h: 0,
            id: 0,
            luid: [0; 2],
            usage: None,
            memory: None,
            temp: None,
        }
    }
    pub fn name(&self) -> &'static str {
        match self.id {
            26607 => "RX 560X",
            5597 => "Vega 10",
            _ => "GPU",
        }
    }
    fn init(&mut self) {
        unsafe {
            let mut a = [0u32; 1 + 16 * 5];
            if D3DKMTEnumAdapters(a.as_mut_ptr()) != 0 {
                return;
            }
            for row in a[1..].chunks_exact(5).take(a[0] as usize) {
                let mut ids = [0u32; 7];
                D3DKMTQueryAdapterInfo(&Request {
                    adapter: row[0],
                    kind: 31,
                    data: ids.as_mut_ptr(),
                    len: 28,
                });
                if self.h == 0 || ids[2] == 26607 || (self.id != 26607 && ids[2] == 5597) {
                    if self.h != 0 {
                        D3DKMTCloseAdapter(&self.h);
                    }
                    self.h = row[0];
                    self.id = ids[2];
                    self.luid = [row[2], row[1]];
                } else {
                    D3DKMTCloseAdapter(&row[0]);
                }
            }
            if PdhOpenQueryW(0, 0, &mut self.q) == 0 {
                PdhAddEnglishCounterW(
                    self.q,
                    wide(r"\GPU Engine(*)\Utilization Percentage").0.as_ptr(),
                    0,
                    &mut self.load,
                );
                PdhAddEnglishCounterW(
                    self.q,
                    wide(r"\GPU Adapter Memory(*)\Dedicated Usage").0.as_ptr(),
                    0,
                    &mut self.ram,
                );
            }
        }
    }
    fn read(&self, c: H, engine: bool) -> Option<u32> {
        unsafe {
            let mut bytes = 1048576;
            let mut n = 0;
            let buf = (&raw mut BUF).cast::<u64>();
            if c == 0 || PdhGetFormattedCounterArrayW(c, 0x400, &mut bytes, &mut n, buf) != 0 {
                return None;
            }
            let mut key = wide("");
            let _ = write!(key, "luid_0x{:08X}_0x{:08X}_", self.luid[0], self.luid[1]);
            let mut loads = [0u32; 128];
            let mut valid = false;
            for item in core::slice::from_raw_parts(buf.cast::<Item>(), n as usize) {
                if item.status > 1 || item.value < 0 {
                    continue;
                }
                let mut len = 0;
                while item.name.add(len).read_volatile() != 0 {
                    len += 1
                }
                let mut tmp = [0u8; 192];
                for (i, x) in tmp.iter_mut().enumerate().take(len) {
                    *x = (*item.name.add(i) as u8).to_ascii_lowercase()
                }
                let s = &tmp[..len.min(192)];
                if !s.windows(key.1).any(|w| {
                    w.iter()
                        .zip(key.0.iter())
                        .all(|(&x, &y)| x == (y as u8).to_ascii_lowercase())
                }) {
                    continue;
                }
                if !engine {
                    return Some((item.value >> 20) as u32);
                }
                if let Some(p) = s.windows(5).position(|v| v == b"_eng_") {
                    let mut idx = 0;
                    for x in &s[p + 5..] {
                        if !x.is_ascii_digit() {
                            break;
                        }
                        idx = idx * 10 + (x - b'0') as usize;
                        if idx >= 128 {
                            break;
                        }
                    }
                    if idx < 128 {
                        loads[idx] += item.value.min(100) as u32;
                        valid = true;
                    }
                }
            }
            valid.then(|| (*loads.iter().max().unwrap()).min(100))
        }
    }
    pub fn tick(&mut self) {
        if self.q == 0 {
            self.init()
        }
        unsafe {
            let mut data = [0u64; 8];
            self.temp = if self.h != 0
                && D3DKMTQueryAdapterInfo(&Request {
                    adapter: self.h,
                    kind: 62,
                    data: data.as_mut_ptr().cast(),
                    len: 64,
                }) == 0
                && (10..=1300).contains(&(data[7] as u32))
            {
                Some(data[7] as u32 / 10)
            } else {
                None
            };
            PdhCollectQueryData(self.q);
            self.usage = self.read(self.load, true);
            self.memory = self.read(self.ram, false);
        }
    }
}
