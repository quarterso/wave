"""Writes THIRD-PARTY.txt: every crate that is in a Quarter app, with its licence text.

usage: licences.py PACKAGE[,PACKAGE...] TARGET OUT
       licences.py --test

A crate that ships its licence file gives that file. A crate that ships none gives the standard text of the licence that
its Cargo.toml names, from packaging/licence-texts, with its name and authors. Where it names a choice (MIT OR
Apache-2.0), one is taken, MIT first. A crate whose licence cannot be stated that way stops the script, and nothing is
written: add the standard text of that licence to licence-texts (its SPDX name, .txt), or find the crate's own text.
A file that is too short to hold the terms of a licence, or holds only a path, is not the crate's licence. A NOTICE,
ATTRIBUTION, COPYRIGHT or PATENTS file, and the short notice of the MPL-2.0, go in beside the licence, never instead of it.
"""
import collections
import hashlib
import json
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
# The texts that are held, in the order a choice takes them.
STANDARD = ["MIT", "Apache-2.0", "BSD-3-Clause", "MPL-2.0"]
# The files a crate gives its licence in, and those that go beside it.
TERMS = ("LICENSE", "LICENCE", "COPYING", "UNLICENSE")
BESIDE = ("NOTICE", "ATTRIBUTION", "COPYRIGHT", "PATENTS", "THIRD_PARTY_NOTICES", "THIRD-PARTY-NOTICES")
NAMES = TERMS + BESIDE
# Shorter than this is no licence: the shortest in a crate of the apps is ISC, 774 characters; 0BSD and WTFPL are longer too.
SHORTEST = 400
# C sources, tables and protocol files that are compiled into the program, with terms that lie deeper in the crate than
# its own licence. A file that is not there stops the script, so a newer crate is looked at again.
BUNDLED = {
    "freetype-sys": ["freetype2/LICENSE.TXT", "freetype2/docs/FTL.TXT"],
    "regex-syntax": ["src/unicode_tables/LICENSE-UNICODE"],
    "ring": ["third_party/fiat/LICENSE"],
    "tree-sitter": ["src/unicode/LICENSE"],
    "wayland-protocols": ["protocols/COPYING"],
    "wayland-protocols-plasma": ["plasma-wayland-protocols/COPYING.LIB"],
    "zstd-sys": ["zstd/LICENSE"],
}
GPL = re.compile(r"\s*GNU (AFFERO |LESSER |LIBRARY )?(GENERAL )?PUBLIC LICENSE")


def standard_texts(folder=HERE / "licence-texts"):
    return {i: (folder / f"{i}.txt").read_text(encoding="utf-8").strip() for i in STANDARD}


def full_mpl(text):
    return "Mozilla Public License Version 2.0" in text and "1. Definitions" in text


def mpl_notice(text):
    """The few lines that put a file under the MPL-2.0 and say where its terms are. They are not the terms."""
    return "Mozilla Public License, v. 2.0" in text and not full_mpl(text)


def kind(name, text):
    """'terms' for the terms of a licence, 'beside' for what goes with them, None for nothing to give (a path)."""
    if not text or (len(text) < SHORTEST and not re.search(r"\s", text)):
        # One word: a link that was packed as text, such as ../LICENSE.
        return None
    if name.upper().startswith(BESIDE) or mpl_notice(text) or len(text) < SHORTEST:
        return "beside"
    return "terms"


