"""Exercise the CLI against an actual Git worktree without a hosting account."""

import json
import os
import signal
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


MANIFEST = Path(__file__).resolve().parents[1] / "plugins/dev-harness/Cargo.toml"

def setUpModule():
    global CLI
    build = subprocess.check_output(
        ["cargo", "build", "--locked", "--manifest-path", str(MANIFEST), "--message-format=json"],
        text=True,
    )
    CLI = next(record["executable"] for line in build.splitlines()
               if (record := json.loads(line)).get("executable")
               and record["target"]["name"] == "dev-harness")


QUESTIONS = {
    "behavior": {"question": "What does the command print now?", "evidence": "greet.py"},
    "decision": {"question": "Why retain a trailing newline?", "evidence": "greet.py"},
    "verification": {"question": "What assertion would catch the old output?", "evidence": "greet.py"},
}


FINDINGS = {
    "behavior": 'greet.py changes the visible output from hola to Hola.',
    "decision": 'The unchanged print call still emits a trailing newline.',
    "verification": 'A case-sensitive output assertion distinguishes the two versions.',
}

STEP_QUESTION = "¿Qué vería un lector que compara el primer byte?"
STEP_ANSWER = {
    "understanding": "El lector distingue mayúsculas desde el primer byte.",
    "action": "Cambia sólo la h del saludo en greet.py y compara la salida.",
    "reason": "Así aislamos la capitalización sin tocar el terminador.",
    "prediction": "La salida comenzará con H y seguirá terminando en salto de línea.",
}
OBSERVATION = "greet.py printed Hola followed by a newline."
REFLECTION = {
    "interpretation": "El primer byte cambió y el último sigue siendo un salto.",
    "next": "Pasaría a verificar el parche completo.",
    "reason": "Los dos extremos coinciden con la predicción inicial.",
}

