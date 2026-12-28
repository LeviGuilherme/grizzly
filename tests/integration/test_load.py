"""Unit tests of the judge of the service under load (load.py)."""

import importlib.util
import os
import random
import stat
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("load", os.path.join(HERE, "load.py"))
load = importlib.util.module_from_spec(spec)
spec.loader.exec_module(load)

SENT = ["55", None, "3"]
END = "end: 3 lines, 2 answers, 1 failures, 0 s, x"


class Judge(unittest.TestCase):
    def test_right_answers_in_any_order_are_right(self):
        self.assertEqual(load.judge(SENT, [(3, "3"), (1, "55")], 1, END, 0), [])

    def test_each_kind_of_mistake_is_found(self):
        right = [(1, "55"), (3, "3")]
        for answers, failures, end, code, words in (
            ([(1, "55")], 1, END, 0, "request 3 was not answered"),
            (right + [(3, "3")], 1, END, 0, "request 3 was answered twice"),
            ([(1, "54"), (3, "3")], 1, END, 0, "request 1 answered '54', not '55'"),
            (right + [(2, "0")], 1, END, 0, "request 2 should have trapped"),
            (right + [(9, "0")], 1, END, 0, "an answer for request 9, which was not sent"),
            (right, 2, END, 0, "2 failures reported, 1 requests made to trap"),
            (right, 1, END, 101, "the service ended with 101"),
            (right, 1, None, 0, "the last line was None"),
        ):
            with self.subTest(words):
                self.assertIn(words, "\n".join(load.judge(SENT, answers, failures, end, code)))

    def test_memory_and_threads_that_grow_are_found(self):
        flat = [(i / 100, 4000 + i % 7, 6) for i in range(101)]
        self.assertEqual(load.grows(flat), [])
        leak = [(i / 100, 4000 + 200 * i, 6) for i in range(101)]
        self.assertIn("the memory went", load.grows(leak)[0])
        self.assertEqual(load.grows(leak, memory=False), [])
        threads = [(i / 100, 4000, 6 + i) for i in range(101)]
        self.assertIn("the threads went", load.grows(threads, memory=False)[0])

    def test_the_same_seed_makes_the_same_requests(self):
        def some(seed):
            rng = random.Random(seed)
            return [load.request(rng) for _ in range(500)]

        self.assertEqual(some(3), some(3))
        self.assertTrue(any(want is None for _, want in some(3)))


@unittest.skipIf(os.name == "nt", "the stand-in service is a script with a #! line")
class Drive(unittest.TestCase):
    def service(self, folder, body):
        path = os.path.join(folder, "service")
        with open(path, "w", encoding="utf-8") as f:
            f.write(f"#!{sys.executable}\nimport sys\n{body}")
        os.chmod(path, os.stat(path).st_mode | stat.S_IXUSR)
        return path

    ANSWER = (
        "n = bad = 0\n"
        "for line in sys.stdin:\n"
        "    n += 1\n"
        "    kind, _, rest = line.strip().partition(' ')\n"
        "    if kind == 'fail':\n"
        "        bad += 1\n"
        "        print('failed div', flush=True)\n"
        "        continue\n"
        "    got = sum(range(int(rest) + 1)) if kind == 'sum' else len(rest.split()) if kind == 'words' else 'unknown'\n"
        "    print(n, got, flush=True)\n"
        "print(f'end: {n} lines, {n - bad} answers, {bad} failures')\n"
    )

    def test_a_right_service_passes_and_a_wrong_one_does_not(self):
        with tempfile.TemporaryDirectory() as d:
            problems, summary = load.drive(self.service(d, self.ANSWER), 0.5, 1)
            self.assertEqual(problems, [])
            self.assertIn("requests", summary)
            wrong = self.ANSWER.replace("int(rest) + 1", "int(rest)")
            problems, _ = load.drive(self.service(d, wrong), 0.3, 1)
            self.assertTrue(problems)


if __name__ == "__main__":
    unittest.main()
