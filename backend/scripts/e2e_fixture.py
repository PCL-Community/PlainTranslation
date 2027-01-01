import os
import shutil
import subprocess
from pathlib import Path

from e2e_support import E2EFailure, step


class GitFixture:
    def __init__(self):
        self.git_dir = Path(os.environ.get("E2E_GIT_DIR", "/opt/pt/fixture"))
        self.tmp_root = Path(os.environ.get("E2E_TMP_DIR", "/opt/pt/tmp"))
        self.remote = self.git_dir / "remote.git"
        self.work = self.tmp_root / "e2e-work"
        self.external = self.tmp_root / "e2e-external"
        self.env = {
            key: value
            for key, value in os.environ.items()
            if not key.startswith("GIT_") and not key.startswith("GNUPG")
        }
        self.env.update(
            {
                "GIT_CONFIG_NOSYSTEM": "1",
                "GIT_CONFIG_GLOBAL": "/dev/null",
                "GIT_AUTHOR_NAME": "E2E Fixture",
                "GIT_AUTHOR_EMAIL": "fixture@example.invalid",
                "GIT_COMMITTER_NAME": "E2E Fixture",
                "GIT_COMMITTER_EMAIL": "fixture@example.invalid",
                "GIT_TERMINAL_PROMPT": "0",
                "LC_ALL": "C",
                "GIT_CONFIG_COUNT": "1",
                "GIT_CONFIG_KEY_0": "safe.directory",
                "GIT_CONFIG_VALUE_0": "*",
            }
        )

    def run(self, args, cwd=None):
        command = [
            "git",
            "-c",
            "safe.directory=*",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "tag.gpgsign=false",
        ] + args
        result = subprocess.run(
            command,
            cwd=str(cwd) if cwd else None,
            env=self.env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        if result.returncode != 0:
            raise E2EFailure(f"git {' '.join(args[:3])} failed: {result.stderr.strip()}")
        return result.stdout

    def show(self, path):
        return self.run(["--git-dir", str(self.remote), "show", f"refs/heads/main:{path}"])

    def log(self):
        return self.run(["--git-dir", str(self.remote), "log", "--format=%B", "refs/heads/main"])

    def commit_count(self):
        return int(
            self.run(["--git-dir", str(self.remote), "rev-list", "--count", "refs/heads/main"]).strip()
        )

    def chmod_remote(self):
        subprocess.run(["chmod", "-R", "a+rwX", str(self.remote)], check=True)
        subprocess.run(["chown", "-R", "65534:65534", str(self.remote)], check=True)

    def chown_remote_root(self):
        subprocess.run(["chown", "-R", "0:0", str(self.remote)], check=True)

    def clone_external(self):
        self.chown_remote_root()
        self.run(["clone", "--quiet", "--branch", "main", str(self.remote), str(self.external)])

    def prepare(self):
        step("preparing fixture Git repository")
        if self.git_dir.exists():
            for child in self.git_dir.iterdir():
                if child.name == "remote.git":
                    shutil.rmtree(child)
                elif child.is_dir():
                    shutil.rmtree(child)
        self.git_dir.mkdir(parents=True, exist_ok=True)
        for temp in (self.work, self.external):
            if temp.exists():
                shutil.rmtree(temp)
        self.run(["init", "--bare", "--quiet", str(self.remote)])
        (self.work / "Resources").mkdir(parents=True)
        source = (
            '<ResourceDictionary xmlns="https://github.com/avaloniaui"\n'
            '                    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">\n'
            '    <x:String x:Key="Greeting">Hello &amp; welcome</x:String>\n'
            '    <x:String x:Key="Multiline" xml:space="preserve">Goodbye\nSee you soon</x:String>\n'
            '    <x:String x:Key="Complex">Hello <Run>world</Run></x:String>\n'
            "</ResourceDictionary>\n"
        )
        (self.work / "Resources" / "Strings.en.xaml").write_text(source, encoding="utf-8")
        self.run(["init", "--quiet", "-b", "main"], cwd=self.work)
        self.run(["add", "."], cwd=self.work)
        self.run(["commit", "--quiet", "-m", "fixture: initial source dictionary"], cwd=self.work)
        self.run(["remote", "add", "origin", str(self.remote)], cwd=self.work)
        self.run(["push", "--quiet", "-u", "origin", "main"], cwd=self.work)
        self.run(["--git-dir", str(self.remote), "symbolic-ref", "HEAD", "refs/heads/main"])
        self.chmod_remote()
