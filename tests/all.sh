#!/bin/sh
cd "$(dirname "$0")/.." || exit 1

cargo build --release || exit 1
rm -f run/*.txt
for test in "basics 0" "basics 1" "basics 2" "combat 0" "combat 1" "worlds" "brewing" "rides 0" "rides 1" "creatures 0" "creatures 1" "commands" "crafts" "places" "pistons" "nights" "plugins" "old 1.7.10" "old 1.7.5" "old 1.6.4" "old 1.6.2" "old 1.6.1" "old 1.5.2" "old 1.5.1" "old 1.4.7" "old 1.4.5" "old 1.4.3" "old 1.4.2" "old 1.3.2" "old 1.2.5" "old 1.2.3" "old 1.1" "old 1.0" "old b1.8.1" "old b1.7.3" "old_play 0" "old_play 1" "old_play 2" "old_play 3" "old_play 4" "old_play 5" "old_play 6" "old_play 7" "old_play 8" "old_play 9" "old_play 10" "old_play 11" "old_play 12" "old_play 13" "old_play 14" "old_play 15" "old_play 16" "old_play 17" "old_play 18" "old_play 19" "old_play 20" "old_play 21" "old_play 22" "old_play 23" "old_play 24" "old_play 25" "old_play 26" "old_play 27" "four 1.4.7" "four 1.4.5" "four 1.4.2" "four 1.3.2" "four 1.2.5" "four 1.2.3" "four 1.1" "four 1.0" "four b1.8.1" "four b1.7.3" "first 1.1" "first 1.0" "first b1.8.1" "first b1.7.3" "beta 1.0" "beta b1.8.1" "beta b1.7.3" "early b1.8.1 1" "early b1.7.3 0" "early b1.7.3 1"; do
    node tests/${test%% *}.mjs ${test#* } > "run/$test.txt" 2>&1 &
done
wait

grep -hE '^(ok|FAIL)' run/*.txt | sort | uniq -c
! grep -q '^FAIL' run/*.txt
