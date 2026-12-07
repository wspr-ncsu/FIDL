"""Detect which protobuf compiler/toolchain each upstream repo uses.

Reads protobuf-specs/<author>/<repo>/metadata.json, queries each repository
on GitHub at its pinned commit via PyGithub, and classifies the protobuf
toolchain from build-config files and generated-code filenames.

Outputs JSON + CSV to protobuf/output/. No language-based fallback: repos
with neither build-config nor generated-code signals are recorded as
"unknown".
"""

from __future__ import annotations

import csv
import hashlib
import json
import os
import re
import sys
import time
import tomllib
from dataclasses import dataclass, field
from pathlib import Path
from typing import Iterable

import click
from github import Auth, Github, GithubException, UnknownObjectException
from github.GithubException import RateLimitExceededException

# ---------------------------------------------------------------------------
# Toolchain tags

TAG_BUF = "buf"
TAG_GO = "protobuf_go"
TAG_GOGO = "protobuf_gogo"
TAG_CPP = "protobuf_cpp"
TAG_C = "protobuf_c"
TAG_PYTHON = "protobuf_python"
TAG_PROST = "protobuf_prost"
TAG_RUST = "protobuf_rust"   # rust-protobuf crate (not prost)
TAG_TONIC = "tonic"
TAG_JAVA = "protobuf_java"
TAG_JS = "protobuf_js"
TAG_TS = "ts_proto"
TAG_CSHARP = "protobuf_csharp"
TAG_DART = "protobuf_dart"
TAG_PHP = "protobuf_php"

# Priority order for picking `primary` when multiple tags hit. Tier-A
# strong signals come first; generated-code-only signals are weaker.
PRIMARY_PRIORITY = [
    TAG_PROST, TAG_RUST, TAG_GO, TAG_GOGO, TAG_CPP, TAG_C, TAG_PYTHON,
    TAG_JAVA, TAG_TS, TAG_JS, TAG_CSHARP, TAG_DART, TAG_PHP,
    TAG_TONIC, TAG_BUF,
]

# Tags that represent an actual code-generating compiler (excludes wrappers
# like `buf` and runtime-only tags like `tonic`). Used to flag repos that
# emit code via more than one compiler.
COMPILER_TAGS = {
    TAG_GO, TAG_GOGO, TAG_CPP, TAG_C, TAG_PYTHON, TAG_PROST, TAG_RUST,
    TAG_JAVA, TAG_JS, TAG_TS, TAG_CSHARP, TAG_DART, TAG_PHP,
}

# ---------------------------------------------------------------------------
# Tier A: build-config files we'll fetch and parse if present in the tree

CONFIG_FILES_OF_INTEREST = {
    "buf.yaml", "buf.gen.yaml", "buf.work.yaml",
    "Cargo.toml",
    "go.mod",
    "pyproject.toml", "setup.py",
    "pom.xml",
    "package.json",
    "CMakeLists.txt",
    "Makefile",
    "pubspec.yaml",
    "composer.json",
    "WORKSPACE", "WORKSPACE.bazel",
    "MODULE.bazel",
    "BUILD", "BUILD.bazel",
}
# Also match any requirements*.txt, *.gradle*, *.csproj dynamically.

GRADLE_RE = re.compile(r"^.*\.gradle(\.kts)?$")
REQUIREMENTS_RE = re.compile(r"^requirements.*\.txt$")
CSPROJ_RE = re.compile(r"^.*\.csproj$")
BAZEL_BUILD_RE = re.compile(r"^(BUILD|BUILD\.bazel)$")

# Max blob fetches per config-kind per repo. Keeps API usage bounded on
# huge monorepos while still letting us peek into subdirs.
MAX_SUBDIR_SAMPLES = 4


@dataclass
class Evidence:
    tier: str          # "A" (build-config) or "B" (filename)
    tag: str           # toolchain tag
    path: str
    snippet: str = ""

    def to_dict(self) -> dict:
        return {"tier": self.tier, "tag": self.tag, "path": self.path, "snippet": self.snippet}


