#!/usr/bin/env python3
"""Rebuild data/ci-history.json from this repository's GitHub Actions history.

Reads only. It lists the runs of the CI, Playground and Docs workflows, reads each run's jobs and
step timings, and reads the logs of the browser-test jobs (per-browser test results) and of failed
CI jobs (which check failed and why). It never re-runs, cancels or comments on anything.

Needs the GitHub CLI, signed in to github.com (`gh auth login`); the repository is public, so any
account can read it. Downloads are cached in --raw, so a second run with --offline rebuilds the JSON
without the network.

    python3 tools/fetch-ci.py --raw ~/Library/Caches/ci-history --until 2026-12-19
    python3 tools/fetch-ci.py --raw ~/Library/Caches/ci-history --until 2026-12-19 --offline

It writes ../data/ci-history.json next to this script unless --out says otherwise, one run per line.
The deck derives every figure from that file.
"""
import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from datetime import datetime, timezone

REPO = "github.com/Siddharthgolecha/presentlib"
WORKFLOWS = ("CI", "Playground", "Docs")
LIST_FIELDS = "databaseId,workflowName,event,conclusion,createdAt,headBranch,headSha"
VIEW_FIELDS = "jobs,conclusion,createdAt,startedAt,updatedAt,event,headBranch,headSha,workflowName"
BROWSERS = ("chromium", "firefox", "webkit")

# Rust job steps, grouped. The first matching pattern wins; anything else is "other".
CI_STEPS = [
    ("post", r"^(Post |Complete job)"),
    ("rustfmt", r"cargo fmt"),
    ("clippy", r"cargo clippy"),
    ("tests", r"cargo test|unittest|pytest"),
    ("build", r"cargo run|cargo check|native CLI|example deck"),
    ("setup", r"Set up job|checkout|setup-python|native dependencies|rust-toolchain|rust-cache"),
]


def gh(args, path, offline):
    """Run `gh` once and cache its stdout in `path`; read the cache when it exists."""
    if os.path.exists(path):
        with open(path, encoding="utf-8") as f:
            return f.read()
    if offline:
        sys.exit(f"--offline: {path} is not in the cache")
    out = subprocess.run(["gh", *args], check=True, capture_output=True, text=True).stdout
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as f:
        f.write(out)
    return out


def ts(s):
    return datetime.fromisoformat(s.replace("Z", "+00:00")) if s else None


def offset(t0, s):
    """Whole seconds from t0 to timestamp s."""
    return round((ts(s) - t0).total_seconds())


def secs(step):
    a, b = ts(step.get("startedAt")), ts(step.get("completedAt"))
    return max(0, round((b - a).total_seconds())) if a and b else 0


def step_group(name):
    for key, pattern in CI_STEPS:
        if re.search(pattern, name):
            return key
    return "other"


def find_step(job, pattern):
    return next((s for s in job["steps"] if re.search(pattern, s["name"])), None)


RESULT = re.compile(r"Z\s+(✓|✘|-)\s+\d+\s+\[(chromium|firefox|webkit)\] › (.*)$")
DURATION = re.compile(r" \((\d+(?:\.\d+)?)(ms|s|m)\)$")
SUMMARY = re.compile(r"^\s*(\d+) (passed|failed|flaky|skipped)\b")


def browser_results(log):
    """Per-browser outcomes and summed test time from Playwright's list reporter.

    A retried test prints one line per attempt, marked "(retry #n)". Its outcome is that of its last
    attempt, and a test that failed and then passed counts as flaky. Every attempt's time counts.
    """
    out = {b: {"passed": 0, "flaky": 0, "failed": 0, "skipped": 0, "ms": 0} for b in BROWSERS}
    final, failed_once, summary, total, workers = {}, set(), {}, None, None
    for line in log.splitlines():
        text = line.split("\t")[-1]
        m = re.search(r"Running (\d+) tests? using (\d+) workers?", text)
        if m:
            total, workers = int(m.group(1)), int(m.group(2))
            continue
        m = RESULT.search(text)
        if m:
            mark, browser, rest = m.groups()
            d = DURATION.search(rest)
            if d:
                out[browser]["ms"] += round(float(d.group(1)) * {"ms": 1, "s": 1000, "m": 60000}[d.group(2)])
                rest = rest[:d.start()]
            key = (browser, re.sub(r" \(retry #\d+\)$", "", rest))
            if mark == "✘":
                failed_once.add(key)
            final[key] = mark
            continue
        m = SUMMARY.search(re.sub(r"^\S+Z", "", text))
        if m and total is not None:
            summary[m.group(2)] = int(m.group(1))
    if total is None:
        return None
    for (browser, _), mark in final.items():
        kind = {"✓": "passed", "✘": "failed", "-": "skipped"}[mark]
        if kind == "passed" and (browser, _) in failed_once:
            kind = "flaky"
        out[browser][kind] += 1
    return {"tests": total, "workers": workers, "summary": summary, "browsers": out}


