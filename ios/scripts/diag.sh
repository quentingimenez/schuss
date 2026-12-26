#!/usr/bin/env bash
# MEASUREMENT ONLY, never merged: starts the simulator without any app of ours, and prints which
# processes use the processor in each minute, next to the time that Settings takes to launch.
set -uo pipefail
udid=$(xcrun simctl list devices available -j | python3 -c '
import json, os, sys
os_ = "iOS-" + os.environ["SIMULATOR_OS"].replace(".", "-")
for runtime, devices in json.load(sys.stdin)["devices"].items():
    if runtime.endswith(os_):
        for d in devices:
            if d["name"] == os.environ["SIMULATOR"]:
                print(d["udid"]); sys.exit()')
start=$SECONDS
say() { echo "diag t=$((SECONDS - start)) $*"; }
snap() { ps -axww -o pid=,time=,rss=,command= > "$1"; }
sim() { xcrun simctl spawn "$udid" "$@"; }
off() {
  sim launchctl disable "system/$1"; say "disable $1: $?"
  sim launchctl bootout "system/$1"; say "bootout $1: $?"
}
xcrun simctl boot "$udid"
for i in $(seq 1 60); do sim launchctl list > /tmp/list 2>/dev/null && [ "$(wc -l < /tmp/list)" -gt 50 ] && break; sleep 1; done
say "launchd answers, $(wc -l < /tmp/list) jobs: $(grep -iE "poster|wallpaper" /tmp/list | tr '\n\t' '; ')"
off com.apple.PosterBoard
if [ "${VARIANT%-*}" = all ]; then off com.apple.apsd; off com.apple.diagnosticd; fi
xcrun simctl bootstatus "$udid" -b > /dev/null; say "booted"
sim launchctl list > /tmp/list; say "jobs now: $(grep -iE "poster|wallpaper|apsd|diagnosticd" /tmp/list | tr '\n\t' '; ')"
ps -axww -o pid=,ppid=,command= | grep -iE "poster" | grep -v grep | cut -c1-260 | sed 's/^/diag ps /'
(
  while [ $((SECONDS - start)) -lt 780 ]; do
    before=$SECONDS
    xcrun simctl launch "$udid" com.apple.Preferences > /dev/null 2>&1
    took=$((SECONDS - before))
    [ "$took" -gt 5 ] && say "LAUNCH from $((before - start)) took $took s"
    xcrun simctl terminate "$udid" com.apple.Preferences > /dev/null 2>&1
    sleep 8
  done
) &
snap /tmp/a; last=$SECONDS
while [ $((SECONDS - start)) -lt 780 ]; do
  sleep 60
  snap /tmp/b; now=$SECONDS
  say "window $((now - last)) s, load $(sysctl -n vm.loadavg), $(memory_pressure -Q | tail -1), $(sysctl -n vm.swapusage)"
  python3 - "$((now - last))" <<'PY'
import collections, re, sys
def read(path):
    out = {}
    for line in open(path, errors="replace"):
        pid, time, rss, command = line.split(None, 3)
        s = 0.0
        for part in time.replace("-", ":").split(":"): s = s * 60 + float(part)
        out[pid] = (s, int(rss), command.strip())
    return out
a, b = read("/tmp/a"), read("/tmp/b")
used, rss = collections.Counter(), collections.Counter()
for pid, (s, r, command) in b.items():
    exe = re.split(r" (?=-|/)", command)[0]
    name = exe.rsplit("/", 1)[-1][:34] + (" [sim]" if "CoreSimulator" in exe or "RuntimeRoot" in exe else "")
    used[name] += s - (a[pid][0] if pid in a and a[pid][2] == command else 0)
    rss[name] += r
total = sum(used.values())
print("diag cpu total %.0f s of %d; " % (total, 3 * int(sys.argv[1])) + ", ".join("%s %.0f" % x for x in used.most_common(11)))
print("diag rss MB " + ", ".join("%s %d" % (n, k // 1024) for n, k in rss.most_common(6)))
PY
  say "posters: $(ps -axww -o command= | grep -iE "poster" | grep -v grep | sed -E "s/ .*//; s#.*/##" | sort | uniq -c | tr -s " \n" " ")"
  mv /tmp/b /tmp/a; last=$now
done
wait
say end
