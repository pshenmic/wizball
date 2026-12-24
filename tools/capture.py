#!/usr/bin/env python3
"""VICE reference capture pipeline for the Wizball remake.

Stdlib only — host key injection uses CoreGraphics (CGEventPostToPid) via
ctypes; no third-party packages.

Manages a persistent x64sc session and drives it through VICE's text remote
monitor (TCP 127.0.0.1:6510). All reference art/audio is captured from the
running emulator — nothing is extracted from the disk image.

AUDIO POLICY (hard requirement): this script NEVER touches macOS audio
settings — no output-device switching, no system volume/mute commands. The
emulator runs with VICE's `dump` sound device, which plays NOTHING, plus a
boot-time WAV recorder fed the same sample buffer (real SID audio). rec()
slices byte ranges out of that continuous session recording.

Subcommands:
  boot                 ensure the emulator session is running (idempotent)
  status               show session state + current screen text
  shot <name>          screenshot -> reference/<name>.png (+ .bmp for analysis)
  rec <name> <seconds> record audio -> reference/<name>.wav (byte-range slice
                       of the continuous boot-time session recording; dump
                       device keeps playback silent)
  mon <cmd> [...]      send monitor command(s), print replies, resume emulation
  wait [seconds]       block until the monitor can trap (display unblanked
                       after a crack disk load); single patient connection
  frames <name> <n>    capture n consecutive frames (one trap per frame via a
                       raster-line-filtered watchpoint) -> reference/<name>_NNN.bmp
  wlog <name> <addr> <hits>  log store-watchpoint hits on <addr> with the stored
                       value + exact cycle stamp (registers LIN/CYC) per hit
                       -> reference/<name>.json
  key <down|up> <key>  hold/release a host key in the VICE window (joystick via
                       keyset); keys: up down left right fire space return
  quit                 terminate the emulator session
  ascii <file> [c] [r] ASCII-art render of a capture (verification aid)
  hist <file>          color histogram of a capture
  pal <file.bmp>       dump a VICE BMP's palette (its rendered C64 colors)

Protocol notes (VICE 3.10, verified against src/monitor/monitor_network.c):
  * Connecting alone does NOT open the monitor; the first command byte makes
    the emulator trap into the monitor at the next vsync (monitor_vsync_hook).
    While the display is blanked (DEN=0, e.g. during disk loads) PAL vsync is
    skipped and the monitor cannot trap — wait for visible output or warp.
  * Commands are '\\n'-terminated text; replies end with a '(C:$xxxx) ' prompt.
  * 'exit' resumes emulation. NEVER close the socket while the monitor is
    paused mid-session: VICE 3.10 keeps writing to the dead socket (broken
    pipe) and flaps. Always resume first.
  * Do NOT use -initbreak reset: if the monitor opens before a remote client
    is connected it binds to the native GTK console and locks out the network
    session. Let the first remote command trap via the vsync hook instead.
"""
import ctypes
import json
import os
import re
import socket
import struct
import subprocess
import sys
import time
import wave
import zlib
from collections import Counter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REF = os.path.join(ROOT, 'reference')
TMP = os.path.join(ROOT, '.tmp')
STATE = os.path.join(TMP, 'capture-session.json')
LOG = os.path.join(TMP, 'vice-stdout.log')
# Continuous session audio. VICE 3.10's `dump` sound device plays NOTHING
# (its write() is a no-op — verified against src/arch/shared/sounddrv/
# sounddump.c in the 3.10 release tarball; its -soundarg file receives a TEXT
# log of SID register writes, NOT PCM samples, so it is pointed at /dev/null
# and never read). sound_flush() feeds the SAME sample buffer to the playback
# device and to the recording device, so `-soundrecdev wav` captures the real
# SID audio while dump keeps playback silent. No macOS audio settings are
# touched. The recorder must be configured at BOOT: starting it at runtime
# via resset resets sound_state_changed -> sound_close() -> sid_close(),
# destroying the running SID state (verified by the prior round). rec()
# slices [start_size, end_size) byte ranges out of this live WAV.
SESSION_WAV = os.path.join(TMP, 'session_audio.wav')
HOST, PORT = '127.0.0.1', 6510
X64SC = '/opt/homebrew/bin/x64sc'
PALETTE = os.path.join(ROOT, 'tools', 'pepto-pal.vpl')
PROMPT = re.compile(rb'\([A-Z]:\$[0-9a-fA-F]{4}\)\s*$')
# Host key codes (macOS virtual key codes, same values System Events uses)
# for the VICE keyset joystick + special C64 keys, posted via CGEventPostToPid.
# 'runstop' = host Escape, which the default VICE symkeymap maps to the C64
# RUN/STOP key (row 7 col 7); the crack docs screen uses it to start the game.
KEYCODES = {'up': 126, 'down': 125, 'left': 123, 'right': 124,
            'space': 49, 'return': 36, 'fire': 3, 'runstop': 53,
            'tab': 48, 'f13': 105, 'f14': 107, 'y': 16, 'n': 45,
            # keyset A (now on port 2) alternatives: IJKL directions, G fire
            'up1': 34, 'down1': 40, 'left1': 38, 'right1': 37, 'fire1': 5}