@dataclass
class RepoResult:
    repo_name: str
    commit: str
    tags: set[str] = field(default_factory=set)
    evidence: list[Evidence] = field(default_factory=list)
    truncated_tree: bool = False
    tree_size: int = 0
    error: str | None = None

    @property
    def primary(self) -> str:
        if self.error:
            return "error"
        for tag in PRIMARY_PRIORITY:
            if tag in self.tags:
                return tag
        return "unknown"

    @property
    def compilers(self) -> list[str]:
        return sorted(self.tags & COMPILER_TAGS)

    @property
    def multiple_compilers(self) -> bool:
        return len(self.compilers) > 1

    def to_dict(self) -> dict:
        return {
            "repo_name": self.repo_name,
            "commit": self.commit,
            "primary": self.primary,
            "tags": sorted(self.tags),
            "compilers": self.compilers,
            "multiple_compilers": self.multiple_compilers,
            "evidence": [e.to_dict() for e in self.evidence],
            "truncated_tree": self.truncated_tree,
            "tree_size": self.tree_size,
            "error": self.error,
        }


# ---------------------------------------------------------------------------
# Disk cache

class Cache:
    def __init__(self, root: Path):
        self.root = root
        self.root.mkdir(parents=True, exist_ok=True)

    def _key(self, kind: str, repo: str, commit: str, path: str = "") -> Path:
        digest = hashlib.sha1(f"{kind}|{repo}|{commit}|{path}".encode()).hexdigest()
        return self.root / f"{digest}.json"

    def get(self, kind: str, repo: str, commit: str, path: str = ""):
        p = self._key(kind, repo, commit, path)
        if p.exists():
            return json.loads(p.read_text())
        return None

    def put(self, kind: str, repo: str, commit: str, path: str, value) -> None:
        p = self._key(kind, repo, commit, path)
        p.write_text(json.dumps(value))


# ---------------------------------------------------------------------------
# GitHub helpers (with cache + rate-limit handling)

def _retry_on_rate_limit(gh: Github, fn, *args, **kwargs):
    while True:
        try:
            return fn(*args, **kwargs)
        except RateLimitExceededException:
            reset = gh.get_rate_limit().core.reset.timestamp()
            wait = max(5, int(reset - time.time()) + 5)
            click.echo(f"  rate-limited; sleeping {wait}s", err=True)
            time.sleep(wait)


def fetch_tree(gh: Github, cache: Cache, repo_name: str, commit: str) -> dict:
    """Return {'paths': [...], 'truncated': bool, 'size': int}."""
    cached = cache.get("tree", repo_name, commit)
    if cached is not None:
        return cached

    repo = _retry_on_rate_limit(gh, gh.get_repo, repo_name)
    tree = _retry_on_rate_limit(gh, repo.get_git_tree, commit, recursive=True)
    paths = [el.path for el in tree.tree if el.type == "blob"]
    result = {"paths": paths, "truncated": bool(tree.raw_data.get("truncated", False)),
              "size": len(paths)}
    cache.put("tree", repo_name, commit, "", result)
    return result


def fetch_blob(gh: Github, cache: Cache, repo_name: str, commit: str, path: str) -> str | None:
    cached = cache.get("blob", repo_name, commit, path)
    if cached is not None:
        return cached.get("text")

    try:
        repo = _retry_on_rate_limit(gh, gh.get_repo, repo_name)
        content = _retry_on_rate_limit(gh, repo.get_contents, path, ref=commit)
    except (UnknownObjectException, GithubException):
        cache.put("blob", repo_name, commit, path, {"text": None})
        return None

    # get_contents can return a list if path is a dir; we only fetch files.
    if isinstance(content, list):
        cache.put("blob", repo_name, commit, path, {"text": None})
        return None

    try:
        text = content.decoded_content.decode("utf-8", errors="replace")
    except Exception:
        text = None
    cache.put("blob", repo_name, commit, path, {"text": text})
    return text


