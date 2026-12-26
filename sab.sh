sim=ios/scripts/simulator.sh; t=ios/scripts/test.sh
cp $sim /tmp/sim.ok; cp $t /tmp/t.ok
go() { # name file sed-expression
  cp /tmp/sim.ok $sim; cp /tmp/t.ok $t; sed -i "$3" "$2"
  if cmp -s $sim /tmp/sim.ok && cmp -s $t /tmp/t.ok; then echo "NOT APPLIED $1"; return; fi
  n=$(timeout 60 cargo test -q -p xtask --locked --test ios_simulator 2>&1 | grep -E "^    [a-z_]+$" | sort -u | tr -s ' \n' ' ')
  echo "$1 => ${n:-SURVIVED}"
}
go "fast is 6 s" $sim 's/-le 5 \]/-le 6 ]/'
go "fast is 4 s" $sim 's/-le 5 \]/-le 4 ]/'
go "two launches are enough" $sim 's/"$fast" -eq 3/"$fast" -eq 2/'
go "a slow launch does not reset" $sim 's/else fast=0; fi/fi/'
go "a failed launch counts" $sim 's/else launched=no; fi/else launched=yes; fi/'
go "limit 481" $sim 's/-ge 480/-ge 481/'
go "limit 479" $sim 's/-ge 480/-ge 479/'
go "any iOS" $sim 's/\[ "$os" = "-- iOS ${SIMULATOR_OS} --" \] \&\& //'
go "longer names" $sim 's/^line="^ +${SIMULATOR} /line="^ +${SIMULATOR}.* /'
go "not started" $sim '/^xcrun simctl bootstatus/d'
go "launch noise on stdout" $sim 's/^echo "$udid"/echo "x $udid"/'
go "missing simulator accepted" $sim 's/^  exit 1$/  exit 0/'
go "no wait in test.sh" $t 's/^udid=.*/udid=05C22DCA-6EC8-42A1-8643-809849D2E8EC/'
go "unit tests first" $t 's/in SchussUITests SchussTests/in SchussTests SchussUITests/'
go "unit target dropped" $t 's/in SchussUITests SchussTests/in SchussUITests/'
go "red hidden" $t 's/^exit "$code"/exit 0/'
go "stops at the first red" $t 's/ || code=$?//'
go "lists not checked" $t 's/^  exit 1$/  true/'
go "simulator left on" $t '/simctl shutdown/d'
for s in PosterBoard apsd diagnosticd; do go "$s left on" $sim "s/ com.apple.$s//"; done
go "not disabled" $sim '/launchctl disable/d'
go "not stopped" $sim '/launchctl bootout/d'
go "service on is silent" $sim 's/ || say "$service stays on"/ || true/'
go "service on is fatal" $sim 's/ || say "$service stays on"//'
go "bootout may not fail" $sim '/launchctl bootout/s/ || true//'
go "disable talks" $sim '/launchctl disable/s/ >&2//'
go "bootout talks" $sim '/launchctl bootout/s/ >&2//'
go "services in the limit" $sim '/^start=/d;s/^for service in/start=$(date +%s)\n&/'
go "stop not timed" $sim '/^  now=/d;s/^  xcrun simctl terminate/  now=$(date +%s)\n&/'
cp /tmp/sim.ok $sim; cp /tmp/t.ok $t