# 'tab' (48) is the working RUN/STOP host key: GTK3 on macOS 26 swallows
# Escape before VICE's keymap sees it; joykeys.vkm maps Tab -> row 7 col 7.
# 'space' (49) = C64 keyboard space (crack intro/docs/wiztips).
# 'fire' (3 = host 'f') + arrows = joystick keyset B, which boot() assigns to
#   control PORT 1 — the port Wizball actually reads for movement/fire (see
#   boot()). Keyboard 'f' is undefined so fire cannot open wiztips.
#   Verified end-to-end: holding 'right' clears $DC01 bit3 and drifts the ball.


def log(msg):
    print(msg, flush=True)


# --------------------------------------------------------------------------
# monitor client

class Monitor:
    def __init__(self, timeout=20):
        deadline = time.time() + timeout
        while True:
            try:
                self.s = socket.create_connection((HOST, PORT), timeout=5)
                break
            except OSError:
                if time.time() > deadline:
                    raise
                time.sleep(0.3)
        self.paused = False  # best-effort tracking of monitor session state

    def _read(self, idle, total):
        self.s.settimeout(idle)
        out = b''
        start = time.time()
        while time.time() - start < total:
            try:
                b = self.s.recv(65536)
                if not b:
                    break
                out += b
            except socket.timeout:
                break
        return out

    def read_until_prompt(self, total=10.0):
        """Read until a monitor prompt ends the buffer (command finished, or
        the monitor trapped and printed its entry banner)."""
        self.s.settimeout(0.2)
        out = b''
        start = time.time()
        while time.time() - start < total:
            try:
                b = self.s.recv(65536)
                if not b:
                    break
                out += b
                if PROMPT.search(out):
                    # drain anything already in flight, then stop (short:
                    # measurement loops issue many commands per frame)
                    out += self._read(0.03, 0.1)
                    return out
            except socket.timeout:
                continue
        raise TimeoutError(f'no monitor prompt within {total}s; got {out[-400:]!r}')

    def cmd(self, line, total=10.0):
        """Send one command, return its reply (up to the next prompt).

        The first command on a fresh connection also triggers the trap into
        the monitor (vsync hook); if the display is blanked (disk load) the
        trap cannot fire and this raises TimeoutError — retry later.
        """
        self.s.sendall((line + '\n').encode())
        self.paused = True
        return self.read_until_prompt(total).decode(errors='replace')

    def resume(self, drain=True):
        """Leave the monitor; emulation continues. Safe to close afterwards.

        drain=False is REQUIRED before wait_trap(): the post-exit drain would
        otherwise consume the watchpoint/breakpoint trap banner (it arrives
        ~20ms after exit), leaving wait_trap() nothing to read and timing out.
        """
        self.s.sendall(b'exit\n')
        if drain:
            self._read(0.3, 1.0)
        self.paused = False

    def wait_trap(self, total=5.0):
        """After resume(), block until a breakpoint/watchpoint traps back into
        the monitor (entry banner + prompt)."""
        out = self.read_until_prompt(total)
        self.paused = True
        return out.decode(errors='replace')

    def close(self):
        if self.paused:
            try:
                self.resume()
            except OSError:
                pass
        self.s.close()


# --------------------------------------------------------------------------
# shared persistent monitor connection
#
# VICE 3.10's remote monitor wedges if a client socket closes while it still
# has output pending (it keeps writing to the dead socket and never accepts
# new connections — reproduced repeatedly with connect-per-command). A SINGLE
# persistent connection for the whole session avoids the disconnect/reconnect
# cycle entirely; the monitor only traps while a command is being processed,
# emulation runs freely between commands. All helpers share _MON.

_MON = None


def get_monitor():
    global _MON
    if _MON is None:
        _MON = Monitor()
    return _MON


def drop_monitor():
    global _MON
    if _MON is not None:
        try:
            _MON.s.close()
        except OSError:
            pass
        _MON = None


# --------------------------------------------------------------------------
# session management

def session_pid():
    try:
        st = json.load(open(STATE))
        pid = st.get('pid')
        if pid and subprocess.run(['ps', '-p', str(pid)],
                                  capture_output=True).returncode == 0:
            return pid
    except (OSError, ValueError):
        pass
    return None


def monitor_alive():
    try:
        s = socket.create_connection((HOST, PORT), timeout=1)
        s.close()
        return True
    except OSError:
        return False


# --------------------------------------------------------------------------
# silent playback + recording: VICE `dump` device + boot-time WAV recorder
#
# `-sounddev dump` plays NOTHING (write() is a no-op in VICE 3.10). The
# boot-time `-soundrecdev wav` recorder is fed the same sample buffer by
# sound_flush(), so real SID audio is captured while nothing is audible.
# No macOS audio settings are read or modified anywhere in this script (hard
# requirement: the user has a pro audio interface). Alternatives verified
# unusable on this build: no `null` device exists; `dummy` never yields
# buffer space (recorder never fed); `-soundvolume 0` zeroes the sample
# buffer itself (silent recordings); coreaudio->BlackHole records silence
# (no running audio clock). NOTE: dump's -soundarg file is a TEXT log of SID
# register writes in 3.10 (not raw PCM as in older VICE versions) — it is
# discarded to /dev/null and never used (music-byte extraction is forbidden).