def failure_detail(group, log):
    """A short reason for a failed CI step, from its log."""
    if group == "clippy":
        lints = sorted(set(re.findall(r"#\[allow\(clippy::([a-z_]+)\)\]", log)))
        return "clippy::" + ", clippy::".join(lints) if lints else "clippy"
    if group == "rustfmt":
        files = set(re.findall(r"Diff in \S+/presentlib/presentlib/(\S+?):\d+:", log))
        return f"{len(files)} files not formatted" if files else "rustfmt"
    if group == "tests":
        names = sorted(set(re.findall(r"thread '([^']+)'(?: \(\d+\))? panicked", log)))
        return ", ".join(n.split("::")[-1] for n in names) or "tests"
    m = re.search(r"##\[error\](.*)", log)
    return m.group(1).strip()[:80] if m else group


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--raw", default=None, help="cache folder for downloads (default: a new temporary folder)")
    ap.add_argument("--out", default=os.path.join(os.path.dirname(__file__), "..", "data", "ci-history.json"))
    ap.add_argument("--until", default=None, help="keep runs created before this UTC date, e.g. 2026-12-19")
    ap.add_argument("--offline", action="store_true", help="read only the cache in --raw")
    a = ap.parse_args()
    raw = a.raw or tempfile.mkdtemp(prefix="ci-history-")
    until = datetime.fromisoformat(a.until).replace(tzinfo=timezone.utc) if a.until else None

    listing = json.loads(gh(["run", "list", "-R", REPO, "--limit", "1000", "--json", LIST_FIELDS],
                            os.path.join(raw, "list.json"), a.offline))
    picked = [r for r in listing if r["workflowName"] in WORKFLOWS and (not until or ts(r["createdAt"]) < until)]
    picked.sort(key=lambda r: r["createdAt"])

    ci, playground, docs = [], [], []
    for r in picked:
        rid = r["databaseId"]
        run = json.loads(gh(["run", "view", str(rid), "-R", REPO, "--json", VIEW_FIELDS],
                            os.path.join(raw, "runs", f"{rid}.json"), a.offline))
        t0 = ts(run["startedAt"])
        ran = [j for j in run["jobs"] if j["conclusion"] != "skipped" and j.get("startedAt")]
        base = {
            "id": rid, "created": run["createdAt"], "event": run["event"], "branch": run["headBranch"],
            "sha": run["headSha"][:7], "conclusion": run["conclusion"],
            "endS": max(offset(t0, j["completedAt"]) for j in ran),
            "runnerS": sum(offset(t0, j["completedAt"]) - offset(t0, j["startedAt"]) for j in ran),
        }
        if run["workflowName"] == "Docs":
            docs.append(base)
            continue
        if run["workflowName"] == "CI":
            jobs = []
            for j in ran:
                steps = {}
                for s in j["steps"]:
                    g = step_group(s["name"])
                    steps[g] = steps.get(g, 0) + secs(s)
                job = {"name": j["name"], "conclusion": j["conclusion"],
                       "startS": offset(t0, j["startedAt"]), "endS": offset(t0, j["completedAt"]), "steps": steps}
                failed = next((s for s in j["steps"] if s["conclusion"] == "failure"), None)
                if failed:
                    g = step_group(failed["name"])
                    if g == "setup" and "checkout" in failed["name"]:
                        g = "checkout"
                    log = gh(["run", "view", "--job", str(j["databaseId"]), "-R", REPO, "--log"],
                             os.path.join(raw, "logs", f"{j['databaseId']}.log"), a.offline)
                    job["failedStep"] = g
                    job["detail"] = failure_detail(g, log)
                    rustc = re.search(r"rustc (\d+\.\d+\.\d+)", log)
                    if rustc:
                        job["rustc"] = rustc.group(1)
                jobs.append(job)
            ci.append({**base, "jobs": jobs})
            continue
        jobs = []
        for j in ran:
            name = j["name"]
            stage = ("wasm" if name.startswith("WebAssembly") else "web" if name.startswith("Typecheck")
                     else "e2e" if name.startswith("Browser") else "publish")
            m = re.search(r"\((release|debug)\)", name)
            job = {"stage": stage, "variant": m.group(1) if m else None, "conclusion": j["conclusion"],
                   "startS": offset(t0, j["startedAt"]), "endS": offset(t0, j["completedAt"])}
            if stage == "wasm":
                s = find_step(j, r"Install wasm-bindgen CLI")
                job["bindgenInstallS"] = secs(s) if s and s["conclusion"] == "success" else 0
            if stage == "e2e":
                test = find_step(j, r"playwright test")
                full = find_step(j, r"Install Playwright browsers and system")
                deps = find_step(j, r"Install system dependencies only")
                job["browserInstallS"] = secs(full) if full and full["conclusion"] == "success" else 0
                job["depsOnlyS"] = secs(deps) if deps and deps["conclusion"] == "success" else 0
                if test and test["conclusion"] in ("success", "failure"):
                    job["testStartS"] = offset(t0, test["startedAt"])
                    job["testEndS"] = offset(t0, test["completedAt"])
                    log = gh(["run", "view", "--job", str(j["databaseId"]), "-R", REPO, "--log"],
                             os.path.join(raw, "logs", f"{j['databaseId']}.log"), a.offline)
                    job.update(browser_results(log) or {})
            jobs.append(job)
        playground.append({**base, "jobs": jobs})

    out = {
        "repository": "Siddharthgolecha/presentlib",
        "retrieved": datetime.fromtimestamp(os.path.getmtime(os.path.join(raw, "list.json")), timezone.utc).strftime("%Y-%m-%d"),
        "until": a.until,
        "note": "Times are whole seconds from the start of each run. runnerS sums the durations of the jobs that ran.",
        "ci": ci, "playground": playground, "docs": docs,
    }
    os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
    # One run per line keeps the file small and its diffs readable.
    line = lambda v: json.dumps(v, separators=(",", ":"), ensure_ascii=False)
    with open(a.out, "w", encoding="utf-8") as f:
        f.write("{\n")
        head = [k for k in out if k not in ("ci", "playground", "docs")]
        f.write("".join(f"{line(k)}:{line(out[k])},\n" for k in head))
        f.write(",\n".join(f"{line(k)}:[\n" + ",\n".join(line(r) for r in out[k]) + "\n]" for k in ("ci", "playground", "docs")))
        f.write("\n}\n")
    print(f"{a.out}: {len(ci)} CI, {len(playground)} Playground and {len(docs)} Docs runs (cache: {raw})")


if __name__ == "__main__":
    main()
