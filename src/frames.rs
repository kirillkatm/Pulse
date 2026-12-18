use super::*;
#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    pub fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> H;
    pub fn Process32FirstW(h: H, e: *mut u32) -> i32;
    pub fn Process32NextW(h: H, e: *mut u32) -> i32;
    fn CreatePipe(r: &mut H, w: &mut H, sa: *const usize, n: u32) -> i32;
    fn SetHandleInformation(h: H, mask: u32, flags: u32) -> i32;
    fn PeekNamedPipe(h: H, b: H, s: u32, n: H, available: &mut u32, left: H) -> i32;
    fn ReadFile(h: H, b: *mut u8, n: u32, read: &mut u32, o: H) -> i32;
    fn CreateProcessW(
        path: *const u16,
        cmd: *mut u16,
        a: H,
        b: H,
        inherit: i32,
        flags: u32,
        env: H,
        dir: H,
        si: *const usize,
        pi: *mut H,
    ) -> i32;
    pub fn GetCurrentProcessId() -> u32;
    fn WaitForSingleObject(h: H, ms: u32) -> u32;
}
const PM: &str = r"C:\Program Files\AMD\CNext\CNext\PresentMon-x64.exe";
fn spawn(pid: u32, w: H) -> H {
    unsafe {
        let mut cmd = wide("PresentMon -session_name Pulse");
        let _ = write!(cmd, "{} ", GetCurrentProcessId());
        if pid == 0 {
            let _ = cmd.write_str("-terminate_existing");
        } else {
            let _ = write!(
                cmd,
                "-process_id {} -output_stdout -no_top -terminate_on_proc_exit",
                pid
            );
        }
        let mut si = [0usize; 13];
        si[0] = 104;
        if w != 0 {
            si[7] = 0x100 << 32;
            si[11] = w as usize;
            si[12] = w as usize;
        }
        let mut pi = [0isize; 3];
        if CreateProcessW(
            wide(PM).0.as_ptr(),
            cmd.0.as_mut_ptr(),
            0,
            0,
            (w != 0) as i32,
            0x08000000,
            0,
            0,
            si.as_ptr(),
            pi.as_mut_ptr(),
        ) == 0
        {
            return 0;
        }
        CloseHandle(pi[1]);
        pi[0]
    }
}
static mut BUFFER: [u8; 65536] = [0; 65536];
pub struct Frames {
    pub plot: [[u32; 2]; 121],
    pub samples: usize,
    pub skipped: u64,
    paused: u64,
    pub clean: u64,
    pub clean_low: u64,
    r: H,
    proc: H,
    col: usize,
    line: [u8; 1024],
    len: usize,
    bins: [u32; 10001],
    n: u64,
    total: u64,
    pub fps: u64,
    pub low: u64,
    pub failed: bool,
    pub current: u64,
}
impl Frames {
    pub const fn new() -> Self {
        Self {
            r: 0,
            plot: [[0; 2]; 121],
            samples: 0,
            skipped: 0,
            paused: 0,
            clean: 0,
            clean_low: 0,
            proc: 0,
            col: usize::MAX,
            line: [0; 1024],
            len: 0,
            bins: [0; 10001],
            n: 0,
            total: 0,
            fps: 0,
            low: 0,
            failed: false,
            current: 0,
        }
    }
    pub fn start(&mut self, pid: u32) {
        unsafe {
            self.bins.fill(0);
            self.samples = 0;
            self.skipped = 0;
            self.paused = 0;
            self.clean = 0;
            self.clean_low = 0;
            self.n = 0;
            self.total = 0;
            self.fps = 0;
            self.low = 0;
            self.current = 0;
            self.col = usize::MAX;
            self.len = 0;
            self.failed = false;
            if pid == 0 {
                return;
            }
            let mut w = 0;
            if CreatePipe(&mut self.r, &mut w, [24usize, 0, 1].as_ptr(), 1048576) == 0 {
                self.failed = true;
                return;
            }
            SetHandleInformation(self.r, 1, 0);
            self.proc = spawn(pid, w);
            CloseHandle(w);
            self.failed = self.proc == 0;
        }
    }
    fn row(&mut self) {
        let Ok(s) = core::str::from_utf8(&self.line[..self.len]) else {
            return;
        };
        if self.col == usize::MAX {
            if let Some(i) = s
                .split(',')
                .position(|x| x.trim().eq_ignore_ascii_case("MsBetweenPresents"))
            {
                self.col = i
            }
            return;
        }
        let Some(field) = s.split(',').nth(self.col) else {
            return;
        };
        let (a, b) = field.trim().split_once('.').unwrap_or((field.trim(), ""));
        let Ok(ms) = a.parse::<u64>() else { return };
        if ms > 60000 {
            return;
        }
        let mut us = ms * 1000;
        for (digit, k) in b.bytes().zip([100, 10, 1]) {
            if !digit.is_ascii_digit() {
                return;
            }
            us += (digit - b'0') as u64 * k;
        }
        if us == 0 {
            return;
        }
        self.n += 1;
        self.total += us;
        if us >= 500000 {
            self.paused += us;
            self.skipped += 1;
        }
        self.bins[((us + 50) / 100).min(if us < 500000 { 4999 } else { 10000 }) as usize] += 1;
    }
    pub fn poll(&mut self) {
        unsafe {
            if self.proc == 0 {
                return;
            }
            let before = (self.n, self.total);
            for _ in 0..32 {
                let mut available = 0;
                let mut n = 0;
                let p = (&raw mut BUFFER).cast::<u8>();
                if PeekNamedPipe(self.r, 0, 0, 0, &mut available, 0) == 0
                    || available == 0
                    || ReadFile(self.r, p, available.min(65536), &mut n, 0) == 0
                {
                    break;
                }
                for &x in core::slice::from_raw_parts(p, n as usize) {
                    if x == 10 {
                        self.row();
                        self.len = 0;
                    } else if self.len < 1024 {
                        self.line[self.len] = x;
                        self.len += 1;
                    }
                }
            }
            self.failed = WaitForSingleObject(self.proc, 0) == 0 && self.n == 0;
            self.current = (self.n - before.0) * 1000000 / (self.total - before.1).max(1);
            self.calculate();
            let n = self.n - before.0;
            if n > 0 {
                self.plot[self.samples % 121] = [
                    self.current as u32,
                    ((self.total - before.1) / n / 100) as u32,
                ];
                self.samples += 1;
            }
        }
    }
    fn calculate(&mut self) {
        self.fps = self.n * 1000000 / self.total.max(1);
        let n = self.n - self.skipped;
        self.clean = n * 1000000 / (self.total - self.paused).max(1);
        self.low = Self::slow(&self.bins, self.n);
        self.clean_low = Self::slow(&self.bins[..5000], n);
    }
    fn slow(bins: &[u32], count: u64) -> u64 {
        if count < 100 {
            return 0;
        }
        let k = count.div_ceil(100);
        let mut left = k;
        let mut sum = 0;
        for (i, &n) in bins.iter().enumerate().rev() {
            let take = left.min(n as u64);
            sum += take * i as u64;
            left -= take;
            if left == 0 {
                break;
            }
        }
        k * 10000 / sum.max(1)
    }
    pub fn stop(&mut self) {
        unsafe {
            if self.proc != 0 {
                self.poll();
                if WaitForSingleObject(self.proc, 150) != 0 {
                    let stop = spawn(0, 0);
                    if stop != 0 {
                        WaitForSingleObject(stop, 900);
                        CloseHandle(stop);
                    }
                    WaitForSingleObject(self.proc, 600);
                }
                self.poll();
                CloseHandle(self.proc);
                self.proc = 0;
            }
            if self.r != 0 {
                CloseHandle(self.r);
                self.r = 0;
            }
        }
    }
}