def _ensure_app_wrapper():
    """Create a minimal .app bundle wrapping x64sc. Launching through `open`
    (LaunchServices) gives the process proper GUI registration; the wrapper
    script redirects VICE's stdout/stderr into LOG. Required on macOS 26:
    this GTK3 build's CVDisplayLink init fails and its AX/activation is dead,
    but events posted directly to the pid (see key()) still work."""
    app = os.path.join(TMP, 'VICECapture.app')
    exe = os.path.join(app, 'Contents', 'MacOS', 'VICECapture')
    plist = os.path.join(app, 'Contents', 'Info.plist')
    if os.path.exists(exe):
        return app
    os.makedirs(os.path.dirname(exe), exist_ok=True)
    with open(plist, 'w') as f:
        f.write('''<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>VICECapture</string>
  <key>CFBundleIdentifier</key><string>dev.wizball.vicecapture</string>
  <key>CFBundleName</key><string>VICECapture</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
''')
    with open(exe, 'w') as f:
        f.write(f'#!/bin/bash\nexec {X64SC} "$@" >> {LOG} 2>&1\n')
    os.chmod(exe, 0o755)
    return app


def boot():
    global _MON
    os.makedirs(REF, exist_ok=True)
    os.makedirs(TMP, exist_ok=True)
    if _MON is not None:
        return  # shared persistent connection already live
    # NOTE: monitor_alive() opens a probe connection. VICE's remote monitor
    # listens with a tiny backlog and only accepts when it has no active
    # client; probe connections left in the backlog make later probes time
    # out. Only probe when we have no shared connection of our own.
    if monitor_alive():
        log(f'session already running (pid {session_pid()})')
        return
    if os.path.exists(SESSION_WAV):
        os.unlink(SESSION_WAV)  # fresh continuous recording for this session
    before = set(subprocess.run(['pgrep', '-x', 'x64sc'], capture_output=True,
                                text=True).stdout.split())
    app = _ensure_app_wrapper()
    open(LOG, 'w').close()
    args = ['-autostart', os.path.join(ROOT, 'Wizball.d64'),
            '-autostart-warp',
            '-remotemonitor', '-remotemonitoraddress', f'{HOST}:{PORT}',
            # Wizball reads control PORT 1 ($DC01) for movement (verified:
            # port-1 right drifts the ball / scrolls the terrain; port-2 right
            # does nothing). joydev value 3 = Keyset 2 = keymap B (host arrows
            # + f, defined in joykeys.vkm); value 2 = Keyset 1 = keymap A
            # (IJKL + g). So put keyset B on port 1: arrows steer, f = fire.
            # (Verified against `x64sc -help`: joydev 0 none / 1 numpad /
            # 2 Keyset 1 / 3 Keyset 2; and joyport/joystick.c keysetnum =
            # joydev - JOYDEV_NUMPAD, IDX_A=1, IDX_B=2.)
            '-joydev1', '3', '-joydev2', '2',
            # -keymap 2 = "symbolic (user)": REQUIRED for -symkeymap to take
            # effect. -symkeymap only sets KeymapUserSymFile, which the
            # default index 0 (stock symbolic) ignores (verified: without
            # -keymap 2 the stock map stays active and joykeys.vkm is dead).
            '-keymap', '2',
            '-symkeymap', os.path.join(ROOT, 'tools', 'joykeys.vkm'),
            # Silent playback + real recording (see the note above): dump
            # plays nothing; the boot-time WAV recorder is fed the same
            # sample buffer. No macOS audio settings are touched. rec()
            # slices segments out of this live recording.
            '-sounddev', 'dump', '-soundarg', '/dev/null',
            '-soundrecdev', 'wav', '-soundrecarg', SESSION_WAV,
            '+confirmonexit', '+saveres',
            '-VICIIextpal', '-VICIIpalette', PALETTE,
            # Neutral video adjustments: VICE applies saturation/contrast to
            # external palettes too (video-color.c); 1000/1000 makes the
            # rendered pixels match the .vpl values exactly (verified).
            '-VICIIsaturation', '1000', '-VICIIcontrast', '1000',
            '-windowxpos', '100', '-windowypos', '100',
            '-windowwidth', '800', '-windowheight', '600']
    subprocess.run(['open', '-n', app, '--args'] + args, check=True,
                   capture_output=True)
    # discover the pid of the newly launched x64sc
    pid = None
    deadline = time.time() + 30
    while time.time() < deadline:
        now = set(subprocess.run(['pgrep', '-x', 'x64sc'], capture_output=True,
                                 text=True).stdout.split())
        new = now - before
        if new:
            pid = int(sorted(new)[0])
            break
        time.sleep(0.3)
    if pid is None:
        raise RuntimeError(f'x64sc did not start via {app}; see {LOG}')
    json.dump({'pid': pid, 'port': PORT}, open(STATE, 'w'))
    # Wait until the monitor answers. While the crack loads (display blanked)
    # PAL vsync is skipped and the remote monitor cannot trap; once the intro
    # is visible the first command gets through.
    deadline = time.time() + 120
    while time.time() < deadline:
        m = None
        try:
            m = Monitor(timeout=5)
            m.cmd('registers', total=8)
            m.resume()
            _MON = m  # keep this connection for the whole session
            log(f'launched x64sc pid {pid}; monitor live, autostart running '
                f'(sounddev=dump plays nothing; wav recorder -> {SESSION_WAV}; '
                f'macOS audio untouched)')
            return
        except (TimeoutError, OSError):
            # Close ONLY the failed LOCAL connection — _MON is still None
            # here (boot() short-circuits above when it is set), so
            # drop_monitor() would close nothing and leave `m` to be
            # GC-closed WITHOUT resume(): closing a paused monitor socket
            # wedges VICE (see module docstring). Monitor.close() resumes
            # first if paused — the same safe-close pattern used elsewhere.
            if m is not None:
                try:
                    m.close()
                except OSError:
                    pass
            time.sleep(1)
    raise RuntimeError('VICE monitor did not become live within 120s; '
                       f'see {LOG}')


