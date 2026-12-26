import unittest

from parity import report as R

SAMPLE = """cabbie-test 1
context: terminal
kbtype: apple
step: Cmd-C
  keymap: keymaps/20-terminals.toml:1:1 "Terminals": "Cmd-C" = "Ctrl-Shift-C"
  output: Ctrl-Shift-C
  events: +LEFTCTRL*, +LEFTSHIFT*, +C*, -C*, -LEFTCTRL*, -LEFTSHIFT*
step: keys:CAPSLOCK
  modmap: modmaps/10-caps.toml:1:1 "Caps": CAPSLOCK -> ESC
  defaults: ESC
  output: ESC
  events: +ESC, -ESC
step: Option-E
  keymap: keymaps/10-dead.toml:3:1 "Dead \\"keys\\"": "Option-E" = { set = "deadkey", value = "U+00B4" }
  output: none
  events: none
state: deadkey = "U+00B4"
state: enter_rename = true
"""


class Parse(unittest.TestCase):
    def test_sample(self):
        rep = R.parse(SAMPLE)
        self.assertEqual((rep.context, rep.kbtype), ("terminal", "apple"))
        self.assertEqual([s.step for s in rep.steps], ["Cmd-C", "keys:CAPSLOCK", "Option-E"])
        first = rep.steps[0]
        self.assertEqual(first.output, ["Ctrl-Shift-C"])
        self.assertEqual(len(first.events), 6)
        d = first.decisions[0]
        self.assertEqual((d.kind, d.origin, d.name), ("keymap", "keymaps/20-terminals.toml:1:1", "Terminals"))
        self.assertEqual(d.action, '"Ctrl-Shift-C"')
        self.assertEqual([d.kind for d in rep.steps[1].decisions], ["modmap", "defaults"])
        self.assertEqual(rep.steps[1].decisions[0].action, "")
        self.assertEqual(rep.steps[2].output, [])
        self.assertEqual(rep.steps[2].decisions[0].name, 'Dead "keys"')
        self.assertEqual(rep.state, {"deadkey": '"U+00B4"', "enter_rename": "true"})

    def test_multitap_and_stuck(self):
        rep = R.parse("cabbie-test 1\ncontext: gui\nkbtype: windows\nstep: Cmd-T\n"
                      '  multitap: k.toml:1:1 "Taps": "Cmd-T" taps 2 = "Ctrl-N"\n'
                      "  output: Ctrl-N\n  events: +LEFTCTRL*\n  stuck: LEFTCTRL\n")
        step = rep.steps[0]
        self.assertEqual(step.decisions[0].action, '"Ctrl-N"')
        self.assertEqual(step.stuck, ["LEFTCTRL"])

    def test_errors(self):
        bad = {
            "": "not a",
            "cabbie-test 2\ncontext: gui\nkbtype: apple\n": "not a",
            "cabbie-test 1\n  output: none\ncontext: gui\nkbtype: apple\n": "before any step",
            "cabbie-test 1\nkbtype: apple\n": "missing context",
            "cabbie-test 1\ncontext: gui\nkbtype: apple\nweird: x\n": "unknown line",
            "cabbie-test 1\ncontext: gui\nkbtype: apple\nstep: A\n  odd: x\n": "unknown step line",
            "cabbie-test 1\ncontext: gui\nkbtype: apple\nstep: A\n  keymap: k.toml:1:1 \"x\n": "unterminated",
            "cabbie-test 1\ncontext: gui\nkbtype: apple\nstep: A\n  keymap: k.toml:1:1\n": "without a name",
            "cabbie-test 1\ncontext: gui\nkbtype: apple\nstep: A\ncontext: gui\n": "out of place",
            "cabbie-test 1\ncontext: gui\nkbtype: apple\nstate: x\n": "malformed state",
            "cabbie-test 1\ncontext: gui\nkbtype: apple\nstep: A\n  output: exec([\"a\"\n": "unbalanced",
        }
        for text, message in bad.items():
            with self.subTest(text=text), self.assertRaisesRegex(R.ReportError, message):
                R.parse(text)


class SplitList(unittest.TestCase):
    def test_plain(self):
        self.assertEqual(R.split_list("A, Ctrl-B, sleep(10)"), ["A", "Ctrl-B", "sleep(10)"])
        self.assertEqual(R.split_list("none"), [])

    def test_commas_inside_effects_stay(self):
        self.assertEqual(R.split_list('exec(["a", "b, c"]), notify("x, y"), B'),
                         ['exec(["a", "b, c"])', 'notify("x, y")', "B"])
        self.assertEqual(R.split_list('notify("say \\"hi, there\\"")'), ['notify("say \\"hi, there\\"")'])

    def test_malformed(self):
        for bad in ('notify("x', "exec([1]", "A, , B"):
            with self.subTest(bad=bad), self.assertRaises(R.ReportError):
                R.split_list(bad)


class StepFlags(unittest.TestCase):
    def step(self, action):
        return R.StepResult("X", decisions=[R.Decision("keymap", "k:1:1", "n", f'"X" = {action}')])

    def test_touches_state(self):
        self.assertTrue(R.touches_state(self.step('{ set = "deadkey", value = "" }')))
        self.assertTrue(R.touches_state(self.step('{ latch = "enter_rename", on = "F2", off = "ENTER", then = "toggle" }')))
        self.assertFalse(R.touches_state(self.step('"Ctrl-C"')))
        self.assertFalse(R.touches_state(R.StepResult("X", decisions=[R.Decision("defaults", text="X")])))

    def test_is_bind(self):
        self.assertTrue(R.is_bind(self.step('{ bind = "Alt-TAB" }')))
        self.assertFalse(R.is_bind(self.step('"Alt-TAB"')))


if __name__ == "__main__":
    unittest.main()
