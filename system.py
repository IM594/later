"""What differs between macOS, Linux and Windows. The rest of the command is the same everywhere and only speaks of paths with forward slashes."""
import contextlib, glob, os, re, shlex, shutil, subprocess, sys

IS_MAC, IS_WINDOWS = sys.platform == 'darwin', sys.platform == 'win32'


def slashed(path): return path.replace('\\', '/') if IS_WINDOWS else path
def real(path): return slashed(os.path.realpath(path))
def find(pattern, **options): return [slashed(path) for path in glob.glob(pattern, **options)]


HOME = slashed(os.path.expanduser('~'))
# Where apps keep what is theirs, and where this one does.
if IS_MAC: APPS = HOME + '/Library/Application Support'; ROOT = APPS + '/later'
elif IS_WINDOWS: APPS = slashed(os.environ.get('APPDATA') or HOME + '/AppData/Roaming'); ROOT = APPS + '/Later'
else: APPS = os.environ.get('XDG_CONFIG_HOME') or HOME + '/.config'; ROOT = (os.environ.get('XDG_DATA_HOME') or HOME + '/.local/share') + '/later'
# Never whatever Python the user happens to have first, and with one encoding everywhere.
PYTHON = ['/usr/bin/python3' if IS_MAC else sys.executable, '-I', '-X', 'utf8']
COMMAND = HOME + ('/.local/bin/later.cmd' if IS_WINDOWS else '/.local/bin/later')
PLACES = [HOME + '/.local/bin', *sorted(find(HOME + '/.nvm/versions/node/*/bin'), reverse=True), '/opt/homebrew/bin', '/usr/local/bin'] if not IS_WINDOWS else [HOME + '/.local/bin', APPS + '/npm']


# Waits for the lock, or raises BlockingIOError.
def lock(file, wait=True):
    if IS_WINDOWS:
        import msvcrt, time
        while True:
            try: file.seek(0); return msvcrt.locking(file.fileno(), msvcrt.LK_NBLCK, 1)
            except OSError:
                if not wait: raise BlockingIOError
                time.sleep(0.05)
    import fcntl
    fcntl.flock(file, fcntl.LOCK_EX | (0 if wait else fcntl.LOCK_NB))


# Goes on after this process has ended.
def leave_running(command):
    apart = {'creationflags': subprocess.DETACHED_PROCESS | subprocess.CREATE_NEW_PROCESS_GROUP} if IS_WINDOWS else {'start_new_session': True}
    subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, **apart)


def is_running(pid):
    if IS_WINDOWS:
        import ctypes
        handle = ctypes.windll.kernel32.OpenProcess(0x1000, False, pid)
        if not handle: return False
        code = ctypes.c_ulong(); ctypes.windll.kernel32.GetExitCodeProcess(handle, ctypes.byref(code)); ctypes.windll.kernel32.CloseHandle(handle)
        return code.value == 259
    try: os.kill(pid, 0)
    except OSError: return False
    return True


# How a program is started. What npm installs on Windows is a batch file, which would garble long texts; what it points to is run instead.
def program(name):
    path = shutil.which(name) or name
    if IS_WINDOWS and path.lower().endswith(('.cmd', '.bat')):
        with contextlib.suppress(OSError):
            found = re.findall(r'%dp0%\\([^"%]+?\.(?:js|cjs|mjs|exe))"', open(path, errors='ignore').read())
            if found: target = os.path.join(os.path.dirname(path), found[-1]); return [target] if target.endswith('.exe') else ['node', target]
    return [path]


# What the user's own shell sets. On Windows every program gets that anyway.
def shell_said():
    if IS_WINDOWS: return dict(os.environ)
    shell = os.environ.get('SHELL') or ('/bin/zsh' if IS_MAC else '/bin/bash')
    said = subprocess.run([shell, '-ilc', 'command env'], stdin=subprocess.DEVNULL, capture_output=True, text=True, errors='ignore', timeout=10).stdout
    return {name: value for name, _, value in (line.partition('=') for line in said.splitlines()) if value}


# Agents that run inside Linux on Windows keep their conversations there. Only what is running already is looked into.
def other_homes():
    if not IS_WINDOWS or not shutil.which('wsl'): return []
    with contextlib.suppress(OSError, subprocess.SubprocessError):
        names = subprocess.run(['wsl', '--list', '--running', '--quiet'], capture_output=True, timeout=5).stdout.decode('utf-16-le', 'ignore').split()
        return [home for name in names if not name.startswith('docker-') for home in find(f'//wsl.localhost/{name}/home/*') + [f'//wsl.localhost/{name}/root'] if os.access(home, os.R_OK)]
    return []


def check(command): return subprocess.run(['cmd', '/c', command] if IS_WINDOWS else ['/bin/bash', '-c', command], capture_output=True, timeout=40).returncode == 0


# Items can come from conversation text, so only web pages, system settings, apps and plain documents may be opened.
def openable(target):
    if re.match(r'https://[^\s]+$', target): return target
    if IS_MAC and re.match(r'x-apple\.systempreferences:[\w.?=-]+$', target) or IS_WINDOWS and re.match(r'ms-settings:[\w.?=-]+$', target): return target
    path = real(os.path.expanduser(target))
    if re.search(r'\.(md|txt|pdf|png|jpe?g|docx|pages)$', path) and os.path.isfile(path): return path
    if IS_MAC and re.match(r'(/System)?/Applications/|' + re.escape(HOME) + '/Applications/', path) and path.endswith('.app') and os.path.isdir(path): return path


def open_it(target):
    if IS_WINDOWS: return os.startfile(target)
    subprocess.run(['/usr/bin/open' if IS_MAC else 'xdg-open', target], check=True)


# A notification while the app is not there to show one; None where nothing can.
def banner(title, text, app):
    if IS_MAC and shutil.which('terminal-notifier'): return ['terminal-notifier', '-title', title, '-message', text, '-sound', 'Glass', '-group', 'later', '-execute', f'/usr/bin/open {shlex.quote(app)}']
    if IS_MAC: return ['/usr/bin/osascript', '-e', 'on run a', '-e', 'display notification (item 2 of a) with title (item 1 of a)', '-e', 'end run', title, text]
    return ['notify-send', '--app-name=Later', title, text] if shutil.which('notify-send') else None


# The command itself. The system refuses to run a script that came from the internet, but Python may read it; so the command is a small file that is written here.
def command_words(script):
    if IS_WINDOWS: return f'@echo off\nrem # Written by Later.\n"{PYTHON[0]}" -I -X utf8 "{script}" %*\n'
    return f'#!/bin/sh\n# Written by Later.\nexec {shlex.join(PYTHON)} {shlex.quote(script)} "$@"\n'


# A folder seen in two places. Windows only lets administrators make links, so there it is a copy.
def show_at(folder, at):
    if IS_WINDOWS: shutil.copytree(folder, at); open(at + '/.later', 'w').close()
    else: os.symlink(folder, at)
def is_shown_at(folder, at):
    if not IS_WINDOWS: return real(at) == folder
    with contextlib.suppress(OSError): return os.path.exists(at + '/.later') and open(at + '/SKILL.md').read() == open(folder + '/SKILL.md').read()
    return False
def take_away(at): shutil.rmtree(at) if os.path.isdir(at) and not os.path.islink(at) else os.remove(at)