def quit_session():
    pid = session_pid()
    try:
        if _MON is not None:
            _MON.s.sendall(b'quit\n')
            _MON._read(0.5, 2.0)
        elif monitor_alive():
            m = Monitor()
            try:
                m.s.sendall(b'quit\n')
                m._read(0.5, 2.0)
            finally:
                m.s.close()
    except OSError:
        pass
    drop_monitor()
    if pid:
        subprocess.run(['kill', str(pid)], capture_output=True)
    try:
        os.unlink(STATE)
    except OSError:
        pass
    log('session terminated (macOS audio settings were never modified)')


# --------------------------------------------------------------------------
# capture operations

def shot(name):
    boot()
    m = get_monitor()
    png = os.path.join(REF, name + '.png')
    bmp = os.path.join(REF, name + '.bmp')
    r1 = m.cmd(f'screenshot "{png}" 2')
    r2 = m.cmd(f'screenshot "{bmp}"')
    m.resume()
    for r in (r1, r2):
        if 'Error' in r or 'error' in r:
            log(r)
    for p in (png, bmp):
        if not os.path.exists(p):
            raise RuntimeError(f'screenshot missing: {p}')
    log(f'{png} ({os.path.getsize(png)} bytes), {bmp} ({os.path.getsize(bmp)} bytes)')


def _wav_params(src):
    """Read (channels, rate, sample_width, data_offset) from a live session
    WAV's header. VICE leaves the RIFF/data size fields as placeholders until
    close, so only fmt and the data chunk offset are trusted; sample counts
    are always derived from the actual file size."""
    with open(src, 'rb') as f:
        hdr = f.read(256)
    pos, ch, rate, width, doff = 12, None, None, None, None
    while pos + 8 <= len(hdr):
        cid = hdr[pos:pos+4]
        sz = struct.unpack('<I', hdr[pos+4:pos+8])[0]
        if cid == b'fmt ':
            fmt = struct.unpack('<HHIIHH', hdr[pos+8:pos+24])
            ch, rate, width = fmt[1], fmt[2], fmt[5] // 8
        elif cid == b'data':
            doff = pos + 8
            break
        pos += 8 + sz + (sz & 1)
    if doff is None or not rate:
        raise RuntimeError(f'cannot parse session recording header: {src}')
    return ch, rate, width, doff


def detect_audio_format(window=5.0):
    """Determine the session recording's sample rate + channel count.

    Reads the fmt chunk VICE wrote at boot, then VERIFIES it empirically:
    measures file growth over `window` wall seconds at normal emulation speed
    (call AFTER autostart-warp has ended) and checks bytes/second against
    rate * channels * width (within 5%; the recorder flushes in fragments, so
    growth can lag by up to one buffer). Result cached in STATE.
    """
    st = {}
    try:
        st = json.load(open(STATE))
    except (OSError, ValueError):
        pass
    if st.get('audio_rate') and st.get('audio_channels'):
        return st['audio_rate'], st['audio_channels']
    ch, rate, width, doff = _wav_params(SESSION_WAV)
    s0 = os.path.getsize(SESSION_WAV)
    t0 = time.time()
    time.sleep(window)
    s1 = os.path.getsize(SESSION_WAV)
    dt = time.time() - t0
    bps = (s1 - s0) / dt
    expect = rate * ch * width
    err = abs(bps - expect) / expect
    if err > 0.05:
        raise RuntimeError(f'session WAV growth {bps:.0f} B/s disagrees with '
                           f'fmt {rate} Hz x{ch} x{width*8}-bit ({expect} B/s, '
                           f'err {err:.1%}); is emulation at normal speed?')
    log(f'audio format: fmt={rate} Hz, {ch} ch, {width*8}-bit; measured '
        f'{bps:.0f} B/s vs expected {expect} B/s (err {err:.2%}) — verified')
    st['audio_rate'], st['audio_channels'] = rate, ch
    st['audio_bps_measured'] = round(bps, 1)
    json.dump(st, open(STATE, 'w'))
    return rate, ch