class HarnessTest(unittest.TestCase):
    def setUp(self):
        workspace = tempfile.TemporaryDirectory()
        self.addCleanup(workspace.cleanup)
        self.repo = Path(workspace.name)
        self.git("init", "-q", "-b", "main")
        self.git("config", "user.name", "Dev Harness Test")
        self.git("config", "user.email", "dev-harness@example.invalid")
        self.write("greet.py", 'print("hola")\n')
        self.git("add", ".")
        self.git("commit", "-qm", "Base")
        self.git("switch", "-qc", "fix-greeting")

    def git(self, *args):
        return subprocess.run(
            ["git", "-C", str(self.repo), *args], check=True,
            capture_output=True, text=True,
        ).stdout.strip()

    def write(self, path, contents):
        (self.repo / path).write_text(contents, encoding="utf-8")

    def run_cli(self, *args, data="", ok=True, repo=None):
        result = subprocess.run(
            [CLI, "--repo", str(repo or self.repo), *args],
            input=data, text=True, capture_output=True,
        )
        if ok:
            self.assertEqual(result.returncode, 0, result.stderr)
            return result.stdout
        self.assertNotEqual(result.returncode, 0)
        return result.stderr

    def status(self):
        return json.loads(self.run_cli("status"))

    def start(self, code="human", *policy_args):
        self.run_cli("start", "PROJ-123", "--base", "main", "--language", "es")
        self.run_cli("policy", "CONTRIBUTING.md", "--code", code, *policy_args)
        self.run_cli("learn", data="La salida actual es hola.\n")
        self.run_cli("plan", data="Cambiar el texto y preservar el salto de línea.\n")

    def commit_patch(self):
        self.write("greet.py", 'print("Hola")\n')
        self.git("add", "greet.py")
        self.git("commit", "-qm", "Capitalize greeting")

    def verify(self, ok=True):
        command = 'from pathlib import Path; assert \'"Hola"\' in Path("greet.py").read_text()'
        return self.run_cli("verify", "--", sys.executable, "-c", command, ok=ok)

    def give_answers(self, verdict="pass"):
        for dimension, answer in zip(QUESTIONS, ("Ahora imprime Hola.", "print conserva el salto final.", "Compararía la salida exacta.")):
            self.run_cli("answer", dimension, data=f"  {answer}\n")
        self.run_cli("assess", verdict, data=json.dumps(FINDINGS) if verdict == "pass" else "Falta justificar el resultado.")

    def ready(self):
        assisted = self.status()["policy"]["code"] in ("assisted", "practice")
        if assisted:
            self.run_cli("step-ask", "edit", data=STEP_QUESTION)
            self.run_cli("pre-edit", data=json.dumps(STEP_ANSWER))
        self.commit_patch()
        if assisted:
            self.run_cli("step-result", data=OBSERVATION)
            self.run_cli("step-reflect", data=json.dumps(REFLECTION))
        self.verify()
        self.run_cli("challenge", data=json.dumps(QUESTIONS))
        self.give_answers()

    def test_clone_config_is_local_and_shared_by_linked_worktrees(self):
        self.assertEqual(json.loads(self.run_cli("config", "--json"))["activation"], "manual")
        self.assertFalse((self.repo / ".git/dev-harness").exists())
        nested = self.repo / "subdir"
        nested.mkdir()
        self.run_cli("init", "--language", "es", "--mode", "assisted",
                     "--policy", "CONTRIBUTING.md", "--base", "main", repo=nested)
        self.run_cli("init")
        with tempfile.TemporaryDirectory() as tmp:
            linked = str(Path(tmp) / "linked")
            clone = str(Path(tmp) / "clone")
            self.git("worktree", "add", "--detach", linked, "main")
            self.git("clone", "-q", str(self.repo), clone)
            self.assertEqual(json.loads(self.run_cli("config", "--json", repo=linked))["language"], "es")
            self.run_cli("start", "linked-issue", repo=linked)
            self.assertIn("No session", self.run_cli("status", ok=False))
            self.run_cli("disable", repo=linked)
            self.assertEqual(json.loads(self.run_cli("config", "--json"))["activation"], "disabled")
            self.assertEqual(json.loads(self.run_cli("config", "--json", repo=clone))["activation"], "manual")
        self.assertEqual(self.git("status", "--porcelain"), "")

    def test_issue_defaults_preserve_policy_gate_and_accept_overrides(self):
        self.run_cli("config", "--base", "main", "--language", "es", "--mode", "assisted", "--policy", "AI.md")
        self.run_cli("start", "first")
        state = self.status()
        self.assertEqual((state["base_ref"], state["language"]), ("main", "es"))
        self.assertEqual(state["preferences"], {"mode": "assisted", "policy": "AI.md"})
        self.assertIn("Record the project policy", self.run_cli("learn", data="My notes", ok=False))
        self.run_cli("config", "--unset", "policy", "--mode", "human")
        self.run_cli("--session", "second", "start", "second", "--base", "HEAD", "--language", "fr")
        other = json.loads(self.run_cli("--session", "second", "status"))
        self.assertEqual((other["base_ref"], other["language"], other["preferences"]), ("HEAD", "fr", {"mode": "human"}))
        self.assertEqual(self.status(), state)

    def test_auto_base_and_invalid_configuration(self):
        self.assertIn("--base", self.run_cli("start", "issue", ok=False))
        self.run_cli("init", "--base", "missing", "--language", "es", ok=False)
        self.run_cli("config", "--language", "es", "--unset", "language", ok=False)
        self.assertEqual(json.loads(self.run_cli("config", "--json"))["activation"], "manual")
        self.git("update-ref", "refs/remotes/origin/main", "main")
        self.git("symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")
        self.run_cli("start", "issue")
        self.assertEqual((self.status()["base_ref"], self.status()["language"]), ("refs/remotes/origin/main", "en"))

    def test_disable_blocks_workflow_commands_and_preserves_notes(self):
        self.start()
        previous = self.status()
        self.run_cli("disable")
        for args in (("status",), ("learn",), ("--session", "other", "start", "different"),
                     ("verify", "--", sys.executable, "-c", "open('unexpected', 'w').close()")):
            self.assertIn("disabled in this clone", self.run_cli(*args, ok=False))
        self.assertFalse((self.repo / "unexpected").exists())
        self.run_cli("enable")
        self.assertEqual(self.status(), previous)

    def test_end_to_end_preserves_author_words_and_tracks_distinct_prs(self):
        self.start()
        self.assertEqual(self.status()["next_phase"], "implementation")
        self.run_cli("track", "draft", "https://git.example.com/me/project/merge_requests/5")
        self.ready()
        state = self.status()
        self.assertEqual(state["next_phase"], "handoff")
        self.assertEqual(state["current_snapshot"], state["checks"][0]["snapshot"])
        self.assertEqual(state["assessment"]["answers"]["behavior"], "  Ahora imprime Hola.\n")
        self.assertEqual(state["needs_attention"], [])
        body = "El cambio capitaliza el saludo.\n\nRevisé el salto de línea.  \n"
        self.assertEqual(self.run_cli("handoff", "--author-reviewed", data=body), body)
        original = body.replace("\n", "\r\n").encode()
        check = subprocess.run(
            [CLI, "--repo", str(self.repo), "handoff", "--author-reviewed"],
            input=original, capture_output=True, check=True,
        )
        self.assertEqual(check.stdout, original)
        evidence = "https://git.example.com/team/project/checks/7"
        rendered = self.run_cli("handoff", "--author-reviewed", "--evidence-url", evidence, data=body)
        self.assertEqual(rendered, body + f"\n### Evidence\n\n- <{evidence}>\n")
        self.assertNotIn("Ahora imprime", rendered)
        self.run_cli("track", "upstream", "https://git.example.com/team/project/merge_requests/42")
        self.assertEqual(self.status()["next_phase"], "feedback")
        self.assertEqual(self.git("status", "--porcelain"), "")
        self.assertTrue((self.repo / ".git/dev-harness/state.sqlite3").is_file())

    def test_stale_base_keeps_history_and_requires_new_evidence(self):
        self.start()
        self.ready()
        old = self.status()["current_snapshot"]
        self.git("switch", "main")
        self.write("upstream.txt", "new upstream commit")
        self.git("add", ".")
        self.git("commit", "-qm", "Advance upstream")
        self.git("switch", "fix-greeting")
        error = self.run_cli("handoff", "--author-reviewed", data="Body", ok=False)
        self.assertIn("include the current base", error)
        self.git("merge", "--no-edit", "main")
        error = self.run_cli("handoff", "--author-reviewed", data="Body", ok=False)
        self.assertIn("applicable verification", error)
        self.assertIn("understanding assessment", error)
        self.assertEqual(self.status()["checks"][0]["snapshot"], old)

    def test_issue_with_practice_mode_cannot_be_promoted(self):
        self.start("practice")
        self.ready()
        self.assertEqual(self.status()["next_phase"], "practice-complete")
        error = self.run_cli("handoff", "--author-reviewed", data="Body", ok=False)
        self.assertIn("permits the intended upstream contribution", error)
        error = self.run_cli("policy", "CONTRIBUTING.md", "--code", "assisted", ok=False)
        self.assertIn("practice-only", error)

    def test_timed_out_check_remains_pending(self):
        self.start()
        self.commit_patch()
        error = self.run_cli("verify", "--timeout", "1", "--", sys.executable, "-c",
                             "import time; time.sleep(10)", ok=False)
        self.assertIn("timed out", error)
        self.assertEqual(self.status()["checks"][-1]["exit_code"], 124)
        self.assertEqual(self.status()["next_phase"], "verify")

    def test_newer_verification_keeps_its_result(self):
        self.start()
        self.commit_patch()
        command = [sys.executable, "-c",
                   "import sys; print('ready', flush=True); sys.exit(int(sys.stdin.readline()))"]
        args = ["verify", "--timeout", "15", "--", *command]
        with subprocess.Popen([CLI, "--repo", str(self.repo), *args], text=True,
                              stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as first:
            self.assertEqual(first.stdout.readline(), "ready\n")
            self.run_cli(*args, data="0\n")
            _, error = first.communicate("1\n", timeout=10)
        self.assertNotEqual(first.returncode, 0)
        self.assertIn("superseded", error)
        check, = self.status()["checks"]
        self.assertEqual(check["exit_code"], 0)
        self.assertEqual(check["snapshot"], self.status()["current_snapshot"])

    @unittest.skipIf(os.name == "nt", "POSIX signal delivery")
    def test_interrupted_verification_remains_pending(self):
        self.start()
        self.commit_patch()
        args = ["verify", "--timeout", "15", "--", sys.executable, "-c",
                "import time; print('ready', flush=True); time.sleep(20)"]
        with subprocess.Popen([CLI, "--repo", str(self.repo), *args], text=True,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) as process:
            self.assertEqual(process.stdout.readline(), "ready\n")
            process.send_signal(signal.SIGINT)
            _, error = process.communicate(timeout=10)
        self.assertNotEqual(process.returncode, 0)
        self.assertIn("interrupted", error)
        self.assertEqual(self.status()["checks"][0]["exit_code"], 130)
        self.assertEqual(self.status()["next_phase"], "verify")

    @unittest.skipIf(os.name == "nt", "POSIX gh fixture")
    def test_github_commands_read_the_tracked_pr(self):
        self.start()
        self.assertIn("Track a draft PR", self.run_cli("github-status", "draft", ok=False))
        self.run_cli("track", "draft", "https://github.com/me/repo/pull/1")
        with tempfile.TemporaryDirectory() as tmp:
            gh = Path(tmp) / "gh"
            gh.write_text(
                "#!" + sys.executable + "\n"
                "import json, sys\n"
                "if 'baseRefOid' in sys.argv[-1]:\n"
                "    assert sys.argv[1:5] == ['pr','view','https://github.com/me/repo/pull/1','--json']\n"
                "    print(json.dumps({'isDraft': True}))\n"
                "elif sys.argv[1] == 'pr':\n"
                "    print(json.dumps({'comments': [{'body': 'Discussion'}], 'reviews': []}))\n"
                "else:\n"
                "    assert sys.argv[1:] == ['api', '--hostname', 'github.com', '--paginate', '--slurp', "
                "'repos/me/repo/pulls/1/comments?per_page=100']\n"
                "    print(json.dumps([[{'body': 'Inline', 'line': 3, 'user': {'login': 'reviewer'}}]]))\n"
            )
            gh.chmod(0o755)
            env = {**os.environ, "PATH": tmp + os.pathsep + os.environ["PATH"]}
            cli = [CLI, "--repo", str(self.repo)]
            status = subprocess.check_output([*cli, "github-status", "draft"], env=env)
            self.assertEqual(json.loads(status), {"isDraft": True})
            output = subprocess.check_output([*cli, "github-feedback", "draft"], env=env)
        feedback = json.loads(output)
        self.assertEqual(feedback["comments"], [{"body": "Discussion"}])
        inline, = feedback["inline_comments"]
        self.assertEqual((inline["body"], inline["line"], inline["author"]), ("Inline", 3, "reviewer"))

    def test_reviewer_required_and_changed_test_result_block_handoff(self):
        self.start("assisted", "--reviewer-required")
        self.ready()
        self.assertEqual(self.status()["next_phase"], "reviewer-agreement")
        self.assertIn("reviewer agreement", self.run_cli("handoff", "--author-reviewed", data="Body", ok=False))
        self.run_cli(
            "policy", "CONTRIBUTING.md", "--code", "assisted", "--reviewer-required",
            "--reviewer-agreement", "Reviewer agreed at the recorded link",
        )
        self.run_cli("verify", "--", sys.executable, "-c", "raise SystemExit(2)", ok=False)
        self.assertEqual(self.status()["checks"][-1]["exit_code"], 2)
        self.assertIn("applicable verification", self.run_cli("handoff", "--author-reviewed", data="Body", ok=False))

    def test_challenge_requires_real_evidence_and_fresh_questions_after_revision(self):
        self.start()
        self.commit_patch()
        absent = {**QUESTIONS, "decision": {"question": "Why?", "evidence": "absent.py"}}
        self.assertIn("absent", self.run_cli("challenge", data=json.dumps(absent), ok=False))
        self.run_cli("challenge", data=json.dumps(QUESTIONS))
        self.assertIn("each question", self.run_cli("assess", "pass", data="Too early", ok=False))
        self.give_answers("revise")
        self.assertIn("finished", self.run_cli("assess", "pass", data="Same replies", ok=False))
        self.assertIn("fresh", self.run_cli("challenge", data=json.dumps(QUESTIONS), ok=False))

    def test_dirty_worktree_cannot_supply_stable_evidence(self):
        self.start()
        self.ready()
        self.write("greet.py", 'print("Hello")\n')
        self.assertIn("clean the worktree", self.verify(ok=False))
        self.assertIn("clean the worktree", self.run_cli("handoff", "--author-reviewed", data="Body", ok=False))

    def test_verified_new_head_still_needs_a_new_assessment(self):
        self.start()
        self.ready()
        self.write("greet.py", 'print("Hola")\n# Explain expected output\n')
        self.git("add", "greet.py")
        self.git("commit", "-qm", "Follow-up")
        self.verify()
        state = self.status()
        self.assertEqual(state["next_phase"], "challenge")
        self.assertNotEqual(state["assessment"]["snapshot"], state["current_snapshot"])
        error = self.run_cli("handoff", "--author-reviewed", data="Body", ok=False)
        self.assertIn("understanding assessment", error)

    def test_verification_invalidates_result_if_the_command_changes_the_worktree(self):
        self.start()
        self.ready()
        script = 'from pathlib import Path; Path("untracked.txt").write_text("generated")'
        self.assertIn("changed during verification", self.run_cli("verify", "--", sys.executable, "-c", script, ok=False))
        (self.repo / "untracked.txt").unlink()
        self.assertIn("applicable verification", self.run_cli("handoff", "--author-reviewed", data="Body", ok=False))

    def test_review_deadline_and_audited_policy_changes(self):
        self.start("assisted", "--reviewer-required", "--reviewer-before", "edit")
        self.run_cli("policy", "rules", "--code", "assisted")
        self.assertEqual(self.status()["next_phase"], "reviewer-agreement")
        self.assertIn("prior reviewer agreement", self.run_cli("pre-edit", ok=False))
        self.assertIn("--reason", self.run_cli("policy", "rules", "--code", "assisted",
                                              "--reviewer-before", "handoff", ok=False))
        self.run_cli("policy", "rules", "--code", "assisted", "--reviewer-agreement", "Ana, decision 18")
        self.run_cli("policy", "rules", "--code", "assisted")
        self.assertEqual(self.status()["policy"]["reviewer_agreement"], "Ana, decision 18")
        self.assertEqual(self.status()["next_phase"], "step-ask")
        self.ready()
        self.assertEqual(self.status()["next_phase"], "handoff")
        self.assertIn("--reason", self.run_cli("policy", "rules", "--code", "assisted",
                                              "--no-reviewer-required", ok=False))
        self.run_cli("policy", "rules", "--code", "assisted", "--no-reviewer-required",
                     "--reason", "Decision 19 applies to internal tools")
        record = self.status()["policy_history"][-1]
        self.assertTrue(record["previous"]["reviewer_required"])
        self.assertFalse(record["policy"]["reviewer_required"])
        self.assertIn("19", record["reason"])

    def test_required_checks_remain_pending_individually(self):
        self.start()
        # The check fails until the environment marker exists outside the checkout.
        with tempfile.TemporaryDirectory() as directory:
            marker = Path(directory) / "enabled"
            regression = [sys.executable, "-c", f"from pathlib import Path; assert Path({str(marker)!r}).exists()"]
            self.run_cli("require-check", "--", *regression)
            self.ready()
            self.assertEqual(self.status()["next_phase"], "verify")
            self.run_cli("verify", "--", *regression, ok=False)
            self.run_cli("verify", "--", sys.executable, "--version")
            self.assertIn("applicable verification", self.run_cli("handoff", "--author-reviewed", data="Resumen", ok=False))
            marker.touch()
            self.run_cli("verify", "--", *regression)
            self.assertEqual(self.run_cli("handoff", "--author-reviewed", data="Resumen"), "Resumen")
            self.assertEqual(len(self.status()["checks"]), 3)

    def test_unclear_guidance_cannot_authorize_edits_or_handoff(self):
        self.start("assisted")
        self.run_cli("policy", "guide#checks", "--code", "assisted", "--guidance", "unclear")
        self.run_cli("policy", "guide#checks", "--code", "assisted")
        self.assertEqual(self.status()["next_phase"], "clarify-policy")
        self.assertIn("Clarify", self.run_cli("pre-edit", ok=False))
        self.assertIn("Clarify", self.run_cli("handoff", "--author-reviewed", data="text", ok=False))
        self.run_cli("policy", "team#approved-tools", "--code", "assisted", "--guidance", "confirmed")
        self.assertIn("step-ask", self.run_cli("pre-edit", ok=False))
        self.ready()
        self.assertEqual(self.run_cli("handoff", "--author-reviewed", data="My words"), "My words")

    def test_can_choose_human_before_any_assisted_edit(self):
        self.start("assisted")
        self.run_cli("step-ask", "edit", data=STEP_QUESTION)
        self.run_cli("policy", "rules", "--code", "human")
        self.assertEqual(self.status()["policy"]["code"], "human")
        self.assertNotIn("step", self.status())
        self.run_cli("policy", "rules", "--code", "assisted")
        self.run_cli("step-ask", "edit", data="Which observed output would change?")
        self.run_cli("pre-edit", data=json.dumps(STEP_ANSWER))
        self.run_cli("policy", "rules", "--code", "human", ok=False)
        self.assertEqual(self.status()["step"]["phase"], "step-result")

    def test_assisted_session_with_an_existing_patch_keeps_its_authorship(self):
        self.start("assisted")
        self.commit_patch()
        self.run_cli("policy", "rules", "--code", "human", ok=False)
        self.assertEqual(self.status()["policy"]["code"], "assisted")

    def test_sourced_rules_persist_by_scope_and_replacements_are_audited(self):
        self.start()
        common = ["--project-rule", "handbook#data", "Use the corporate account"]
        local = ["--rule", "guide#human", "Review findings stay local"]
        self.run_cli("policy", "guide", "--code", "human", *common, *local, *local)
        first = self.status()["policy"]["rules"]
        self.assertEqual([rule["scope"] for rule in first], ["all", "human"])
        self.run_cli("policy", "guide", "--code", "human")
        self.assertEqual(self.status()["policy"]["rules"], first)
        self.run_cli("policy", "guide", "--code", "assisted", "--rule", "guide#tests", "Generate tests only")
        active = self.status()["policy"]["rules"]
        self.assertEqual(active, [first[0], {"scope": "assisted", "source": "guide#tests",
                                             "instruction": "Generate tests only"}])
        self.run_cli("policy", "guide", "--code", "assisted", "--rule", " ", "Condition", ok=False)
        error = self.run_cli("policy", "guide", "--code", "assisted", "--replace-rules", *common, ok=False)
        self.assertIn("--reason", error)
        self.assertEqual(self.status()["policy"]["rules"], active)
        self.run_cli("policy", "guide", "--code", "assisted", "--replace-rules", *common,
                     "--reason", "Maintainer rescinded the test-only rule in decision 19")
        history = self.status()["policy_history"][-1]
        self.assertEqual(history["previous"]["rules"], active)
        self.assertIn("19", history["reason"])
        self.assertEqual(self.status()["policy"]["rules"], [first[0]])
        self.run_cli("policy", "guide", "--code", "practice", "--rule", "guide#labs", "Use sample data")
        self.assertEqual([r["scope"] for r in self.status()["policy"]["rules"]], ["all", "practice"])
        self.run_cli("policy", "guide", "--code", "assisted", *common, ok=False)

    def test_waiver_keeps_reason_and_requires_another_passing_check(self):
        self.start()
        self.commit_patch()
        failing = [sys.executable, "-c", "raise SystemExit(4)"]
        self.run_cli("verify", "--", *failing, ok=False)
        self.run_cli("waive-check", "--reason", "Approved replacement in ticket 8", "--", *failing)
        state = self.status()
        self.assertEqual(state["checks"][0]["exit_code"], 4)
        self.assertEqual(state["check_waivers"][0]["reason"], "Approved replacement in ticket 8")
        self.assertEqual(state["next_phase"], "verify")
        self.verify()
        self.assertEqual(self.status()["next_phase"], "challenge")
        self.run_cli("require-check", "--", *failing)
        self.assertEqual(self.status()["next_phase"], "verify")

    def test_revise_teach_and_wait_for_a_new_explanation(self):
        self.start()
        self.commit_patch()
        self.verify()
        duplicate = dict(QUESTIONS, decision={"question": " WHAT does the command print now !", "evidence": "greet.py"})
        self.assertIn("distinct", self.run_cli("challenge", data=json.dumps(duplicate), ok=False))
        self.run_cli("challenge", data=json.dumps(QUESTIONS))
        self.run_cli("answer", "behavior", data="Sigue escribiendo hola en minúscula.")
        self.run_cli("assess", "revise", data="Abrí greet.py y observá la mayúscula inicial.")
        fresh = {k: dict(v, question=q) for (k, v), q in zip(QUESTIONS.items(), [
            "¿Qué carácter recibirá un lector que lea un solo byte?",
            "¿Por qué conservamos print aun después de cambiar el texto?",
            "¿Qué salida esperaría una prueba sensible a mayúsculas?",
        ])}
        self.run_cli("challenge", data=json.dumps(fresh))
        self.assertEqual(self.status()["assessment"]["answers"], {})
        self.assertEqual(self.status()["assessment_history"][-1]["verdict"], "revise")
        self.assertIn("each question", self.run_cli("assess", "pass", data=json.dumps(FINDINGS), ok=False))
        for key in QUESTIONS:
            self.run_cli("answer", key, data="sí")
        self.assertIn("separate explanations", self.run_cli("assess", "pass", data=json.dumps(FINDINGS), ok=False))
        for key, answer in zip(QUESTIONS, ["H mayúscula", "print conserva el salto de línea", "Hola seguido del salto"]):
            self.run_cli("answer", key, data=answer)
        self.assertIn("findings", self.run_cli("assess", "pass", data="OK", ok=False))
        self.run_cli("assess", "pass", data=json.dumps(FINDINGS))
        self.assertEqual(self.status()["assessment"]["findings"], FINDINGS)

    def test_distinct_pr_identity_is_host_aware(self):
        self.start()
        self.run_cli("track", "draft", "https://GitHub.com:443/Some/Project/pull/84/")
        self.assertIn("different", self.run_cli("track", "upstream", "https://github.com/some/project/pull/84/files", ok=False))
        self.run_cli("track", "draft", "https://scm.example/Team/pull/84/")
        self.assertIn("different", self.run_cli("track", "upstream", "https://SCM.example:443/Team/pull/84", ok=False))
        self.run_cli("track", "upstream", "https://scm.example/Other/pull/84")

    def test_repair_missing_base_retains_notes_and_invalidates_evidence(self):
        self.start()
        self.ready()
        original = self.status()
        self.git("branch", "-m", "main", "trunk")
        self.assertEqual(self.status()["next_phase"], "repair-base")
        self.assertEqual(self.status()["learn"], original["learn"])
        self.run_cli("repair-base", "absent", ok=False)
        self.run_cli("repair-base", "trunk")
        state = self.status()
        self.assertEqual(state["plan"], original["plan"])
        self.assertEqual(state["check_history"][-1]["snapshot"], original["current_snapshot"])
        self.assertEqual(state["assessment_history"][-1]["answers"], original["assessment"]["answers"])
        self.assertEqual(state["next_phase"], "verify")
        self.verify()
        self.assertEqual(self.status()["next_phase"], "challenge")

    def test_one_edit_requires_reasoning_and_interpretation_before_advancing(self):
        self.start("assisted")
        self.assertIn("step-ask", self.run_cli("pre-edit", data=json.dumps(STEP_ANSWER), ok=False))
        lesson = "El lector compara bytes en orden."
        self.run_cli("step-ask", "edit", "--lesson", lesson, data=STEP_QUESTION)
        for bypass in ("sí", "hacelo todo", json.dumps({"action": "Run it"}),
                       json.dumps(dict(STEP_ANSWER, understanding=lesson.upper())),
                       json.dumps(dict(STEP_ANSWER, understanding=STEP_QUESTION))):
            self.run_cli("pre-edit", data=bypass, ok=False)
        self.assertEqual(self.status()["next_phase"], "pre-edit")
        self.run_cli("pre-edit", data=json.dumps(STEP_ANSWER))
        self.commit_patch()
        self.run_cli("pre-edit", data=json.dumps(STEP_ANSWER), ok=False)
        self.run_cli("step-reflect", data=json.dumps(REFLECTION), ok=False)
        self.run_cli("step-cancel", ok=False)
        self.run_cli("step-ask", "edit", data="¿Qué valor queda?", ok=False)
        self.assertIn("guided step", self.run_cli("challenge", data=json.dumps(QUESTIONS), ok=False))
        self.verify()
        self.run_cli("step-result", data=OBSERVATION)
        self.assertIn("step-reflect", self.run_cli("handoff", "--author-reviewed", data="PR", ok=False))
        self.run_cli("step-reflect", data=json.dumps(dict(REFLECTION, interpretation=OBSERVATION)), ok=False)
        self.run_cli("step-reflect", data=json.dumps(REFLECTION))
        history = self.status()["step_history"]
        self.assertEqual(history[0]["author"], STEP_ANSWER)
        self.assertEqual(history[0]["reflection"], REFLECTION)
        self.assertIn("fresh", self.run_cli("step-ask", "edit", data=STEP_QUESTION, ok=False))
        self.run_cli("step-ask", "edit", data="¿Qué pasaría leyendo sólo el último byte?")
        self.assertIn("pre-edit", self.run_cli("handoff", "--author-reviewed", data="PR", ok=False))

    def test_design_choice_accepts_one_excerpt_for_reason_and_tradeoff(self):
        self.start("assisted")
        self.run_cli("step-ask", "edit", "--alternative", "Change the greeting at its only call site.",
                     "--evidence", "greet.py", data="Which caller needs a shared greeting rule today?")
        reason = "Sólo la consola usa este saludo. Mantendría el texto ahí."
        answer = dict(STEP_ANSWER, reason=reason)
        message = " ".join(answer.values())
        answer["messages"] = [message]
        self.assertIn("tradeoff", self.run_cli("pre-edit", data=json.dumps(answer), ok=False))
        self.run_cli("pre-edit", data=json.dumps(dict(answer, tradeoff=reason)))
        self.assertEqual(self.status()["step"]["author_messages"], [message])
        self.run_cli("step-result", data=OBSERVATION)
        original = " ".join(REFLECTION.values())
        combined = REFLECTION["interpretation"] + " " + REFLECTION["reason"]
        self.assertIn("exact excerpt", self.run_cli("step-reflect", data=json.dumps(
            dict(REFLECTION, next=combined, messages=[original])), ok=False))
        self.run_cli("step-reflect", data=json.dumps(dict(REFLECTION, messages=[original])))
        self.assertEqual(self.status()["step_history"][-1]["reflection_messages"], [original])

    def test_pending_question_tracks_only_named_worktree_evidence(self):
        self.start("assisted")
        self.run_cli("step-ask", "edit", "--evidence", "greet.py", data=STEP_QUESTION)
        self.write("greet.py", 'print("goodbye")\n')
        self.assertIn("evidence", self.run_cli("pre-edit", data=json.dumps(STEP_ANSWER), ok=False))
        self.run_cli("step-ask", "edit", "--evidence", "greet.py", data="Who receives the new greeting?")
        self.write("notes.txt", "Independent work.")
        self.run_cli("pre-edit", data=json.dumps(STEP_ANSWER))

    def test_assessment_requires_more_than_a_copy_of_the_answer(self):
        self.start()
        self.commit_patch()
        self.run_cli("challenge", data=json.dumps(QUESTIONS))
        for dimension, message in FINDINGS.items():
            self.run_cli("answer", dimension, data=message)
        self.assertIn("evidence", self.run_cli("assess", "pass", data=json.dumps(FINDINGS), ok=False))

    def test_author_delegates_inspection_in_human_mode_and_can_stop_after_failure(self):
        self.start()
        self.run_cli("step-ask", "edit", data=STEP_QUESTION, ok=False)
        self.run_cli("step-ask", "inspect", data=STEP_QUESTION)
        self.run_cli("pre-edit", data=json.dumps(STEP_ANSWER), ok=False)
        answer = dict(STEP_ANSWER, action="Ejecuta greet.py sin argumentos y mira la salida.")
        self.run_cli("step-run", data=json.dumps(answer))
        self.run_cli("step-result", data="Python was unavailable on PATH.")
        self.run_cli("step-reflect", data=json.dumps({
            "interpretation": "Todavía no se ejecutó el programa.",
            "next": "Prefiero parar acá.",
            "reason": "Falta un intérprete para observar el saludo.",
        }))
        self.assertEqual(self.status()["next_phase"], "implementation")
        self.assertEqual(self.git("status", "--porcelain"), "")

    def test_retargeting_and_replanning_invalidate_unexecuted_proposals(self):
        self.start("practice")
        self.run_cli("step-ask", "edit", data=STEP_QUESTION)
        self.git("switch", "-qc", "another-branch")
        self.assertIn("target changed", self.run_cli("pre-edit", data=json.dumps(STEP_ANSWER), ok=False))
        self.run_cli("step-ask", "edit", data="¿Qué llamada elige el texto?")
        self.run_cli("plan", data="Primero comparar el primer byte.")
        self.assertNotIn("step", self.status())
        self.run_cli("step-ask", "edit", data="¿Qué byte esperas ver?")
        self.run_cli("step-cancel")
        self.run_cli("pre-edit", data=json.dumps(STEP_ANSWER), ok=False)

    def test_existing_patch_can_be_inspected_before_assessment(self):
        self.start("assisted")
        self.commit_patch()
        self.verify()
        self.assertEqual(self.status()["next_phase"], "step-ask")
        self.run_cli("pre-edit", data=json.dumps(STEP_ANSWER), ok=False)
        self.run_cli("step-ask", "inspect", data="¿Quedó algún cambio local fuera del commit?")
        self.run_cli("step-run", data=json.dumps({
            "understanding": "El verificador leyó la revisión guardada.",
            "action": "Ejecuta git status --porcelain.",
            "reason": "Si quedan archivos sueltos, la revisión no los incluye.",
            "prediction": "Espero una salida vacía.",
        }))
        observed = self.git("status", "--porcelain")
        self.assertEqual(observed, "")
        self.run_cli("step-result", data=json.dumps(observed))
        self.run_cli("step-reflect", data=json.dumps({
            "interpretation": "Git no enumera cambios pendientes.",
            "next": "Revisaría la diferencia contra main.",
            "reason": "Ahora sé que la prueba se ejecutó sobre el contenido guardado.",
        }))
        self.assertEqual(self.status()["next_phase"], "challenge")


if __name__ == "__main__":
    unittest.main()