def need(expr, have):
    """The licences whose texts state EXPR, from those in HAVE: all of each AND, one way through each OR.
    None when no way through is held, or EXPR is not an expression that can be read."""
    # Old Cargo.toml files write MIT/Apache-2.0 for MIT OR Apache-2.0, and some write the words in small letters.
    words = [w.upper() if w.upper() in ("AND", "OR", "WITH") else w for w in re.findall(r"[()]|[^\s()/]+|/", expr or "")]
    words = ["OR" if w == "/" else w for w in words]
    at = 0

    def one():
        nonlocal at
        if at >= len(words) or words[at] in (")", "AND", "OR", "WITH"):
            raise ValueError(expr)
        w = words[at]
        at += 1
        if w == "(":
            got = any_of()
            if at >= len(words) or words[at] != ")":
                raise ValueError(expr)
            at += 1
            return got
        if at < len(words) and words[at] == "WITH":
            # A licence with an exception: no text of an exception is held, so it cannot be stated.
            at += 2
            return None
        return [w] if w in have else None

    def all_of():
        nonlocal at
        parts = [one()]
        while at < len(words) and words[at] == "AND":
            at += 1
            parts.append(one())
        return None if None in parts else list(dict.fromkeys(i for p in parts for i in p))

    def any_of():
        nonlocal at
        ways = [all_of()]
        while at < len(words) and words[at] == "OR":
            at += 1
            ways.append(all_of())
        ways = [w for w in ways if w is not None]
        order = list(have)
        return min(ways, key=lambda w: (len(w), [order.index(i) for i in w])) if ways else None

    try:
        got = any_of()
    except ValueError:
        return None
    return got if at == len(words) else None


