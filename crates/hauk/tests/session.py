"""In a session bus of its own (tests/shell.rs): a headless GNOME Shell with
hauk in it, snake, and app.py. Args: the directory hauk is in, snake, and a
directory of its own. EFNY_HAUK_PANIC makes one callback panic: then the
shell only has to live on."""
import json
import os
import re
import signal
import subprocess
import sys
import time

from gi.repository import Gio, GLib

LIB, SNAKE, DIR = sys.argv[1:4]
HERE = os.path.dirname(os.path.abspath(__file__))
PANIC = os.environ.get('EFNY_HAUK_PANIC')
bus = Gio.bus_get_sync(Gio.BusType.SESSION)
children = []


def start(name, *args, **more):
    p = subprocess.Popen(args, stderr=open(f'{DIR}/{name}.log', 'a'), stdout=more.pop('stdout', None) or open(f'{DIR}/{name}.out', 'a'), **more)
    children.append(p)
    return p


def js(code):
    done, value = bus.call_sync('org.gnome.Shell', '/org/gnome/Shell', 'org.gnome.Shell', 'Eval',
                                GLib.Variant('(s)', (code,)), None, 0, 5000, None).unpack()
    assert done, value
    return json.loads(value) if value else None


def until(what, f, seconds=10):
    end = time.time() + seconds
    while time.time() < end:
        try:
            if value := f():
                return value
        except GLib.Error:
            pass
        time.sleep(0.05)
    raise AssertionError(f'never: {what}')


def load():
    js(f"imports.gi.Gio.io_modules_scan_all_in_directory('{LIB}'); 1")


def window(title):
    """Its number for the shell."""
    ids = js(f"global.get_window_actors().map(a => a.meta_window).filter(w => w.get_title() === '{title}').map(w => w.get_id())")
    return ids[0] if ids else None


def said():
    """What snake was told, in order."""
    found = re.findall(r'\[windows\] window (\d+) has its menu at "(.*?)" "(.*?)"', open(f'{DIR}/snake.out').read())
    return [(int(w), s, p) for w, s, p in found]


def hears(w, path, service=':1.5'):
    want = (w, service if path else '', path)
    until(f'{want} last of {w}', lambda: [x for x in said() if x[0] == w][-1:] == [want])


class App:
    def __init__(self):
        self.p = start('app', sys.executable, f'{HERE}/app.py', stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
                       env={**os.environ, 'WAYLAND_DISPLAY': 'hauk-test', 'GSK_RENDERER': 'cairo'})
        self.answer()

    def answer(self):
        line = self.p.stdout.readline().strip()
        assert line or PANIC, 'the app is gone: ' + open(f'{DIR}/app.log').read()
        return line

    def __call__(self, *words):
        try:
            self.p.stdin.write(' '.join(words) + '\n')
            self.p.stdin.flush()
        except BrokenPipeError:
            assert PANIC
        return self.answer()


def snake():
    p = start('snake', 'stdbuf', '-oL', SNAKE)
    until('snake', lambda: bus.call_sync('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus', 'NameHasOwner',
                                         GLib.Variant('(s)', ('com.escapefromny.snake',)), None, 0, 1000, None).unpack()[0])
    return p


def one_window(app):
    app('bind')
    app('realize', 'one')
    app('menu', 'a', 'one')
    app('address', 'a', ':1.5', '/early')
    app('show', 'one')
    return until('window one', lambda: window('one'))


def panics(running):
    app = App()
    for line in ('bind', 'realize one', 'menu a one', 'address a :1.5 /a', 'show one', 'menu b one', 'release b', 'close one'):
        app(*line.split())
        time.sleep(0.2)
    app.p.kill()
    running.terminate()
    until('it panics', lambda: f'PANIC caught in {PANIC}' in open(f'{DIR}/shell.log').read(), 35)
    time.sleep(0.5)


def works(running):
    starting = f'{os.environ["HOME"]}/.cache/escapefromny/hauk.starting'
    assert os.path.exists(starting)
    load()
    app = App()
    assert app('offers').split()[::2] == ['1', '2'], 'offered once, in version 2'
    app.answer()

    one = one_window(app)
    hears(one, '/early')
    app('address', 'a', ':1.5', '/later')
    hears(one, '/later')

    app('hide', 'one')
    until('one is hidden', lambda: not window('one'))
    app('show', 'one')
    again = until('window one again', lambda: window('one'))
    assert again != one
    hears(one, '')
    hears(again, '/later')

    app('menu', 'b', 'one')
    app('address', 'b', ':1.5', '/second')
    hears(again, '/second')
    app('release', 'b')
    hears(again, '/later')

    # What is no address is snake's to refuse; it must not hurt the shell.
    app('address', 'a', '%s%n', 'no/path')
    hears(again, 'no/path', '%s%n')
    app('address', 'a', ':1.5', '/later')
    hears(again, '/later')

    # The app gives another window its menu while snake is away.
    running.terminate()
    running.wait()
    app('realize', 'two')
    app('menu', 'c', 'two')
    app('address', 'c', ':1.5', '/two')
    app('show', 'two')
    two = until('window two', lambda: window('two'))
    time.sleep(0.3)
    os.truncate(f'{DIR}/snake.out', 0)
    snake()
    hears(again, '/later')
    hears(two, '/two')

    app('close', 'two')
    hears(two, '')
    app('release', 'c')
    app.p.send_signal(signal.SIGKILL)
    hears(again, '')

    # One that ends by an error of its own, with menus open.
    bad = App()
    three = one_window(bad)
    hears(three, '/early')
    bad.p.stdin.write('bad\n')
    bad.p.stdin.flush()
    bad.p.wait(5)
    hears(three, '')
    # Many at once, gone at once.
    crowd = [App() for _ in range(5)]
    for a in crowd:
        one_window(a)
    for a in crowd:
        a.p.kill()
    until('all are gone', lambda: not window('one'))
    until('it went well', lambda: not os.path.exists(starting), 35)


try:
    shell = start('shell', 'gnome-shell', '--headless', '--no-x11', '--unsafe-mode', '--virtual-monitor', '1280x800', '--wayland-display=hauk-test')
    until('the shell', lambda: js('1'), 30)
    js('Main.overview.hide(); 1')
    load()
    running = snake()
    if PANIC:
        panics(running)
    else:
        works(running)
    assert js('1 + 1') == 2 and shell.poll() is None
    if PANIC:
        shell.terminate()
        shell.wait(10)
        assert not os.path.exists(f'{os.environ["HOME"]}/.cache/escapefromny/hauk.starting'), 'a clean end is no crash'
    assert PANIC or 'PANIC' not in open(f'{DIR}/shell.log').read()
    print('all well')
finally:
    for p in reversed(children):
        p.terminate()
    for p in children:
        try:
            p.wait(5)
        except subprocess.TimeoutExpired:
            p.kill()