# ---------------------------------------------------------------------------
# Tier B: filename pattern rules

FILENAME_RULES: list[tuple[re.Pattern, str]] = [
    (re.compile(r".*\.pb-c\.[ch]$"), TAG_C),
    (re.compile(r".*\.pb\.cc$"), TAG_CPP),
    (re.compile(r".*\.pb\.h$"), TAG_CPP),
    (re.compile(r".*\.pb\.go$"), TAG_GO),
    (re.compile(r".*_pb2(_grpc)?\.py$"), TAG_PYTHON),
    (re.compile(r".*\.pb\.rs$"), TAG_PROST),
    (re.compile(r".*\.pb\.dart$"), TAG_DART),
    (re.compile(r".*\.pb\.cs$"), TAG_CSHARP),
    (re.compile(r".*Grpc\.cs$"), TAG_CSHARP),
    (re.compile(r".*GrpcPb\.php$"), TAG_PHP),
]


def classify_from_tree(paths: Iterable[str]) -> list[Evidence]:
    seen: dict[str, str] = {}  # tag -> first example path
    for path in paths:
        base = path.rsplit("/", 1)[-1]
        for rule, tag in FILENAME_RULES:
            if tag in seen:
                continue
            if rule.match(base):
                seen[tag] = path
                break
    return [Evidence(tier="B", tag=tag, path=path) for tag, path in seen.items()]


# ---------------------------------------------------------------------------
# Tier A: parse known build/config files

def _parse_toml(text: str) -> dict:
    try:
        return tomllib.loads(text)
    except Exception:
        return {}


def _flatten(obj) -> str:
    return json.dumps(obj, default=str)


def classify_cargo_toml(text: str, path: str) -> list[Evidence]:
    data = _parse_toml(text)
    flat = _flatten(data).lower() if data else text.lower()
    raw = text.lower()
    out = []
    if "prost" in flat:
        out.append(Evidence("A", TAG_PROST, path, "prost dep"))
    if "tonic" in flat:
        out.append(Evidence("A", TAG_TONIC, path, "tonic dep"))
    # rust-protobuf crate ecosystem. The crate is literally called "protobuf";
    # check whitespace/quote boundaries so we don't false-match on "protobuf-"
    # appearing in URLs/comments. Also detect protoc-rust, protoc-grpcio,
    # grpcio (which uses rust-protobuf for codegen).
    rust_pb_markers = [
        re.compile(r'\bprotobuf\s*=\s*[\{"\']'),   # protobuf = "2.x" or { version = ... }
        re.compile(r'\bprotobuf-codegen\b'),
        re.compile(r'\bprotobuf-build\b'),
        re.compile(r'\bprotoc-rust\b'),
        re.compile(r'\bprotoc-grpcio\b'),
        re.compile(r'\bgrpcio\s*=\s*[\{"\']'),
        re.compile(r'\brust-protobuf\b'),
    ]
    for r in rust_pb_markers:
        if r.search(raw):
            out.append(Evidence("A", TAG_RUST, path, f"rust-protobuf marker: {r.pattern}"))
            break
    return out


def classify_go_mod(text: str, path: str) -> list[Evidence]:
    low = text.lower()
    out = []
    if "google.golang.org/protobuf" in low or "github.com/golang/protobuf" in low:
        out.append(Evidence("A", TAG_GO, path, "protobuf go module dep"))
    if "github.com/gogo/protobuf" in low:
        out.append(Evidence("A", TAG_GOGO, path, "gogo/protobuf dep"))
    return out


