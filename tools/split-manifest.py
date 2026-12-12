#!/usr/bin/env python3
"""Give a split repository's manifest the dependencies its crate really has here (called by tools/sync-github).

    split-manifest.py <manifest here> <manifest in the split repository, rewritten in place> <repository>

The split repository's manifest keeps its own [package], [[bin]], [patch] and so on; only [dependencies] is replaced.
A path dependency stays as it is here (sync-github then turns it into a git one), except a crate that lives in the same
repository: there the split manifest's own line is kept, since its path differs.
"""
import re
import sys

SECTION = re.compile(r'^\[dependencies\]\n.*?(?=^\[|^# \[|\Z)', re.M | re.S)
LINE = re.compile(r'^([A-Za-z0-9_-]+)\s*=', re.M)
# crates that must be patched to build (the copies live in the memrium repository's vendor/)
PATCH = '\n[patch.crates-io]\n' + ''.join(f'{c} = {{ git = "https://github.com/Supchik22/memrium" }}\n' for c in ('vello_api', 'vello_common', 'vello_cpu'))
SAME_REPOSITORY = {'memrium-web': ['memrium-web-core']}


def main(source, target, repo):
    here = SECTION.search(open(source).read())
    text = open(target).read()
    there = SECTION.search(text)
    if not here or not there:
        sys.exit(f'{repo}: no [dependencies] in {source if not here else target}')
    block = here.group(0).rstrip('\n') + '\n'
    for name in SAME_REPOSITORY.get(repo, []):
        own = re.search(rf'^{name}\s*=.*$', there.group(0), re.M)
        if own:
            block = re.sub(rf'^{name}\s*=.*$', lambda _: own.group(0), block, flags=re.M)
    rest = text[there.end():]
    text = text[:there.start()] + block + ('\n' + rest if rest else '')
    needs_patch = {'memrium-core', 'memrium-de'} & set(LINE.findall(block)) or repo == 'memrium-core'
    if needs_patch and '[patch.crates-io]' not in text:
        text = text.rstrip('\n') + '\n' + PATCH
    open(target, 'w').write(text)


if __name__ == '__main__':
    main(*sys.argv[1:4])
