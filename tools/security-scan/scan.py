"""Pattern scan of a git checkout for code that malware tends to need.

Usage: python3 -I scan.py <repo> [<file list or ''>] [<out.tsv>]

Prints, per category (network, process start, obfuscation, persistence,
credential theft, defense evasion, injection, miners, droppers), how many lines
match, and writes every hit to <out.tsv>. A hit is a line to read in context,
not a verdict: a build script starting the shader compiler is a PROC hit too.
Pass a file list (one path per line) to scan only those files, for example the
files a sync changed; added_lines.py keeps only the hits on added lines.
"""
import sys, re, os, subprocess, collections
repo = sys.argv[1]; only = set(open(sys.argv[2]).read().split('\n')) if len(sys.argv)>2 and sys.argv[2] else None
P = {
 'NET':     r'\b(TcpStream|UdpSocket|TcpListener|std::net|reqwest|ureq|hyper::|WinHttp\w*|Internet(Open|Connect|ReadFile)\w*|HttpOpenRequest|URLDownloadToFile|WSAStartup|getaddrinfo|WebClient|HttpClient|DownloadString|DownloadFile|Invoke-WebRequest|Invoke-RestMethod|urllib|requests\.(get|post)|http\.client|XMLHttpRequest|WebSocket|curl\s|wget\s|fetch\()',
 'PROC':    r'(Command::new|CreateProcess\w*|ShellExecute\w*|WinExec|\bsystem\(|popen|subprocess\.|os\.system|Process\.Start|Start-Process|child_process|\bexecSync|\bspawn\(|cmd(\.exe)?\s+/c|powershell(\.exe)?\s|bash\s+-c|sh\s+-c|Runtime\.exec)',
 'OBF':     r'(FromBase64String|b64decode|base64\s*-d|atob\(|-e(nc|ncodedcommand)\s+[A-Za-z0-9+/=]{20,}|eval\s*\(|Invoke-Expression|\biex\b|marshal\.loads|zlib\.decompress|exec\(compile|String\.fromCharCode|\\x[0-9a-fA-F]{2}(\\x[0-9a-fA-F]{2}){24,}|[A-Za-z0-9+/]{160,}={0,2})',
 'PERSIST': r'(CurrentVersion\\\\?Run|RunOnce|schtasks|Register-ScheduledTask|\\\\Startup\\\\|autostart|systemctl\s+(--user\s+)?enable|crontab|\.bashrc|\.zshrc|\.bash_profile|LaunchAgents|RegSetValue\w*|RegCreateKey\w*|Registry::|New-ItemProperty|Set-ItemProperty\s+.*HK)',
 'CRED':    r'(\.ssh/|id_rsa|id_ed25519|Login Data|Local State|Web Data|discord(app)?\.com/api|leveldb|metamask|exodus|electrum|keychain|\.aws/|\.git-credentials|ssfn|loginusers\.vdf|\btdata\b|Cookies\b|webhook)',
 'DEFENSE': r'(Add-MpPreference|Set-MpPreference|ExclusionPath|DisableRealtimeMonitoring|AmsiScanBuffer|amsi\.dll|IsDebuggerPresent|CheckRemoteDebuggerPresent|requireAdministrator|-Verb\s+RunAs|runas\s|bcdedit|vssadmin|wevtutil\s+cl|Set-ExecutionPolicy)',
 'INJECT':  r'(CreateRemoteThread|WriteProcessMemory|VirtualAllocEx|NtCreateThreadEx|QueueUserAPC|SetWindowsHookEx|NtUnmapViewOfSection|SetThreadContext)',
 'MINER':   r'(xmrig|stratum\+tcp|monero|coinhive|nicehash|cryptonight|\bbc1[a-z0-9]{25,}|\b0x[a-fA-F0-9]{40}\b)',
 'DROPPER': r'(\biex\s*\(|\b(irm|iwr|invoke-restmethod|invoke-webrequest)\b.{0,120}(\||iex|invoke-expression|scriptblock)|\b(downloadstring|downloadfile)\s*\(|certutil(\.exe)?\s+[^\n]*-urlcache|bitsadmin(\.exe)?\s+[^\n]*/transfer|mshta(\.exe)?\s+https?:|\b(curl|wget)\b[^\n|]*\|\s*(ba)?sh\b|syscache|cache\.\{1\}bs)',
}
R = {k: re.compile(v, re.I) for k,v in P.items()}
URL = re.compile(r'https?://([A-Za-z0-9.-]+)', re.I)
files = subprocess.run(['git','-C',repo,'ls-files'],capture_output=True,text=True).stdout.split('\n')
hits = collections.defaultdict(list); hosts = collections.Counter(); nlines=0; nfiles=0
for f in files:
    if not f or (only is not None and f not in only): continue
    p = os.path.join(repo,f)
    try: data = open(p,'rb').read()
    except Exception: continue
    if b'\0' in data[:8192]: continue
    nfiles+=1
    for i,line in enumerate(data.decode('utf-8','replace').split('\n'),1):
        nlines+=1
        for h in URL.findall(line): hosts[h.lower()]+=1
        if f.endswith(('.hlsl','.hlsli')): continue
        for k,r in R.items():
            if r.search(line): hits[k].append((f,i,line.strip()[:200]))
print(f"## {repo}: scanned {nfiles} text files, {nlines} lines")
for k in P:
    print(f"{k}: {len(hits[k])} hits in {len(set(h[0] for h in hits[k]))} files")
out = sys.argv[3] if len(sys.argv)>3 else None
if out:
    with open(out,'w') as o:
        for k in P:
            for f,i,l in hits[k]: o.write(f"{k}\t{f}:{i}\t{l}\n")
        o.write("\n## URL hosts\n")
        for h,c in hosts.most_common(): o.write(f"HOST\t{c}\t{h}\n")