def classify_pyproject(text: str, path: str) -> list[Evidence]:
    low = text.lower()
    out = []
    if "grpcio-tools" in low or "mypy-protobuf" in low or '"protobuf"' in low or "'protobuf'" in low \
            or "protobuf=" in low or "protobuf>=" in low or "protobuf~=" in low:
        out.append(Evidence("A", TAG_PYTHON, path, "python protobuf dep"))
    return out


def classify_setup_py(text: str, path: str) -> list[Evidence]:
    low = text.lower()
    out = []
    if "grpcio-tools" in low or "'protobuf'" in low or '"protobuf"' in low or "mypy-protobuf" in low:
        out.append(Evidence("A", TAG_PYTHON, path, "python protobuf dep"))
    return out


def classify_requirements(text: str, path: str) -> list[Evidence]:
    out = []
    for line in text.splitlines():
        name = line.strip().split("#", 1)[0].split(";", 1)[0].strip()
        pkg = re.split(r"[<>=!~\[ ]", name, 1)[0].lower()
        if pkg in {"protobuf", "grpcio-tools", "mypy-protobuf", "grpcio"}:
            out.append(Evidence("A", TAG_PYTHON, path, f"req: {pkg}"))
            break
    return out


def classify_pom_xml(text: str, path: str) -> list[Evidence]:
    low = text.lower()
    out = []
    java_markers = [
        "protobuf-java",
        "protobuf-gradle-plugin",
        "protoc-gen-grpc-java",
        "protobuf-maven-plugin",
        "protoc-jar-maven-plugin",
        "com.google.protobuf",        # group id (covers protobuf-javalite, etc.)
        "hbase-shaded-protobuf",
        "<protobuf.version>",
        "<protobuf-version>",
        "<protoc.version>",
        "<grpc.version>",
        "grpc-protobuf",
    ]
    for m in java_markers:
        if m in low:
            out.append(Evidence("A", TAG_JAVA, path, f"pom marker: {m}"))
            break
    return out


def classify_gradle(text: str, path: str) -> list[Evidence]:
    low = text.lower()
    out = []
    java_markers = [
        "protobuf-java", "protobuf-gradle-plugin", "com.google.protobuf",
        "protoc-gen-grpc-java", "grpc-protobuf", "io.grpc:grpc-",
        "libs.protobuf", "libs.grpc",       # Gradle version-catalog refs
        ':grpc"', ":grpc'", ":grpc:",       # local grpc submodule refs
        "wire-gradle-plugin", "com.squareup.wire",  # Wire (Square) toolchain
    ]
    for m in java_markers:
        if m in low:
            out.append(Evidence("A", TAG_JAVA, path, f"gradle marker: {m}"))
            break
    return out


def classify_package_json(text: str, path: str) -> list[Evidence]:
    try:
        data = json.loads(text)
    except Exception:
        return []
    deps = {}
    for section in ("dependencies", "devDependencies", "peerDependencies"):
        deps.update(data.get(section, {}) or {})
    out = []
    keys = set(deps.keys())
    if "ts-proto" in keys:
        out.append(Evidence("A", TAG_TS, path, "ts-proto dep"))
    js_markers = {"protobufjs", "google-protobuf", "@grpc/proto-loader", "grpc-tools",
                  "@grpc/grpc-js", "protoc-gen-js"}
    if keys & js_markers:
        out.append(Evidence("A", TAG_JS, path, "js protobuf dep"))
    return out


def classify_cmake(text: str, path: str) -> list[Evidence]:
    low = text.lower()
    out = []
    # protobuf-c (the C library): always check first so we don't lump it in
    # with the C++ markers below.
    c_markers = [
        r"find_package\(protobuf-c",
        r"find_library\(protobuf-c",
        r"libprotobuf-c",
        r"pkg_check_modules\([^)]*protobuf-c",
        r"pkg_search_module\([^)]*protobuf-c",
        r"protobuf-c/protobuf-c\.h",
    ]
    for m in c_markers:
        if re.search(m, low):
            out.append(Evidence("A", TAG_C, path, f"cmake marker (C): {m}"))
            break

    # Strip out protobuf-c occurrences before checking C++ markers so we don't
    # false-positive `find_package(protobuf-c)` as the C++ Protobuf package.
    low_cpp = re.sub(r"protobuf-c\S*", "", low)
    cpp_markers = [
        "find_package(protobuf",
        "protobuf_generate",
        "protobuf::libprotobuf",
        "include(protobuf)",
        "include(grpc)",
        "protobuf_found",
        "fetchcontent_declare(protobuf",
    ]
    for m in cpp_markers:
        if m in low_cpp:
            out.append(Evidence("A", TAG_CPP, path, f"cmake marker: {m}"))
            break
    return out


