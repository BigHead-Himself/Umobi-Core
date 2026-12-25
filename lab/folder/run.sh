#!/bin/bash
# lab/folder/run.sh <serial>: two apps, one folder. Needs target/folder-a.apk and folder-b.apk (EXTRA_JAVA=lab/folder/java bash tools/apk.sh lab/folder/a target/folder-a.apk).
cd "$(dirname "$0")/../.."; . tools/env.sh; E="$ADB -s $1"; A=app.umobi.lab.folder.a B=app.umobi.lab.folder.b
go() { p=$1; shift; $E shell am start -n $p/app.umobi.lab.Folder --es do "$@" >/dev/null 2>&1; }
# Presses the button with this text, if the system's file picker shows it.
press() { for i in 1 2 3 4 5 6 7 8; do $E shell uiautomator dump /data/local/tmp/ui.xml >/dev/null 2>&1; xy=$($E shell cat /data/local/tmp/ui.xml | tr '>' '\n' | grep -iE "text=\"($1)\"" | grep -oE 'bounds="\[[0-9]+,[0-9]+\]\[[0-9]+,[0-9]+\]"' | head -1 | tr -c '0-9\n' ' '); [ -n "$xy" ] && { set -- $xy; $E shell input tap $((($1 + $3) / 2)) $((($2 + $4) / 2)); return 0; }; sleep 1; done; echo "no button $1"; return 1; }
for x in a b; do $E install -r target/folder-$x.apk | tail -1; $E shell appops set app.umobi.lab.folder.$x MANAGE_EXTERNAL_STORAGE allow; done
$E logcat -c; go $A fill --ei n ${2:-500}; sleep 3
for p in $A $B; do go $p pick; sleep 2; press "use this folder"; press "allow"; sleep 1.5; done
$E shell am force-stop $A; go $A granted; sleep 1.5            # kept after the app ended?
go $A direct; sleep 4; go $A measure; sleep ${3:-12}
go $B watch; sleep 1.5; go $A note --es text violet; sleep 2; go $B granted; sleep 1; go $A note --es text teal; sleep 3
$E logcat -d -s UMOBI:I | grep -oE "UMOBI *: .*" | cut -c1-170
