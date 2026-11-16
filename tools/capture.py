#!/usr/bin/env python3
"""VICE reference capture pipeline for the Wizball remake (stdlib only).

Manages a persistent x64sc session and drives it through VICE's text remote
monitor (TCP 127.0.0.1:6510). All reference art/audio is captured from the
running emulator — nothing is extracted from the disk image.

Subcommands:
  boot                 ensure the emulator session is running (idempotent)
  status               show session state + current screen text
  shot <name>          screenshot -> reference/<name>.png (+ .bmp for analysis)
  rec <name> <seconds> record audio -> reference/<name>.wav (runtime start/stop)
  mon <cmd> [...]      send monitor command(s), print replies, resume emulation
  wait [seconds]       block until the monitor can trap (display unblanked
                       after a crack disk load); single patient connection
  frames <name> <n>    capture n consecutive frames (1-frame steps via a jiffy
                       clock watchpoint) -> reference/<name>_NNN.bmp + .json log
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
# Continuous session recording. VICE 3.10 can only open the WAV recorder at
# boot: starting it at runtime via `resset "SoundRecordDeviceName"` sets
# sound_state_changed, and sound_flush() then calls sound_close() -> sid_close(),
# which DESTROYS the running SID state — the game's music stops and the
# recording captures silence (verified). Configuring -soundrecdev at boot opens
# the recorder during the initial sound_open() with no SID reset, so music is
# captured correctly. rec() therefore slices segments out of this live file.
SESSION_WAV = os.path.join(TMP, 'session_audio.wav')
HOST, PORT = '127.0.0.1', 6510
X64SC = '/opt/homebrew/bin/x64sc'
PALETTE = os.path.join(ROOT, 'tools', 'pepto-pal.vpl')
PROMPT = re.compile(rb'\([A-Z]:\$[0-9a-fA-F]{4}\)\s*$')
# Host key codes (macOS) for the VICE keyset joystick + special C64 keys.
# 'runstop' = host Escape, which the default VICE symkeymap maps to the C64
# RUN/STOP key (row 7 col 7); the crack docs screen uses it to start the game.
KEYCODES = {'up': 126, 'down': 125, 'left': 123, 'right': 124,
            'space': 49, 'return': 36, 'fire': 3, 'runstop': 53,
            'y': 16, 'n': 45}
# 'space' (49) = C64 keyboard space (crack intro/docs/wiztips).
# 'fire' (3 = host 'f') = joystick keyset-2 fire only (player menu/gameplay);
#   see tools/joykeys.vkm — keyboard 'f' is undefined so fire cannot open wiztips.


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
                    # drain anything already in flight, then stop
                    out += self._read(0.15, 0.5)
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
# silent playback: macOS system-output mute management
#
# VICE 3.10 cannot both play silently AND record WAVs on this machine:
#  * "-sounddev null"  — no such device (coreaudio/dummy/dump); unknown name
#                        makes sound_open() fail entirely.
#  * "-sounddev dummy" — bufferspace() never yields space, so sound_flush()
#                        never calls recdev->write(): 0-byte WAVs.
#  * "-soundvolume 0"  — sound_run_sound() memsets the sample buffer to zero
#                        when amp==0, so recordings are silent too.
#  * coreaudio -> BlackHole virtual device — plays silently, but the recorder
#                        captures pure silence (verified: PEAK=0 even while
#                        the crack intro music plays; the real device records
#                        it fine). BlackHole provides no running audio clock,
#                        so the cycle-based SID output is never generated.
# Working solution: coreaudio -> a REAL, software-mutable output device with
# the macOS SYSTEM output muted. The mute is applied after VICE's sample
# buffer, so it silences the speakers without touching the recorded audio.
# The user's default device (PreSonus Studio 1824c) is a pro interface that
# exposes NO software volume/mute ("get volume settings" -> missing value), so
# boot() first switches the default output to the built-in "MacBook Pro
# Speakers" (software-mutable), then mutes. quit_session() restores both the
# prior default device and the prior mute state.
# Side effect: for the session, other apps' audio is redirected to the MacBook
# speakers AND muted; both are restored on quit.

AUDIOROUTE = os.path.join(ROOT, 'tools', 'audioroute.swift')
SILENT_DEVICE = 'MacBook Pro Speakers'  # real + software-mutable output


def _output_muted():
    r = subprocess.run(['osascript', '-e',
                        'output muted of (get volume settings)'],
                       capture_output=True, text=True)
    return r.stdout.strip() == 'true'


def _set_output_muted(muted):
    subprocess.run(['osascript', '-e',
                    'set volume output muted ' + ('true' if muted else 'false')],
                   capture_output=True, text=True)


def _default_output():
    r = subprocess.run(['swift', AUDIOROUTE, 'get'],
                       capture_output=True, text=True)
    return r.stdout.strip()


def _set_default_output(name):
    r = subprocess.run(['swift', AUDIOROUTE, 'set', name],
                       capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(f'audio route failed: {r.stderr.strip()}')


def boot():
    os.makedirs(REF, exist_ok=True)
    os.makedirs(TMP, exist_ok=True)
    if monitor_alive():
        log(f'session already running (pid {session_pid()})')
        return
    prev_muted = _output_muted()
    prev_device = _default_output()
    # Route to a software-mutable real device, then mute it (silence without
    # touching VICE's recorded sample buffer).
    if prev_device != SILENT_DEVICE:
        _set_default_output(SILENT_DEVICE)
    _set_output_muted(True)
    if os.path.exists(SESSION_WAV):
        os.unlink(SESSION_WAV)  # fresh continuous recording for this session
    cmd = [X64SC,
           '-autostart', os.path.join(ROOT, 'Wizball.d64'),
           '-autostart-warp',
           '-remotemonitor', '-remotemonitoraddress', f'{HOST}:{PORT}',
           '-joydev1', '2', '-joydev2', '3',
           '-symkeymap', os.path.join(ROOT, 'tools', 'joykeys.vkm'),
           # Real coreaudio playback to the default output device so the WAV
           # recorder gets real samples; audibility is killed by the system
           # output mute set above (see the mute-management note). No
           # -soundarg: use the default device (a virtual device such as
           # BlackHole records silence).
           '-sounddev', 'coreaudio',
           # Record the whole session from boot (see SESSION_WAV note: runtime
           # recorder start resets the SID). rec() slices segments from it.
           '-soundrecdev', 'wav', '-soundrecarg', SESSION_WAV,
           '+confirmonexit', '+saveres',
           '-VICIIextpal', '-VICIIpalette', PALETTE,
           # Neutral video adjustments: VICE applies saturation/contrast to
           # external palettes too (video-color.c); 1000/1000 makes the
           # rendered pixels match the .vpl values exactly (verified).
           '-VICIIsaturation', '1000', '-VICIIcontrast', '1000',
           '-windowwidth', '800', '-windowheight', '600']
    with open(LOG, 'w') as f:
        p = subprocess.Popen(cmd, cwd=ROOT, stdout=f, stderr=subprocess.STDOUT,
                             start_new_session=True)
    json.dump({'pid': p.pid, 'port': PORT, 'prev_muted': prev_muted,
               'prev_device': prev_device}, open(STATE, 'w'))
    # Wait until the monitor answers. While the crack loads (display blanked)
    # PAL vsync is skipped and the remote monitor cannot trap; once the intro
    # is visible the first command gets through.
    deadline = time.time() + 120
    while time.time() < deadline:
        try:
            m = Monitor(timeout=5)
            try:
                m.cmd('registers', total=8)
                m.resume()
                log(f'launched x64sc pid {p.pid}; monitor live, autostart running '
                    f'(output={SILENT_DEVICE} muted; prev={prev_device!r} '
                    f'muted={prev_muted})')
                return
            finally:
                m.close()
        except (TimeoutError, OSError):
            time.sleep(1)
    # boot failed: restore audio so we don't leave the system muted/rerouted
    _set_output_muted(prev_muted)
    if prev_device and prev_device != SILENT_DEVICE:
        _set_default_output(prev_device)
    raise RuntimeError('VICE monitor did not become live within 120s; '
                       f'see {LOG}')


def quit_session():
    pid = session_pid()
    prev_muted = None
    prev_device = None
    try:
        st = json.load(open(STATE))
        prev_muted = st.get('prev_muted')
        prev_device = st.get('prev_device')
    except (OSError, ValueError):
        pass
    if monitor_alive():
        m = Monitor()
        try:
            m.s.sendall(b'quit\n')
            m._read(0.5, 2.0)
        finally:
            m.s.close()
    if pid:
        subprocess.run(['kill', str(pid)], capture_output=True)
    try:
        os.unlink(STATE)
    except OSError:
        pass
    # Restore the user's audio: prior mute state, then prior default device.
    if prev_muted is not None:
        _set_output_muted(prev_muted)
    if prev_device and prev_device != SILENT_DEVICE:
        _set_default_output(prev_device)
    log(f'session terminated; audio restored (device={prev_device!r} '
        f'muted={prev_muted})')


# --------------------------------------------------------------------------
# capture operations

def shot(name):
    boot()
    m = Monitor()
    try:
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
    finally:
        m.close()


def _slice_wav_tail(src, dst, seconds):
    """Copy the last `seconds` of audio from the live session recording.

    The session WAV is still being appended (its RIFF/data size fields are
    placeholders until VICE closes it), so the sample count is derived from the
    actual file size, not the header. Only the fmt params and data offset are
    read from the header; the tail is read via seek.
    """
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
        block = ch * width
        size = os.fstat(f.fileno()).st_size
        total = (size - doff) // block
        start = max(0, total - int(seconds * rate))
        f.seek(doff + start * block)
        seg = f.read((total - start) * block)
    with wave.open(dst, 'wb') as w:
        w.setnchannels(ch)
        w.setsampwidth(width)
        w.setframerate(rate)
        w.writeframes(seg)


def rec(name, seconds):
    # The session records continuously from boot (SESSION_WAV); a runtime
    # recorder start would reset the SID and silence the music. So "record N
    # seconds" = let the current screen play for N seconds, then slice the last
    # N seconds out of the live session recording.
    boot()
    wav = os.path.join(REF, name + '.wav')
    if os.path.exists(wav):
        os.unlink(wav)
    log(f'recording {seconds}s of the current screen -> {wav}')
    time.sleep(seconds)
    _slice_wav_tail(SESSION_WAV, wav, seconds)
    if not os.path.exists(wav):
        raise RuntimeError(f'recording missing: {wav}')
    log(f'{wav} ({os.path.getsize(wav)} bytes)')


def mon(cmds):
    boot()
    m = Monitor()
    try:
        for c in cmds:
            r = m.cmd(c)
            log(f'>>> {c}\n{r}')
        m.resume()
    finally:
        m.close()


def wait_display(total=180):
    """Block until the monitor can trap (display unblanked after a disk load).

    Uses ONE persistent connection and a patient timeout: while the crack
    blanks the display (DEN=0) PAL vsync is skipped and the first command
    cannot trap. Repeated connect/close polling is unsafe — VICE keeps the
    dead socket bound and flaps on broken pipe. Keep the socket open; the
    queued command is processed the moment vsync resumes.
    """
    boot()
    m = Monitor()
    try:
        m.cmd('registers', total=total)
        log('display live; monitor trapped')
        m.resume()
    finally:
        m.close()


def frames(name, n, hold=None, trigger='$d012'):
    """Capture n consecutive frames, exactly one frame apart.

    A store watchpoint on a location written once per PAL frame traps the
    monitor after each frame; the screenshot taken while trapped shows the
    frame just completed. NOTE: the KERNAL jiffy clock ($A0-$A2) is NOT usable
    here — Wizball disables the KERNAL IRQ during gameplay, so the jiffy is
    frozen (verified). The default trigger is the VIC raster-line register
    $D012, which the game's raster IRQ reprograms once per frame. The trigger
    value and raster line are logged per frame for exact frame-delta checks.

    The watchpoint MUST be deleted before the connection closes: a watchpoint
    that traps while no client is connected wedges VICE's remote monitor (it
    never detects the closed socket and refuses new connections).
    """
    boot()
    if hold:
        key('down', hold)
    m = Monitor()
    entries = []
    wp = None
    try:
        r = m.cmd(f'watch store {trigger}')
        wp = re.search(r'WATCH:\s*(\d+)', r)
        if not wp:
            raise RuntimeError(f'could not set watchpoint on {trigger}: {r}')
        for i in range(n):
            m.resume(drain=False)
            m.wait_trap(total=5.0)
            bmp = os.path.join(REF, f'{name}_{i:03d}.bmp')
            m.cmd(f'screenshot "{bmp}"')
            j = m.cmd('m $d011 $d012')
            entries.append({'frame': i, 'bmp': os.path.basename(bmp),
                            'raster_reply': j.strip()})
            if i % 25 == 0:
                log(f'frame {i}/{n}')
        m.resume()
    finally:
        if wp:
            try:
                m.cmd(f'delete {wp.group(1)}')
                m.resume()
            except (TimeoutError, OSError):
                pass
        m.close()
        if hold:
            key('up', hold)
    meta = os.path.join(REF, name + '.json')
    json.dump(entries, open(meta, 'w'), indent=1)
    log(f'{n} frames -> {REF}/{name}_NNN.bmp, log {meta}')


def key(action, keyname):
    """Press/release a host key in the VICE window (drives the keyset
    joystick). Uses macOS System Events; requires Accessibility permission."""
    if keyname not in KEYCODES:
        raise SystemExit(f'unknown key {keyname!r}; use {sorted(KEYCODES)}')
    code = KEYCODES[keyname]
    # The focus change is asynchronous: firing the key in the same instant as
    # `set frontmost` lands it in whatever app was frontmost before (verified:
    # keys went to Chrome, not VICE). Settle focus first, then send the key.
    script = (
        'tell application "System Events"\n'
        '  set frontmost of process "x64sc" to true\n'
        '  delay 0.4\n'
        f'  key {action} (key code {code})\n'
        'end tell'
    )
    r = subprocess.run(['osascript', '-e', script], capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(f'osascript failed: {r.stderr.strip()}')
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
    log(f'pid={pid} monitor_alive={monitor_alive()}')
    if monitor_alive():
        m = Monitor()
        try:
            log(m.cmd('screen'))
            m.resume()
        finally:
            m.close()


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