def classify_makefile_or_shell(text: str, path: str) -> list[Evidence]:
    low = text.lower()
    out = []
    # protobuf-c: match `protoc-c` as a standalone token (avoids matching e.g.
    # `protoc-cpp-plugin`), plus `--c_out=`, `libprotobuf-c`, header include.
    if re.search(r"\bprotoc-c\b", low) or "--c_out=" in low or "--c_out " in low \
            or "libprotobuf-c" in low or "protobuf-c/protobuf-c.h" in low:
        out.append(Evidence("A", TAG_C, path, "protoc-c / protobuf-c invocation"))
    if "--go_out" in low or "protoc-gen-go" in low:
        out.append(Evidence("A", TAG_GO, path, "protoc-gen-go invocation"))
    if "--cpp_out" in low:
        out.append(Evidence("A", TAG_CPP, path, "--cpp_out invocation"))
    if "--python_out" in low or "grpc_tools.protoc" in low:
        out.append(Evidence("A", TAG_PYTHON, path, "python protoc invocation"))
    if "--rust_out" in low or "protoc-gen-prost" in low:
        out.append(Evidence("A", TAG_PROST, path, "prost protoc invocation"))
    return out


def classify_pubspec(text: str, path: str) -> list[Evidence]:
    low = text.lower()
    out = []
    # Pubspec is YAML; look for a top-level "protobuf:" dep or protoc_plugin.
    if re.search(r"(?m)^\s*protobuf\s*:", low) or "protoc_plugin" in low \
            or "google/protobuf.dart" in low:
        out.append(Evidence("A", TAG_DART, path, "dart protobuf dep"))
    if "grpc:" in low and ("protobuf" in low or "protoc" in low):
        out.append(Evidence("A", TAG_DART, path, "dart grpc dep"))
    return out


def classify_composer_json(text: str, path: str) -> list[Evidence]:
    try:
        data = json.loads(text)
    except Exception:
        return []
    out = []
    deps = {}
    for section in ("require", "require-dev"):
        deps.update(data.get(section, {}) or {})
    keys = set(deps.keys())
    php_markers = {"google/protobuf", "grpc/grpc", "spiral/php-grpc"}
    if keys & php_markers:
        out.append(Evidence("A", TAG_PHP, path, f"php protobuf dep: {keys & php_markers}"))
    return out


def classify_csproj(text: str, path: str) -> list[Evidence]:
    low = text.lower()
    out = []
    cs_markers = [
        "google.protobuf",
        "google.api.gax.grpc",
        "grpc.tools",
        "grpc.net.",
        "grpc.core",
        "grpc.aspnetcore",
        "grpc.asp.netcore",
        "<protobuf include=",   # MSBuild Protobuf item group
        "protobuf-net",
    ]
    for m in cs_markers:
        if m in low:
            out.append(Evidence("A", TAG_CSHARP, path, f"csproj marker: {m}"))
            break
    return out


