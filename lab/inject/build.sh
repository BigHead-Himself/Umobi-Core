#!/bin/bash
# Builds target/inject.jar and copies it to each device named (or to all).  lab/inject/build.sh [serial...]
set -e
here=$(cd "$(dirname "$0")" && pwd -W 2>/dev/null || pwd); . "$here/../../tools/env.sh"; o="$here/../../target/inject"; mkdir -p "$o"
"$JAVA_HOME/bin/javac" -nowarn --release 17 -cp "$JAR" -d "$o" "$here/Inject.java"
d8 --min-api 26 --lib "$JAR" --output "$here/../../target/inject.jar" $(find "$o" -name '*.class')
[ $# -gt 0 ] || set -- $("$ADB" devices | tr -d '\r' | awk '$2=="device"{print $1}')
for s in "$@"; do "$ADB" -s "$s" push -q "$here/../../target/inject.jar" /data/local/tmp/inject.jar; echo "$s ok"; done