def rec(name, seconds):
    # The session records continuously from boot (SESSION_WAV; a runtime
    # recorder start would reset the SID). "Record N seconds" = note the
    # current file size (start offset), let the current screen play for N
    # wall seconds, note the new size (end offset), slice [start, end) and
    # wrap it in a fresh WAV header. At normal speed wall time == emulated
    # time (verified ~0.99x via the monitor cycle counter).
    boot()
    rate, ch = detect_audio_format()
    _, _, width, doff = _wav_params(SESSION_WAV)
    wav = os.path.join(REF, name + '.wav')
    if os.path.exists(wav):
        os.unlink(wav)
    start = os.path.getsize(SESSION_WAV)
    log(f'recording {seconds}s of the current screen -> {wav} '
        f'(session offset {start})')
    time.sleep(seconds)
    end = os.path.getsize(SESSION_WAV)
    block = ch * width
    start = max(doff, start - (start - doff) % block)
    end -= (end - doff) % block
    with open(SESSION_WAV, 'rb') as f:
        f.seek(start)
        seg = f.read(end - start)
    with wave.open(wav, 'wb') as w:
        w.setnchannels(ch)
        w.setsampwidth(width)
        w.setframerate(rate)
        w.writeframes(seg)
    dur = len(seg) / block / rate
    log(f'{wav} ({os.path.getsize(wav)} bytes, {dur:.2f}s @ {rate} Hz '
        f'{"stereo" if ch == 2 else "mono"}, session [{start},{end}))')


def mon(cmds):
    boot()
    m = get_monitor()
    for c in cmds:
        r = m.cmd(c)
        log(f'>>> {c}\n{r}')
    m.resume()


def wait_display(total=180):
    """Block until the monitor can trap (display unblanked after a disk load).

    Uses ONE persistent connection and a patient timeout: while the crack
    blanks the display (DEN=0) PAL vsync is skipped and the first command
    cannot trap. Repeated connect/close polling is unsafe — VICE keeps the
    dead socket bound and flaps on broken pipe. Keep the socket open; the
    queued command is processed the moment vsync resumes.
    """
    boot()
    m = get_monitor()
    m.cmd('registers', total=total)
    log('display live; monitor trapped')
    m.resume()


def parse_regs(reply):
    """Extract (lin, cyc, stopwatch) from a `registers` reply. VICE 3.10
    format (verified):
        ADDR A  X  Y  SP 00 01 NV-BDIZC LIN CYC  STOPWATCH
      .;ee70 8e a3 00 f5 2f 37 10100101 000 000   22211280
    STOPWATCH is the absolute CPU cycle counter — the exact frame clock.
    PAL: 19656 cycles/frame (63x312, confirmed by the VIC-II init log)."""
    lines = [l for l in reply.splitlines() if l.strip()]
    for i, l in enumerate(lines):
        if 'STOPWATCH' in l and 'LIN' in l and i + 1 < len(lines):
            toks = lines[i+1].split()
            return int(toks[-3]), int(toks[-2]), int(toks[-1])
    raise RuntimeError(f'cannot parse registers reply: {reply!r}')


def _set_watch(m, addr, kind='store'):
    r = m.cmd(f'watch {kind} {addr}')
    wp = re.search(r'WATCH:\s*(\d+)', r)
    if not wp:
        raise RuntimeError(f'could not set watchpoint on {addr}: {r}')
    return wp.group(1)


STOP_FILE = os.path.join(TMP, 'capture-stop')


def _stop_requested():
    """Graceful stop for watchpoint loops: `touch .tmp/capture-stop` breaks
    the loop at the next trapped iteration so the watchpoint is deleted
    cleanly. The file is UNLINKED when honored, so a leftover stop file
    cannot break the NEXT run at its first trap. NEVER SIGINT a running
    loop — a watchpoint trapping with no connected client wedges VICE's
    remote monitor (verified)."""
    if not os.path.exists(STOP_FILE):
        return False
    try:
        os.unlink(STOP_FILE)
    except OSError:
        pass
    return True


def wlog(name, addr, hits, hold=None):
    """Log `hits` store-watchpoint hits on `addr`, each with the stored value
    and an exact cycle stamp (registers LIN/CYC/STOPWATCH) taken while trapped.

    This is the core physics-measurement tool: e.g. watch the ball sprite's
    Y register ($D001 etc.) — the game writes it once per frame, so each hit
    is one frame, and STOPWATCH deltas give exact cycle counts between
    events (bounce period = cycles between successive ground contacts /
    19656). Reading VIC position registers + cycle counters is permitted
    timing/position measurement (ruling R11); no bitmap data is touched.

    The watchpoint MUST be deleted before the connection closes: a watchpoint
    that traps with no client connected wedges VICE's remote monitor.
    """
    boot()
    if hold:
        key('down', hold)
    m = get_monitor()
    entries = []
    wp = None
    try:
        # patient pre-check: the monitor can only trap while the display is
        # unblanked; a level transition may blank it briefly.
        m.cmd('registers', total=60)
        wp = _set_watch(m, addr)
        for i in range(hits):
            m.resume(drain=False)
            banner = m.wait_trap(total=10.0)
            if _stop_requested():
                log('stop requested; breaking watchpoint loop')
                break
            regs = m.cmd('registers')
            lin, cyc, sw = parse_regs(regs)
            val = m.cmd(f'm {addr} {addr}')
            mv = re.search(r'C:[0-9a-fA-F]{4}\s+([0-9a-fA-F]{2})', val)
            entries.append({'hit': i, 'value': int(mv.group(1), 16) if mv else None,
                            'lin': lin, 'cyc': cyc, 'stopwatch': sw,
                            'banner': banner.strip()})
            if i % 50 == 0:
                log(f'hit {i}/{hits} (stopwatch {sw})')
        m.resume()
    finally:
        if wp:
            try:
                m.cmd(f'delete {wp}')
                m.resume()
            except (TimeoutError, OSError):
                pass
        if hold:
            key('up', hold)
    meta = os.path.join(REF, name + '.json')
    json.dump(entries, open(meta, 'w'), indent=1)
    log(f'{len(entries)} watchpoint hits on {addr} (requested {hits}) -> {meta}')