def classify_bazel(text: str, path: str) -> list[Evidence]:
    """Detect proto rules in BUILD/MODULE.bazel/WORKSPACE files."""
    low = text.lower()
    out = []
    rules = [
        # rule name -> tag
        ("cc_proto_library", TAG_CPP),
        ("cpp_proto_library", TAG_CPP),
        ("cc_grpc_library", TAG_CPP),
        ("go_proto_library", TAG_GO),
        ("go_grpc_library", TAG_GO),
        ("java_proto_library", TAG_JAVA),
        ("java_lite_proto_library", TAG_JAVA),
        ("java_grpc_library", TAG_JAVA),
        ("py_proto_library", TAG_PYTHON),
        ("py_grpc_library", TAG_PYTHON),
        ("python_grpc_library", TAG_PYTHON),
        ("rust_prost_library", TAG_PROST),
        ("rust_tonic_library", TAG_TONIC),
        ("rust_proto_library", TAG_RUST),
        ("ts_proto_library", TAG_TS),
        ("js_proto_library", TAG_JS),
        ("csharp_proto_library", TAG_CSHARP),
    ]
    seen: set[str] = set()
    for rule, tag in rules:
        if rule in low and tag not in seen:
            out.append(Evidence("A", tag, path, f"bazel rule: {rule}"))
            seen.add(tag)
    # Workspace-level protobuf dep (com_google_protobuf) by itself isn't
    # enough to pick a language compiler; emit no tag in that case.
    return out


def classify_buf_yaml(text: str, path: str) -> list[Evidence]:
    low = text.lower()
    out = [Evidence("A", TAG_BUF, path, "buf config")]
    if "protoc-gen-go" in low and "protoc-gen-go-grpc" not in low:
        out.append(Evidence("A", TAG_GO, path, "buf plugin: protoc-gen-go"))
    elif "protoc-gen-go" in low:
        out.append(Evidence("A", TAG_GO, path, "buf plugin: protoc-gen-go(-grpc)"))
    if "ts-proto" in low:
        out.append(Evidence("A", TAG_TS, path, "buf plugin: ts-proto"))
    if "protoc-gen-cpp" in low or "buf.build/protocolbuffers/cpp" in low:
        out.append(Evidence("A", TAG_CPP, path, "buf plugin: cpp"))
    if "protoc-gen-python" in low or "buf.build/protocolbuffers/python" in low:
        out.append(Evidence("A", TAG_PYTHON, path, "buf plugin: python"))
    if "protoc-gen-java" in low or "buf.build/protocolbuffers/java" in low:
        out.append(Evidence("A", TAG_JAVA, path, "buf plugin: java"))
    if "protoc-gen-prost" in low or "neoeinstein/prost" in low:
        out.append(Evidence("A", TAG_PROST, path, "buf plugin: prost"))
    return out


CONFIG_HANDLERS = {
    "Cargo.toml": classify_cargo_toml,
    "go.mod": classify_go_mod,
    "pyproject.toml": classify_pyproject,
    "setup.py": classify_setup_py,
    "pom.xml": classify_pom_xml,
    "package.json": classify_package_json,
    "CMakeLists.txt": classify_cmake,
    "Makefile": classify_makefile_or_shell,
    "buf.yaml": classify_buf_yaml,
    "buf.gen.yaml": classify_buf_yaml,
    "buf.work.yaml": classify_buf_yaml,
    "pubspec.yaml": classify_pubspec,
    "composer.json": classify_composer_json,
    "WORKSPACE": classify_bazel,
    "WORKSPACE.bazel": classify_bazel,
    "MODULE.bazel": classify_bazel,
    "BUILD": classify_bazel,
    "BUILD.bazel": classify_bazel,
}


def _kind_for(base: str) -> str | None:
    """Return a stable kind key used to bucket and cap subdir samples."""
    if base in CONFIG_FILES_OF_INTEREST:
        if base in {"buf.yaml", "buf.gen.yaml", "buf.work.yaml"}:
            return "buf"
        if base in {"WORKSPACE", "WORKSPACE.bazel", "MODULE.bazel"}:
            return "bazel_workspace"
        if base in {"BUILD", "BUILD.bazel"}:
            return "bazel_build"
        return base
    if GRADLE_RE.match(base):
        return "gradle"
    if REQUIREMENTS_RE.match(base):
        return "requirements"
    if CSPROJ_RE.match(base):
        return "csproj"
    if base.endswith(".sh"):
        return "shell"
    return None