def reach(meta, wanted):
    """The packages that the app is built from. What only tests or builds is not in the app."""
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    todo = [next(p["id"] for p in meta["packages"] if p["name"] == w and p["source"] is None) for w in wanted]
    seen = set()
    while todo:
        one = todo.pop()
        if one in seen:
            continue
        seen.add(one)
        todo += [d["pkg"] for d in nodes[one]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    return [packages[i] for i in seen]


def own_texts(p):
    here = pathlib.Path(p["manifest_path"]).parent
    texts_in = lambda d: sorted(f for f in d.iterdir() if f.is_file() and f.name.upper().startswith(NAMES))
    files = texts_in(here)
    # Some name their text in Cargo.toml and call it something else.
    named = here / p["license_file"] if p.get("license_file") else None
    if named and named.is_file() and named.resolve() not in {f.resolve() for f in files}:
        files.append(named)
    # A crate from a repository with many of them has its licence, and the notices that go with it, at the top.
    top = next((d for d in here.parents if (d / ".git").exists() or (d / "Cargo.lock").exists()), None) if p["source"].startswith("git+") else None
    if top and top != here:
        files += [f for f in texts_in(top) if f.name not in {x.name for x in files}]
    return files


def stated(label, expr, authors, repository, have):
    """The standard texts for a part that ships none, filled in with who made it. None: it cannot be stated."""
    ids = need(expr, have)
    if ids is None:
        return None
    holders = f"the authors of {label}" + (f": {', '.join(authors)}" if authors else f" ({repository})" if repository else "")
    by = f"{', '.join(authors)}  " if authors else ""
    name = f"{label} ({expr}): the text of its licence does not come with it, so this is the standard text of {' and '.join(ids)}. {by}{repository or ''}".rstrip()
    return [(have[i].replace("<copyright holders>", holders), name) for i in ids]


def collect(meta, wanted, have):
    """Each licence text, with the parts it is for; the parts with a text of their own; those given a standard text;
    those that cannot be stated."""
    texts = collections.defaultdict(list)
    own, standard, faults = [], [], []
    for p in sorted((p for p in reach(meta, wanted) if p["source"]), key=lambda p: (p["name"], p["version"])):
        label = f"{p['name']} {p['version']}"
        terms, beside = [], []
        for f in own_texts(p):
            text = f.read_text(encoding="utf-8", errors="replace").strip()
            {"terms": terms, "beside": beside, None: []}[kind(f.name, text)].append(text)
        # "MIT OR GPL-3.0" ships both texts. We take the other one, so the GPL does not go with the app.
        if " OR " in (p["license"] or "") and need(p["license"], have) is not None:
            terms = [t for t in terms if not GPL.match(t)]
        name = f"{label} ({p['license'] or 'see its text'})"
        if terms:
            own.append(label)
            if any(mpl_notice(t) for t in beside) and not any(full_mpl(t) for t in terms):
                texts[have["MPL-2.0"]].append(f"{label} (MPL-2.0): its file holds only the notice of the MPL-2.0, so this is the standard text of it")
        else:
            got = stated(label, p["license"], p["authors"], p.get("repository"), have)
            if got is None:
                faults.append(f"{label} ({p['license'] or 'no licence named'})  {', '.join(p['authors'])}  {p.get('repository') or ''}".rstrip())
                continue
            standard.append(label)
            for text, stated_name in got:
                texts[text].append(stated_name)
        for text in terms + beside:
            texts[text].append(name)
        for rel in BUNDLED.get(p["name"], []):
            f = pathlib.Path(p["manifest_path"]).parent / rel
            if f.is_file():
                texts[f.read_text(encoding="utf-8", errors="replace").strip()].append(f"{label}, {rel} (compiled into it)")
            else:
                faults.append(f"{label}: {rel} is not there, and BUNDLED in licences.py names it")
    return texts, own, standard, faults


def without_text(meta, wanted, texts):
    """The crates of the app that no text in TEXTS is for. Counted from what is written, not from what was meant."""
    named = {n.split(" (")[0] for names in texts.values() for n in names}
    return sorted(f"{p['name']} {p['version']}" for p in reach(meta, wanted) if p["source"] and f"{p['name']} {p['version']}" not in named)


def sources(packages, have):
    """Where the source of each part under the MPL-2.0 is to be had: its section 3.2 asks that we say so."""
    return sorted(f"https://crates.io/crates/{p['name']}/{p['version']}" for p in packages
                  if p["source"] and "MPL-2.0" in (need(p["license"], have) or []))


def stop_on(faults):
    if faults:
        sys.exit(f"STOP: {len(faults)} crates ship no licence text, and name no licence that packaging/licence-texts holds"
                 " a text of. Nothing was written. Add the standard text of the licence there, or find the crate's own:\n"
                 + "\n".join(faults))


def write(out, texts, windows):
    with open(out, "w", encoding="utf-8", newline="\r\n" if windows else "\n") as f:
        f.write("This app holds work by other people. Thank you. Each part, with its licence:\n")
        for text, names in sorted(texts.items(), key=lambda t: t[1][0].lower()):
            f.write("\n" + "=" * 100 + "\n" + "\n".join(dict.fromkeys(names)) + "\n" + "-" * 100 + "\n" + text + "\n")


def main(wanted, target, out):
    meta = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target], check=True, stdout=subprocess.PIPE).stdout)
    have = standard_texts()
    wanted = wanted.split(",")
    texts, own, standard, faults = collect(meta, wanted, have)
    # What the compiler itself puts into every program.
    for text, name in stated("The Rust standard library", "MIT OR Apache-2.0", ["The Rust Project Developers"], "https://github.com/rust-lang/rust", have):
        texts[text].append(name)
    stop_on(faults)
    missing = without_text(meta, wanted, texts)
    if missing:
        sys.exit(f"STOP: {len(missing)} crates have no text in what would be written. Nothing was written:\n" + "\n".join(missing))
    kit = pathlib.Path("crates/kit/assets")
    texts[(kit / "fonts/OFL.txt").read_text(encoding="utf-8").strip()].append("Geist and Geist Mono (OFL-1.1)")
    texts[(kit / "LUCIDE-LICENSE.txt").read_text(encoding="utf-8").strip()].append("Lucide icons (ISC)")
    every = reach(meta, wanted)
    if mpl := sources(every, have):
        texts["The parts under the MPL-2.0 are used unchanged. Their source code:\n" + "\n".join(mpl)].append("Source of the MPL-2.0 parts")
    if target.endswith("windows-gnu"):
        runtime = pathlib.Path("/usr/share/doc/mingw-w64-common/copyright")
        if not runtime.is_file():
            sys.exit(f"{runtime} is missing: the licences of the Windows runtime belong to the app")
        texts[runtime.read_text(encoding="utf-8", errors="replace").strip()].append("The mingw-w64 runtime (see its text)")
    write(out, texts, "windows" in target)
    print(f"{len(every)} crates, {sum(1 for p in every if not p['source'])} of them from this repository; {len(own)} with a licence text of their own,"
          f" {len(standard)} given the standard text of their licence, {len(missing)} without a text. {len(texts)} texts")


