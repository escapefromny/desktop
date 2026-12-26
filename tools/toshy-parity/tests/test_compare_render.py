import unittest

from parity import compare as P
from parity import divergences as D
from parity import render
from parity.report import Decision, StepResult

CTX = {"app": "viewer", "title": "", "kbtype": "apple", "device": "d", "kind": "gui",
       "numlock": False, "multi_lang": False}


def toshy(tokens, **kw):
    return dict({"tokens": tokens, "bind": False, "rule": 1, "rule_name": "Viewer rule",
                 "origins": [], "state_changed": False, "unsupported": None}, **kw)


def outcome(tokens, cabbie, ctx=CTX, error=None, step="Cmd-C", decisions=None, **kw):
    o = P.Outcome(dict(ctx), [step], 1, False, toshy(tokens, **kw))
    res = None if cabbie is None else StepResult(step, decisions or [Decision("defaults", text=step)], cabbie)
    return P.judge(o, "gui", res, error)


class Judge(unittest.TestCase):
    def test_match(self):
        self.assertEqual(outcome(["Ctrl-C"], ["Ctrl-C"]).status, P.MATCH)

    def test_token_gap(self):
        self.assertEqual(outcome(["Ctrl-C"], ["Ctrl-X"]).status, P.GAP)
        self.assertEqual(outcome([], ["Ctrl-C"]).status, P.GAP)
        self.assertEqual(outcome(["A", "B"], ["B", "A"]).status, P.GAP)

    def test_bind_gap(self):
        bound = [Decision("keymap", "k:1:1", "n", '"Cmd-TAB" = { bind = "Alt-TAB" }')]
        self.assertEqual(outcome(["Alt-TAB"], ["Alt-TAB"], bind=True).status, P.GAP)
        self.assertEqual(outcome(["Alt-TAB"], ["Alt-TAB"], bind=True, decisions=bound).status, P.MATCH)
        self.assertEqual(outcome(["Alt-TAB"], ["Alt-TAB"], decisions=bound).status, P.GAP)

    def test_not_compared(self):
        o = outcome(["A"], ["A"], unsupported="a nested keymap")
        self.assertEqual((o.status, o.reason), (P.NOT_COMPARED, "reference: a nested keymap"))
        o = outcome(["A"], None, error="cabbie test: unknown key")
        self.assertEqual((o.status, o.reason), (P.NOT_COMPARED, "cabbie: cabbie test: unknown key"))

    def test_classify_all_uses_rules_seen_with_diagnostics(self):
        diag = [Decision("keymap", "/t/keymaps/99-diagnostics.toml:1:1", "D", '"X" = "Y"')]
        local = outcome(["Y"], ["Z"], decisions=diag)
        remote = outcome(["Y"], ["X"], ctx=dict(CTX, kind="remote"))
        rules = P.classify_all([local, remote], set(D.IDS), [])
        self.assertEqual(rules, {1})
        self.assertEqual(local.categories, ["D6"])
        self.assertEqual(remote.categories, ["G10"])

    def test_classify_all_leaves_matches_alone(self):
        o = outcome(["A"], ["A"], origins=["isDoubleTap"])
        P.classify_all([o], set(D.IDS), [])
        self.assertEqual(o.categories, [])


class Render(unittest.TestCase):
    def make(self):
        gaps = [outcome(["Ctrl-C"], ["Ctrl-X"], ctx=dict(CTX, app=f"app{i}")) for i in range(15)]
        filtered = outcome(["A"], ["B"], step="Cmd-Q", origins=["isDoubleTap"])
        P.classify_all([filtered], set(D.IDS), [])
        matches = [outcome(["A"], ["A"])]
        skipped = [outcome(["A"], None, error="boom"), outcome(["A"], None, error="boom")]
        return gaps + [filtered] + matches + skipped

    def test_counts_and_grouping(self):
        text = render.render({"reference config": "x"}, self.make(), [], set(D.IDS))
        self.assertIn("private: never commit", text)
        self.assertIn("cases: 19; matches: 1; gaps: 15; filtered: 1; not compared: 2", text)
        self.assertIn("filtered by category: D3 1", text)
        self.assertIn("== Shortcut gaps: 1 distinct, 15 cases ==", text)
        self.assertIn("gui Cmd-C", text)
        self.assertIn("reference: Ctrl-C   (Viewer rule)", text)
        self.assertIn("cabbie:    Ctrl-X   (role defaults)", text)
        self.assertIn("contexts (15):", text)
        self.assertIn("and 3 more", text)
        self.assertIn("     2  cabbie: boom", text)
        self.assertNotIn("Cmd-Q", text)

    def test_filtered_listing(self):
        text = render.render({}, self.make(), [], set(D.IDS), show_filtered=True)
        self.assertIn("== Filtered gaps (intentional divergences): 1 distinct, 1 cases ==", text)
        self.assertIn("divergence: D3", text)

    def test_switches_are_reported(self):
        text = render.render({}, [], [], set(D.IDS) - {"D1"})
        self.assertIn("D1 off, D2 on", text)

    def test_context_gaps_grouped_by_app(self):
        gaps = [(dict(CTX, kbtype=k), "terminal", "gui") for k in ("apple", "ibm")]
        gaps.append((dict(CTX, app="other", title="T"), "remote", "gui"))
        text = render.render({}, [], gaps, set(D.IDS))
        self.assertIn("2 apps, 3 contexts", text)
        self.assertIn("app=viewer: reference terminal, cabbie gui (2 contexts)", text)
        self.assertIn("app=other title='T': reference remote, cabbie gui (1 contexts)", text)

    def test_labels(self):
        ctx = dict(CTX, desktop="gnome", desktop_version="45", numlock=True, multi_lang=True, title="W")
        self.assertEqual(render.context_label(ctx),
                         "app=viewer title='W' kbtype=apple desktop=gnome desktop_version=45 "
                         "numlock=on multi_lang=on")

    def test_steps_with_taps_and_sequences(self):
        o = outcome(["A"], ["B"])
        o.steps, o.taps = ["ENTER", "ENTER"], 3
        self.assertEqual(render.step_text(o), "ENTER then ENTER (taps 3)")


if __name__ == "__main__":
    unittest.main()
