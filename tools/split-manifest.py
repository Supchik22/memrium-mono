#!/usr/bin/env python3
"""Give a split repository's manifest the dependencies its crate really has here (called by tools/sync-github).

    split-manifest.py <manifest here> <manifest in the split repository, rewritten in place> <repository>

The split repository's manifest keeps its own [package], [[bin]], [patch] and so on; the dependency and feature sections are replaced.
A path dependency stays as it is here (sync-github then turns it into a git one), except a crate that lives in the same
repository: there the split manifest's own line is kept, since its path differs.
"""
import re
import sys

# the sections that say what the crate is built from: taken from here, whatever the split manifest says
TAKEN = re.compile(r'(dependencies|dev-dependencies|build-dependencies|features|target\..*dependencies)$')
LINE = re.compile(r'^([A-Za-z0-9_-]+)\s*=', re.M)
# crates that must be patched to build (the copies live in the memrium repository's vendor/)
PATCH = '\n[patch.crates-io]\n' + ''.join(f'{c} = {{ git = "https://github.com/Supchik22/memrium" }}\n' for c in ('vello_api', 'vello_common', 'vello_cpu'))
SAME_REPOSITORY = {
    'memrium-web': ['memrium-web-core', 'plumule'],
    'chebrium': ['memrium-markdown'],
    'memrium-core': ['biformis', 'sommerso-engine'],
    'memrium-maps': ['memrium-mapview'],
}


def sections(text):
    """[(name, text)]: the part before the first section has no name; comments above a header go with that section."""
    out, name, lines = [], '', []
    for line in text.splitlines(keepends=True):
        header = re.match(r'^\[+([^\]]+(?:\][^\]]*)?)\]+\s*$', line)
        if header:
            above = []
            while lines and lines[-1].startswith('#'):
                above.insert(0, lines.pop())
            out.append((name, ''.join(lines)))
            name, lines = header.group(1), above
        lines.append(line)
    out.append((name, ''.join(lines)))
    return out


def main(source, target, repo):
    here = [(n, s.strip('\n') + '\n') for n, s in sections(open(source).read()) if TAKEN.match(n)]
    there = sections(open(target).read())
    if not any(n == 'dependencies' for n, _ in here) or not any(n == 'dependencies' for n, _ in there):
        sys.exit(f'{repo}: no [dependencies] in {source} or {target}')
    old = ''.join(s for n, s in there if n == 'dependencies')
    block = '\n'.join(s for _, s in here)
    for name in SAME_REPOSITORY.get(repo, []):
        own = re.search(rf'^{name}\s*=.*$', old, re.M)
        if own:
            block = re.sub(rf'^{name}\s*=.*$', lambda _: own.group(0), block, flags=re.M)
    out, placed = [], False
    for n, s in there:
        if not TAKEN.match(n):
            out.append(s.strip('\n') + '\n')
        elif not placed:
            out.append(block)
            placed = True
    text = '\n'.join(s for s in out if s.strip())
    needs_patch = {'memrium-core', 'memrium-de', 'memrium-quicklook'} & set(LINE.findall(block)) or repo == 'memrium-core'
    if needs_patch and '[patch.crates-io]' not in text:
        text = text.rstrip('\n') + '\n' + PATCH
    open(target, 'w').write(text)


if __name__ == '__main__':
    main(*sys.argv[1:4])