def select_config_paths(tree_paths: list[str]) -> list[str]:
    """Bucket candidate files by kind, prefer root, sample subdir matches.

    Why: monorepos (e.g. apache/hbase, line/armeria, googleapis/*) put
    protobuf deps in subdir build files that the previous root-only logic
    missed. We now always include the root entry of each kind and sample
    up to MAX_SUBDIR_SAMPLES additional matches at shallower depths.
    """
    buckets: dict[str, list[str]] = {}
    for path in tree_paths:
        base = path.rsplit("/", 1)[-1]
        kind = _kind_for(base)
        if kind is None:
            continue
        buckets.setdefault(kind, []).append(path)

    selected: list[str] = []
    for kind, paths in buckets.items():
        # Sort: shallower depth first, then lexicographic, so root wins.
        paths.sort(key=lambda p: (p.count("/"), p.lower()))
        if kind in {"buf", "bazel_build"}:
            # Buf configs and BUILD files: any depth is meaningful. Cap at
            # a few to bound API usage.
            cap = MAX_SUBDIR_SAMPLES + 1
        elif kind == "bazel_workspace":
            # WORKSPACE / MODULE.bazel: only one per repo usually exists.
            cap = 2
        elif kind == "shell":
            # Only root-level shell scripts, up to 2.
            paths = [p for p in paths if "/" not in p][:2]
            cap = 2
        elif kind == "requirements":
            paths = [p for p in paths if "/" not in p][:1] or paths[:1]
            cap = 1
        else:
            # Default: always include root if present; then up to N subdirs.
            cap = MAX_SUBDIR_SAMPLES + 1
        selected.extend(paths[:cap])
    return selected


def handler_for(path: str):
    base = path.rsplit("/", 1)[-1]
    if base in CONFIG_HANDLERS:
        return CONFIG_HANDLERS[base]
    if GRADLE_RE.match(base):
        return classify_gradle
    if REQUIREMENTS_RE.match(base):
        return classify_requirements
    if CSPROJ_RE.match(base):
        return classify_csproj
    if base.endswith(".sh") or base == "Makefile":
        return classify_makefile_or_shell
    return None


# ---------------------------------------------------------------------------
# Per-repo orchestration

def analyse_repo(gh: Github, cache: Cache, repo_name: str, commit: str) -> RepoResult:
    result = RepoResult(repo_name=repo_name, commit=commit)
    try:
        tree = fetch_tree(gh, cache, repo_name, commit)
    except UnknownObjectException as e:
        result.error = f"not found: {e.data.get('message', '404')}"
        return result
    except GithubException as e:
        result.error = f"github error: {e.status} {e.data.get('message', '')}"
        return result

    result.truncated_tree = tree["truncated"]
    result.tree_size = tree["size"]
    paths = tree["paths"]

    # Tier B: filename rules (free, no extra API).
    for ev in classify_from_tree(paths):
        result.tags.add(ev.tag)
        result.evidence.append(ev)

    # Tier A: fetch build configs.
    for path in select_config_paths(paths):
        handler = handler_for(path)
        if handler is None:
            continue
        text = fetch_blob(gh, cache, repo_name, commit, path)
        if not text:
            continue
        for ev in handler(text, path):
            result.tags.add(ev.tag)
            result.evidence.append(ev)

    return result


# ---------------------------------------------------------------------------
# Metadata loading

