# security-scan

Two small scripts used to review this fork and every upstream sync for malicious code.

```sh
# the whole tree
python3 -I tools/security-scan/scan.py . '' hits.tsv
# only what a sync added (files it changed, hits on added lines)
git diff --name-only --diff-filter=AM OLD NEW > files.txt
python3 -I tools/security-scan/scan.py . files.txt all-hits.tsv
python3 -I tools/security-scan/added_lines.py . OLD NEW all-hits.tsv new-hits.tsv
```

Read every hit in context. Expected ones: the build scripts start `dxc` (the shader compiler) and `git`, tests start
their own binary again, the layer starts threads. Anything that downloads, runs a shell, writes autostart
entries, reads browser or chat data, or decodes long encoded strings needs an explanation before you build.
