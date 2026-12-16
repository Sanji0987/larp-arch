"""Keep only the scan hits that sit on lines added between two revisions.

Usage: python3 -I added_lines.py <repo> <old-rev> <new-rev> <hits.tsv> <out.tsv>

<hits.tsv> is scan.py's output for the new revision. Reviewing a sync then
means reading the hits on lines it added, not the whole tree again.
"""
import collections
import re
import subprocess
import sys

repo, old, new, hits, out = sys.argv[1:6]
diff = subprocess.run(['git', '-C', repo, 'diff', '-U0', old, new],
                      capture_output=True, text=True, check=True).stdout
added = collections.defaultdict(set)
path = None
for line in diff.split('\n'):
    if line.startswith('+++ '):
        path = line[6:] if line.startswith('+++ b/') else None
    m = re.match(r'@@ -\S+ \+(\d+)(?:,(\d+))? @@', line)
    if m and path:
        start, count = int(m.group(1)), int(m.group(2) or 1)
        added[path].update(range(start, start + count))
kept = 0
with open(out, 'w') as o:
    for line in open(hits):
        if not line.strip() or line.startswith(('HOST', '##')):
            continue
        kind, where, text = line.rstrip('\n').split('\t', 2)
        name, number = where.rsplit(':', 1)
        if int(number) in added.get(name, ()):
            o.write(line)
            kept += 1
print('hits on added lines:', kept)