def frames(name, n, hold=None, trigger='$d012', frame_line=2):
    """Capture n consecutive frames, exactly one frame apart.

    The game's raster IRQ reprograms $D012 14x per frame (14 splits, verified
    by the prior round), so a raw $D012 store watchpoint traps 14x/frame.
    This filters: only traps whose newly stored value == frame_line (the
    first split of each frame, line 2) produce a screenshot; the rest are
    resumed immediately. The KERNAL jiffy clock is NOT usable (Wizball
    disables the KERNAL IRQ). Each captured frame logs its STOPWATCH cycle
    stamp so frame deltas can be verified exactly (19656 cycles/frame PAL).

    The watchpoint is deleted before the loop returns (a watchpoint trapping
    with no client connected wedges the remote monitor).
    """
    boot()
    if hold:
        key('down', hold)
    m = get_monitor()
    entries = []
    wp = None
    try:
        # patient pre-check (see wlog): the display may be blanked briefly
        # during a level transition; the monitor cannot trap until it is back.
        m.cmd('registers', total=60)
        wp = _set_watch(m, trigger)
        i = 0
        while i < n:
            m.resume(drain=False)
            m.wait_trap(total=10.0)
            if _stop_requested():
                log('stop requested; breaking frame loop')
                break
            j = m.cmd(f'm {trigger} {trigger}')
            mv = re.search(r'C:[0-9a-fA-F]{4}\s+([0-9a-fA-F]{2})', j)
            if not mv or int(mv.group(1), 16) != frame_line:
                continue  # mid-frame raster split, not a frame boundary
            regs = m.cmd('registers')
            lin, cyc, sw = parse_regs(regs)
            scr = m.cmd('m $d011 $d016')
            bmp = os.path.join(REF, f'{name}_{i:03d}.bmp')
            m.cmd(f'screenshot "{bmp}"')
            entries.append({'frame': i, 'bmp': os.path.basename(bmp),
                            'lin': lin, 'cyc': cyc, 'stopwatch': sw,
                            'scroll_regs': scr.strip()})
            if i % 25 == 0:
                log(f'frame {i}/{n} (stopwatch {sw})')
            i += 1
        m.resume()
    finally:
        if wp:
            try:
                m.cmd(f'delete {wp}')
                m.resume()
            except (TimeoutError, OSError):
                pass
        if hold:
            key('up', hold)
    meta = os.path.join(REF, name + '.json')
    json.dump(entries, open(meta, 'w'), indent=1)
    log(f'{len(entries)} frames (requested {n}) -> {REF}/{name}_NNN.bmp, '
        f'log {meta}')


# --------------------------------------------------------------------------
# host key injection: CoreGraphics via ctypes (stdlib only, no pyobjc)

_CG = None


def _coregraphics():
    """Load the CoreGraphics C API through ctypes and bind the three
    functions key() needs, with explicit signatures.

    ApplicationServices is the umbrella framework that re-exports
    CoreGraphics (CGEvent*) and CoreFoundation (CFRelease), so one
    LoadLibrary covers all three symbols.

      CGEventRef CGEventCreateKeyboardEvent(CGEventSourceRef source,
                                            CGKeyCode virtualKey,
                                            bool keyDown)
      void CGEventPostToPid(pid_t pid, CGEventRef event)
      void CFRelease(CFTypeRef cf)

    CGEventRef/CGEventSourceRef/CFTypeRef are opaque pointers (c_void_p);
    CGKeyCode is UInt16 (c_uint16); pid_t is int32 (c_int32); keyDown is a
    C bool (c_bool). A NULL source makes CGEventCreateKeyboardEvent create
    its own event source. CGEventPostToPid does NOT consume the event's
    reference, so the caller must CFRelease it afterwards.
    """
    global _CG
    if _CG is None:
        lib = ctypes.cdll.LoadLibrary(
            '/System/Library/Frameworks/ApplicationServices.framework/'
            'ApplicationServices')
        lib.CGEventCreateKeyboardEvent.argtypes = [
            ctypes.c_void_p,   # CGEventSourceRef (NULL = new source)
            ctypes.c_uint16,   # CGKeyCode virtualKey
            ctypes.c_bool]     # bool keyDown
        lib.CGEventCreateKeyboardEvent.restype = ctypes.c_void_p  # CGEventRef
        lib.CGEventPostToPid.argtypes = [ctypes.c_int32,   # pid_t
                                         ctypes.c_void_p]  # CGEventRef
        lib.CGEventPostToPid.restype = None
        lib.CFRelease.argtypes = [ctypes.c_void_p]  # CFTypeRef
        lib.CFRelease.restype = None
        _CG = lib
    return _CG