def load_metadata(specs_root: Path) -> list[tuple[str, str, Path]]:
    out = []
    for meta_path in specs_root.glob("*/*/metadata.json"):
        try:
            data = json.loads(meta_path.read_text())
        except Exception as e:
            click.echo(f"skip {meta_path}: {e}", err=True)
            continue
        repo_name = data.get("repo_name")
        commit = data.get("commit")
        if not repo_name or not commit:
            click.echo(f"skip {meta_path}: missing repo_name/commit", err=True)
            continue
        out.append((repo_name, commit, meta_path.parent))
    out.sort(key=lambda t: t[0].lower())
    return out


# ---------------------------------------------------------------------------
# CLI

DEFAULT_SPECS_ROOT = Path(__file__).resolve().parent.parent / "protobuf-specs"
DEFAULT_OUTPUT_DIR = Path(__file__).resolve().parent / "output"
DEFAULT_CACHE_DIR = Path(__file__).resolve().parent / "pickles" / "gh_cache"


@click.command()
@click.option("--specs-root", type=click.Path(path_type=Path, exists=True, file_okay=False),
              default=DEFAULT_SPECS_ROOT, show_default=True)
@click.option("--token", envvar="GITHUB_TOKEN", default=None,
              help="GitHub token (or set $GITHUB_TOKEN). Unauthenticated limit is 60/hr.")
@click.option("--cache-dir", type=click.Path(path_type=Path),
              default=DEFAULT_CACHE_DIR, show_default=True)
@click.option("--output-json", type=click.Path(path_type=Path),
              default=DEFAULT_OUTPUT_DIR / "repo_compiler_detection.json", show_default=True)
@click.option("--output-csv", type=click.Path(path_type=Path),
              default=DEFAULT_OUTPUT_DIR / "repo_compiler_detection.csv", show_default=True)
@click.option("--only", default=None, help="Only process this repo_name (owner/name).")
@click.option("--limit", type=int, default=None, help="Stop after N repos (for testing).")
def main(specs_root: Path, token: str | None, cache_dir: Path,
         output_json: Path, output_csv: Path, only: str | None, limit: int | None):
    if not token:
        click.echo("warning: no GitHub token; rate limit will be 60 requests/hour.", err=True)
    gh = Github(auth=Auth.Token(token)) if token else Github()
    cache = Cache(cache_dir)

    repos = load_metadata(specs_root)
    if only:
        repos = [r for r in repos if r[0] == only]
        if not repos:
            click.echo(f"no metadata.json matches {only}", err=True)
            sys.exit(1)
    if limit:
        repos = repos[:limit]

    results: list[RepoResult] = []
    for i, (repo_name, commit, _local) in enumerate(repos, 1):
        click.echo(f"[{i}/{len(repos)}] {repo_name}@{commit[:8]}")
        try:
            res = analyse_repo(gh, cache, repo_name, commit)
        except Exception as e:  # noqa: BLE001 — final safety net
            res = RepoResult(repo_name=repo_name, commit=commit, error=f"unhandled: {e!r}")
        click.echo(f"   -> {res.primary} {sorted(res.tags)}")
        results.append(res)

    output_json.parent.mkdir(parents=True, exist_ok=True)
    output_json.write_text(json.dumps([r.to_dict() for r in results], indent=2))

    output_csv.parent.mkdir(parents=True, exist_ok=True)
    with output_csv.open("w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["repo_name", "commit", "primary", "compilers",
                    "multiple_compilers", "tags", "tree_size",
                    "truncated_tree", "evidence_count", "error"])
        for r in results:
            w.writerow([r.repo_name, r.commit, r.primary,
                        ";".join(r.compilers), r.multiple_compilers,
                        ";".join(sorted(r.tags)),
                        r.tree_size, r.truncated_tree, len(r.evidence), r.error or ""])

    click.echo(f"\nwrote {output_json}")
    click.echo(f"wrote {output_csv}")

    from collections import Counter
    summary = Counter(r.primary for r in results)
    click.echo("\nsummary (primary tag):")
    for tag, n in summary.most_common():
        click.echo(f"  {tag:>20s}  {n}")


if __name__ == "__main__":
    main()