class Tests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.dir.name)
        self.have = standard_texts()

    def tearDown(self):
        self.dir.cleanup()

    def crate(self, name, licence, authors=(), files=None, repository=None):
        d = self.root / name
        d.mkdir()
        (d / "Cargo.toml").write_text("")
        for f, text in (files or {}).items():
            (d / f).write_text(text)
        return {"id": name, "name": name, "version": "1.0.0", "source": "registry+https://github.com/rust-lang/crates.io-index",
                "manifest_path": str(d / "Cargo.toml"), "license": licence, "license_file": None, "authors": list(authors), "repository": repository}

    def meta(self, normal, dev=()):
        app = {"id": "app", "name": "app", "version": "0.1.0", "source": None, "manifest_path": str(self.root / "Cargo.toml")}
        dep = lambda p, kind: {"pkg": p["id"], "dep_kinds": [{"kind": kind}]}
        nodes = [{"id": "app", "deps": [dep(p, None) for p in normal] + [dep(p, "dev") for p in dev]}]
        nodes += [{"id": p["id"], "deps": []} for p in [*normal, *dev]]
        return {"packages": [app, *normal, *dev], "resolve": {"nodes": nodes}}

    def text_of(self, holder):
        """A licence of a crate's own: long enough to hold terms."""
        return f"Copyright (c) {holder}\n\n" + "the terms of the licence, " * 40

    def test_each_crate_carries_a_text(self):
        a = self.text_of("A")
        own = self.crate("a", "MIT", files={"LICENSE-MIT": a})
        mit = self.crate("b", "Apache-2.0 OR MIT", ["Bea <bea@example.com>"])
        apache = self.crate("c", "Apache-2.0", repository="https://example.com/c")
        # Only for tests: a licence with no text held would stop the script, so it is not in the app.
        test_only = self.crate("d", "Zlib")
        texts, mine, standard, faults = collect(self.meta([own, mit, apache], [test_only]), ["app"], self.have)
        self.assertEqual((mine, standard, faults), (["a 1.0.0"], ["b 1.0.0", "c 1.0.0"], []))
        self.assertEqual(texts[a.strip()], ["a 1.0.0 (MIT)"])
        b = next(t for t, n in texts.items() if n[0].startswith("b 1.0.0"))
        self.assertTrue(b.startswith("MIT License\n\nCopyright (c) the authors of b 1.0.0: Bea <bea@example.com>\n\nPermission is hereby granted"))
        self.assertIn("standard text of MIT. Bea <bea@example.com>", texts[b][0])
        self.assertEqual(texts[self.have["Apache-2.0"]], ["c 1.0.0 (Apache-2.0): the text of its licence does not come with it, so this is the standard text of Apache-2.0. https://example.com/c"])
        self.assertFalse(any("d 1.0.0" in n for names in texts.values() for n in names))

    def test_what_cannot_be_stated_stops_it(self):
        bad = [self.crate("e", "Zlib", ["Eve"]), self.crate("f", None), self.crate("g", "Apache-2.0 WITH LLVM-exception"),
               # A NOTICE is not a licence: with it alone, and no licence named, nothing can be stated.
               self.crate("h", None, files={"NOTICE": "H\nCopyright 2020 The H Authors. This product includes software developed at H."})]
        texts, mine, standard, faults = collect(self.meta(bad), ["app"], self.have)
        self.assertEqual(faults, ["e 1.0.0 (Zlib)  Eve", "f 1.0.0 (no licence named)", "g 1.0.0 (Apache-2.0 WITH LLVM-exception)", "h 1.0.0 (no licence named)"])
        self.assertEqual((dict(texts), mine, standard), ({}, [], []))
        # main stops on them, loudly and before it writes anything.
        with self.assertRaises(SystemExit) as stopped:
            stop_on(faults)
        self.assertTrue(str(stopped.exception.code).startswith("STOP: 4 crates ship no licence text"))
        self.assertIn("\ne 1.0.0 (Zlib)  Eve\n", str(stopped.exception.code))
        stop_on([])

    def test_a_path_or_a_short_note_is_not_a_licence(self):
        # plotters 0.3.7 ships a LICENSE that holds only "../LICENSE": a link, packed as text.
        plotters = self.crate("plotters", "MIT", ["Hao Hou <haohou302@gmail.com>"], files={"LICENSE": "../LICENSE"})
        # typenum ships a LICENSE of one line beside its two licences; BurntSushi's crates a COPYING of two sentences.
        t = self.text_of("T")
        typenum = self.crate("t", "MIT OR Apache-2.0", files={"LICENSE": "MIT OR Apache-2.0\n", "LICENSE-MIT": t})
        note = "This project is dual-licensed under the Unlicense and MIT licenses.\n\nYou may use this code under the terms of either license."
        only_note = self.crate("n", "Unlicense OR MIT", ["Nan"], files={"COPYING": note})
        texts, mine, standard, faults = collect(self.meta([plotters, typenum, only_note]), ["app"], self.have)
        self.assertEqual((mine, standard, faults), (["t 1.0.0"], ["n 1.0.0", "plotters 1.0.0"], []))
        self.assertNotIn("../LICENSE", texts)
        p = next(t for t, n in texts.items() if n[0].startswith("plotters 1.0.0"))
        self.assertTrue(p.startswith("MIT License\n\nCopyright (c) the authors of plotters 1.0.0: Hao Hou <haohou302@gmail.com>\n\nPermission"))
        # A short note stays, beside a licence: the crate's own, or the standard text.
        self.assertEqual(texts["MIT OR Apache-2.0"], ["t 1.0.0 (MIT OR Apache-2.0)"])
        self.assertEqual(texts[t.strip()], ["t 1.0.0 (MIT OR Apache-2.0)"])
        self.assertEqual(texts[note], ["n 1.0.0 (Unlicense OR MIT)"])
        self.assertTrue(any(n.startswith("n 1.0.0 (Unlicense OR MIT): the text of its licence") for n in texts[next(x for x in texts if x.startswith("MIT License\n\nCopyright (c) the authors of n 1.0.0"))]))
        for nothing in ["../LICENSE", "..\\LICENSE", "LICENSE-MIT", ""]:
            self.assertIsNone(kind("LICENSE", nothing), nothing)
        self.assertEqual(kind("LICENSE", note), "beside")
        self.assertEqual(kind("LICENSE", t.strip()), "terms")

    def test_a_notice_goes_beside_the_licence_never_instead(self):
        notice = "X\nCopyright 2020 The X Authors\n\nThis product includes software developed at X."
        x = self.crate("x", "Apache-2.0", files={"NOTICE.txt": notice})
        y_text, y_copyright = self.text_of("Y"), "Copyrights in the Y project are retained by their contributors."
        y = self.crate("y", "MIT OR Apache-2.0", files={"LICENSE-MIT": y_text, "COPYRIGHT": y_copyright})
        z_text, z_patents = self.text_of("Z"), "Z Patent License 1.0\n\n" + "a grant of patents, " * 40
        z = self.crate("z", "BSD-2-Clause", files={"LICENSE": z_text, "PATENTS": z_patents})
        texts, mine, standard, faults = collect(self.meta([x, y, z]), ["app"], self.have)
        self.assertEqual((mine, standard, faults), (["y 1.0.0", "z 1.0.0"], ["x 1.0.0"], []))
        self.assertEqual(texts[notice], ["x 1.0.0 (Apache-2.0)"])
        self.assertEqual(texts[self.have["Apache-2.0"]], ["x 1.0.0 (Apache-2.0): the text of its licence does not come with it, so this is the standard text of Apache-2.0."])
        self.assertEqual((texts[y_text.strip()], texts[y_copyright]), (["y 1.0.0 (MIT OR Apache-2.0)"], ["y 1.0.0 (MIT OR Apache-2.0)"]))
        self.assertEqual((texts[z_text.strip()], texts[z_patents.strip()]), (["z 1.0.0 (BSD-2-Clause)"], ["z 1.0.0 (BSD-2-Clause)"]))

    def test_the_notice_of_the_mpl_brings_its_terms(self):
        # serialport 4.10.1 ships only these two lines, in LICENSE.txt.
        notice = ("This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of\n"
                  "the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.")
        s = self.crate("s", "MPL-2.0", ["Sam <sam@example.com>"], files={"LICENSE.txt": notice})
        m = self.crate("m", "MIT AND MPL-2.0", files={"LICENSE-MIT": self.text_of("M"), "LICENSE-MPL": notice})
        f = self.crate("f", "MPL-2.0", files={"LICENSE": self.have["MPL-2.0"]})
        texts, mine, standard, faults = collect(self.meta([s, m, f]), ["app"], self.have)
        self.assertEqual((mine, standard, faults), (["f 1.0.0", "m 1.0.0"], ["s 1.0.0"], []))
        self.assertEqual(texts[notice], ["m 1.0.0 (MIT AND MPL-2.0)", "s 1.0.0 (MPL-2.0)"])
        self.assertEqual(texts[self.have["MPL-2.0"]], [
            "f 1.0.0 (MPL-2.0)",
            "m 1.0.0 (MPL-2.0): its file holds only the notice of the MPL-2.0, so this is the standard text of it",
            "s 1.0.0 (MPL-2.0): the text of its licence does not come with it, so this is the standard text of MPL-2.0. Sam <sam@example.com>"])
        # However long the file, the notice is not the terms; the full text is.
        self.assertEqual(kind("LICENSE", notice + "\n\n" + "more words, " * 50), "beside")
        self.assertEqual(kind("LICENSE", self.have["MPL-2.0"]), "terms")

    def test_bsd_is_given_the_authors_of_the_crate(self):
        # alloc-stdlib 0.2.4 (in Entropy, through brotli and parquet) ships no licence file.
        a = self.crate("alloc-stdlib", "BSD-3-Clause", ["Daniel Reiter Horn <danielrh@dropbox.com>"])
        texts, mine, standard, faults = collect(self.meta([a]), ["app"], self.have)
        self.assertEqual((standard, faults), (["alloc-stdlib 1.0.0"], []))
        (text,) = texts
        self.assertTrue(text.startswith("Copyright (c) the authors of alloc-stdlib 1.0.0: Daniel Reiter Horn <danielrh@dropbox.com>\n\nRedistribution and use"))
        self.assertNotIn("Lovecruft", text)

    def test_of_a_choice_with_the_gpl_the_other_text_is_taken(self):
        gpl = "                    GNU GENERAL PUBLIC LICENSE\n" + "the terms, " * 60
        mit = self.text_of("U")
        u = self.crate("u", "MIT OR GPL-3.0-only", files={"LICENSE-GPL3": gpl, "LICENSE-MIT": mit})
        only = self.crate("v", "Apache-2.0 OR GPL-2.0-only", files={"LICENSE-GPL": gpl})
        texts, mine, standard, faults = collect(self.meta([u, only]), ["app"], self.have)
        self.assertEqual((mine, standard, faults), (["u 1.0.0"], ["v 1.0.0"], []))
        self.assertFalse(any(GPL.match(t) for t in texts))
        self.assertIn(self.have["Apache-2.0"], texts)

    def test_what_is_compiled_in_brings_its_terms_or_stops(self):
        z = self.crate("zstd-sys", "MIT", files={"LICENSE": self.text_of("Z")})
        self.assertEqual(len(collect(self.meta([z]), ["app"], self.have)[3]), 1)
        (self.root / "zstd-sys" / "zstd").mkdir()
        (self.root / "zstd-sys" / "zstd" / "LICENSE").write_text(self.text_of("Meta"))
        texts, _, _, faults = collect(self.meta([z]), ["app"], self.have)
        self.assertEqual(faults, [])
        self.assertEqual(texts[self.text_of("Meta").strip()], ["zstd-sys 1.0.0, zstd/LICENSE (compiled into it)"])

    def test_the_source_of_the_mpl_parts_is_named(self):
        parts = [self.crate("s", "MPL-2.0"), self.crate("t", "MPL-2.0 OR MIT")]
        self.assertEqual(sources(parts, self.have), ["https://crates.io/crates/s/1.0.0"])

    def test_the_count_without_a_text_is_measured(self):
        a, b = self.crate("a", "MIT", files={"LICENSE": self.text_of("A")}), self.crate("b", "MIT")
        meta = self.meta([a, b])
        texts = collect(meta, ["app"], self.have)[0]
        self.assertEqual(without_text(meta, ["app"], texts), [])
        del texts[next(t for t, n in texts.items() if n[0].startswith("b 1.0.0"))]
        self.assertEqual(without_text(meta, ["app"], texts), ["b 1.0.0"])

    def test_expressions(self):
        h = self.have
        self.assertEqual(need("MIT/Apache-2.0", h), ["MIT"])
        self.assertEqual(need("Apache-2.0 / MIT", h), ["MIT"])
        self.assertEqual(need("MIT or Apache-2.0", h), ["MIT"])
        self.assertEqual(need("Zlib OR Apache-2.0 OR MIT", h), ["MIT"])
        self.assertEqual(need("Apache-2.0", h), ["Apache-2.0"])
        self.assertEqual(need("BSD-3-Clause OR Apache-2.0", h), ["Apache-2.0"])
        self.assertEqual(need("Apache-2.0 AND MIT", h), ["Apache-2.0", "MIT"])
        self.assertEqual(need("(Apache-2.0 OR MIT) AND (MIT OR Zlib)", h), ["MIT"])
        self.assertEqual(need("BSD-3-Clause", h), ["BSD-3-Clause"])
        self.assertEqual(need("BSD-3-Clause AND MIT", h), ["BSD-3-Clause", "MIT"])
        self.assertEqual(need("MPL-2.0", h), ["MPL-2.0"])
        self.assertEqual(need("MPL-2.0 OR MIT", h), ["MIT"])
        for never in ["(MIT OR Apache-2.0) AND Unicode-3.0", "Zlib", "Apache-2.0 WITH LLVM-exception", "MIT AND (", "MIT Apache-2.0", "OR MIT", "", None]:
            self.assertIsNone(need(never, h), never)

    def test_the_standard_texts_are_the_ones_crates_ship(self):
        # The sums are of the texts with their spaces made one, without the title and the copyright line. Of the crates
        # Kernel was built from on 2026-12-22, 199 ship exactly this Apache-2.0 text and 277 this MIT text.
        one = lambda t: re.sub(r"\s+", " ", t).strip()
        self.assertTrue(hashlib.sha256(one(self.have["Apache-2.0"]).encode()).hexdigest().startswith("0ffddef9e48f8a09"))
        mit = [line for line in self.have["MIT"].splitlines() if not line.startswith(("MIT License", "Copyright"))]
        self.assertTrue(hashlib.sha256(one("\n".join(mit)).encode()).hexdigest().startswith("fe2a9817987f862e"))
        self.assertIn("Copyright (c) <copyright holders>", self.have["MIT"])
        # The other two are copied exactly from a crate in the cargo registry of 2026-12-22. BSD-3-Clause is the LICENSE
        # of subtle 2.6.1 (curve25519-dalek and ed25519-dalek ship the same words), with its two lines of copyright made
        # the one that is filled in. No crate of the apps ships the whole MPL-2.0: it is the LICENSE.txt of option-ext 0.2.0.
        raw = lambda i: (HERE / "licence-texts" / f"{i}.txt").read_bytes()
        sha = lambda b: hashlib.sha256(b).hexdigest()
        self.assertEqual(sha(raw("BSD-3-Clause")), "88f280530c665e178b26a8a355f586e098b41d0f9759e8efde04381e74b894e5")
        subtle = raw("BSD-3-Clause").replace(b"Copyright (c) <copyright holders>\n", b"Copyright (c) 2016-2017 Isis Agora Lovecruft, Henry de Valence."
                                             b" All rights reserved.\nCopyright (c) 2016-2024 Isis Agora Lovecruft. All rights reserved.\n")
        self.assertEqual(sha(subtle), "d1fc1bc0d155df60b2e7705b6b2ae02a05c96f948e1cec6e2fb86360b09f346b")
        self.assertEqual(sha(raw("MPL-2.0")), "66a3107d5ad6a058aab753eaac2047ccb2ed0e39465dd0fe5844da3e300d5172")
        self.assertTrue(full_mpl(self.have["MPL-2.0"]))

    def test_the_file_has_the_line_ends_of_its_system(self):
        out = self.root / "out.txt"
        write(out, {"text": ["x 1.0"]}, True)
        self.assertEqual(out.read_bytes(), ("This app holds work by other people. Thank you. Each part, with its licence:\n\n" + "=" * 100 + "\nx 1.0\n" + "-" * 100 + "\ntext\n").replace("\n", "\r\n").encode())


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        unittest.main(argv=[sys.argv[0]])
    elif len(sys.argv) == 4:
        main(*sys.argv[1:4])
    else:
        sys.exit(__doc__)