def key(action, keyname):
    """Press/release a host key in the VICE process (drives the keyset
    joystick + C64 keyboard via tools/joykeys.vkm).

    Uses CoreGraphics CGEventPostToPid via ctypes (stdlib only) — events are
    delivered straight to the emulator process WITHOUT window focus or
    activation. This is required on macOS 26: this GTK3 build's CVDisplayLink
    init fails, its Accessibility tree is empty and it cannot be activated
    (System Events `set frontmost` and NSRunningApplication.activate both
    no-op; clicks and focus-based key injection land in whatever app IS
    frontmost). Posting to the pid bypasses all of that — verified
    end-to-end with the Cmd+W warp hotkey and with SPACE skipping the crack
    intro. Requires Accessibility trust for the calling process.
    """
    if keyname not in KEYCODES:
        raise SystemExit(f'unknown key {keyname!r}; use {sorted(KEYCODES)}')
    pid = session_pid()
    if not pid:
        raise RuntimeError('no live session; run boot first')
    cg = _coregraphics()
    code = KEYCODES[keyname]
    ev = cg.CGEventCreateKeyboardEvent(None, code, action == 'down')
    if not ev:
        raise RuntimeError(f'CGEventCreateKeyboardEvent returned NULL '
                           f'for {keyname!r} (code {code})')
    try:
        cg.CGEventPostToPid(pid, ev)
    finally:
        cg.CFRelease(ev)
    log(f'key {action}: {keyname}')


# --------------------------------------------------------------------------
# pixel analysis (BMP decoder handles VICE's 4-bit C64 screenshots; PNG
# decoder adapted from Task 1's .tmp/verify_pixels.py)

def decode_bmp(path):
    data = open(path, 'rb').read()
    assert data[:2] == b'BM', 'not a BMP'
    off = struct.unpack('<I', data[10:14])[0]
    hsz = struct.unpack('<I', data[14:18])[0]
    w, h = struct.unpack('<ii', data[18:26])
    depth = struct.unpack('<H', data[28:30])[0]
    clrused = struct.unpack('<I', data[46:50])[0]
    pal = []
    if depth in (4, 8):
        n = clrused or (1 << depth)
        start = 14 + hsz
        for i in range(n):
            b, g, r, _ = data[start+i*4:start+i*4+4]
            pal.append((r, g, b))
    topdown = h < 0
    h = abs(h)
    out = bytearray(w * h * 3)
    if depth == 4:
        stride = (w // 2 + 3) & ~3
        for y in range(h):
            sy = y if topdown else h - 1 - y
            row = data[off + sy*stride: off + sy*stride + stride]
            for x in range(w):
                byte = row[x // 2]
                idx = (byte >> 4) if x % 2 == 0 else (byte & 15)
                r, g, b = pal[idx]
                o = (y*w + x) * 3
                out[o:o+3] = bytes((r, g, b))
        return w, h, 3, out
    bpp = depth // 8
    stride = (w * bpp + 3) & ~3
    for y in range(h):
        sy = y if topdown else h - 1 - y
        row = data[off + sy*stride: off + sy*stride + w*bpp]
        for x in range(w):
            b, g, r = row[x*3:x*3+3]
            o = (y*w + x) * 3
            out[o:o+3] = bytes((r, g, b))
    return w, h, 3, out


def decode_png(path):
    data = open(path, 'rb').read()
    assert data[:8] == b'\x89PNG\r\n\x1a\n', 'not a PNG'
    pos, idat, w, h, depth, ctype, interlace = 8, b'', 0, 0, 0, 0, 0
    while pos < len(data):
        ln, typ = struct.unpack('>I4s', data[pos:pos+8])
        chunk = data[pos+8:pos+8+ln]
        if typ == b'IHDR':
            w, h, depth, ctype, _, _, interlace = struct.unpack('>IIBBBBB', chunk)
        elif typ == b'IDAT':
            idat += chunk
        elif typ == b'IEND':
            break
        pos += 12 + ln
    assert depth == 8 and interlace == 0 and ctype in (2, 6), \
        f'unsupported PNG {depth=} {ctype=} {interlace=}'
    bpp = 3 if ctype == 2 else 4
    raw = zlib.decompress(idat)
    stride = w * bpp
    out = bytearray(h * stride)
    prev = bytearray(stride)
    p = 0
    for y in range(h):
        f = raw[p]; p += 1
        line = bytearray(raw[p:p+stride]); p += stride
        if f == 1:
            for i in range(bpp, stride):
                line[i] = (line[i] + line[i-bpp]) & 255
        elif f == 2:
            for i in range(stride):
                line[i] = (line[i] + prev[i]) & 255
        elif f == 3:
            for i in range(stride):
                a = line[i-bpp] if i >= bpp else 0
                line[i] = (line[i] + ((a + prev[i]) >> 1)) & 255
        elif f == 4:
            for i in range(stride):
                a = line[i-bpp] if i >= bpp else 0
                b = prev[i]
                c = prev[i-bpp] if i >= bpp else 0
                pa, pb, pc = abs(b-c), abs(a-c), abs(a+b-2*c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                line[i] = (line[i] + pr) & 255
        out[y*stride:(y+1)*stride] = line
        prev = line
    if bpp == 4:
        rgb = bytearray(w*h*3)
        for i in range(w*h):
            rgb[i*3:i*3+3] = out[i*4:i*4+3]
        out = rgb
    return w, h, 3, out


def decode(path):
    return decode_bmp(path) if path.lower().endswith('.bmp') else decode_png(path)


def px(img, x, y):
    w, h, bpp, buf = img
    o = (y*w + x) * bpp
    return tuple(buf[o:o+3])


def bmp_palette(path):
    data = open(path, 'rb').read()
    hsz = struct.unpack('<I', data[14:18])[0]
    depth = struct.unpack('<H', data[28:30])[0]
    clrused = struct.unpack('<I', data[46:50])[0]
    n = clrused or (1 << depth)
    start = 14 + hsz
    return [tuple(reversed(data[start+i*4:start+i*4+3])) for i in range(n)]


def cmd_ascii(path, cols=96, rows=40):
    img = decode(path)
    w, h, bpp, buf = img
    chars = ' .:-=+*#%@'
    log(f'{path}: {w}x{h}')
    for ry in range(rows):
        line = []
        for rx in range(cols):
            x0, x1 = rx*w//cols, (rx+1)*w//cols
            y0, y1 = ry*h//rows, (ry+1)*h//rows
            r = g = b = n = 0
            for y in range(y0, y1):
                for x in range(x0, x1):
                    o = (y*w+x)*bpp
                    r += buf[o]; g += buf[o+1]; b += buf[o+2]; n += 1
            lum = (0.299*r + 0.587*g + 0.114*b) / n / 255
            line.append(chars[min(len(chars)-1, int(lum*len(chars)))])
        log(''.join(line))


def cmd_hist(path):
    img = decode(path)
    w, h, bpp, buf = img
    c = Counter()
    for i in range(0, w*h*bpp, bpp):
        c[tuple(buf[i:i+3])] += 1
    log(f'{path}: {w}x{h}')
    for col, n in c.most_common(32):
        log(f'  #{col[0]:02x}{col[1]:02x}{col[2]:02x}  {n:8d}  {100*n/(w*h):5.1f}%')


def cmd_pal(path):
    log(f'{path}: BMP palette (VICE rendered colors, C64 index order)')
    for i, c in enumerate(bmp_palette(path)):
        log(f'  {i:2d}  #{c[0]:02x}{c[1]:02x}{c[2]:02x}  ({c[0]:3d},{c[1]:3d},{c[2]:3d})')


def status():
    pid = session_pid()
    if _MON is not None:
        log(f'pid={pid} (shared monitor connection)')
        log(_MON.cmd('screen'))
        _MON.resume()
        return
    log(f'pid={pid} monitor_alive={monitor_alive()}')
    if monitor_alive():
        m = get_monitor()
        log(m.cmd('screen'))
        m.resume()


def main():
    if len(sys.argv) < 2:
        log(__doc__)
        sys.exit(2)
    cmd = sys.argv[1]
    if cmd == 'boot':
        boot()
    elif cmd == 'status':
        status()
    elif cmd == 'shot':
        shot(sys.argv[2])
    elif cmd == 'rec':
        rec(sys.argv[2], float(sys.argv[3]))
    elif cmd == 'mon':
        mon(sys.argv[2:])
    elif cmd == 'wait':
        wait_display(float(sys.argv[2]) if len(sys.argv) > 2 else 180)
    elif cmd == 'frames':
        hold = None
        args = sys.argv[2:]
        if '--hold' in args:
            i = args.index('--hold')
            hold = args[i+1]
            args = args[:i] + args[i+2:]
        frames(args[0], int(args[1]), hold)
    elif cmd == 'wlog':
        hold = None
        args = sys.argv[2:]
        if '--hold' in args:
            i = args.index('--hold')
            hold = args[i+1]
            args = args[:i] + args[i+2:]
        wlog(args[0], args[1], int(args[2]), hold)
    elif cmd == 'key':
        key(sys.argv[2], sys.argv[3])
    elif cmd == 'quit':
        quit_session()
    elif cmd == 'ascii':
        cmd_ascii(sys.argv[2],
                  int(sys.argv[3]) if len(sys.argv) > 3 else 96,
                  int(sys.argv[4]) if len(sys.argv) > 4 else 40)
    elif cmd == 'hist':
        cmd_hist(sys.argv[2])
    elif cmd == 'pal':
        cmd_pal(sys.argv[2])
    else:
        log(f'unknown command {cmd!r}')
        log(__doc__)
        sys.exit(2)


if __name__ == '__main__':
    main()