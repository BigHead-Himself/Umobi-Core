# Source this: finds the Android tools. Set ANDROID_HOME and JAVA_HOME, or write them into tools/local.env (NAME=value lines, not in git).
export MSYS_NO_PATHCONV=1                     # Git Bash: leave /data/... and the like alone
_l="$(dirname "${BASH_SOURCE[0]}")/local.env"; [ -f "$_l" ] && . "$_l"
: "${ANDROID_HOME:?not set, see tools/env.sh}" "${JAVA_HOME:?not set, see tools/env.sh}"; export ANDROID_HOME JAVA_HOME
BT=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
JAR=$(ls -d "$ANDROID_HOME"/platforms/*/android.jar | sort -V | tail -1)
ADB="$ANDROID_HOME/platform-tools/adb"; JAVA="$JAVA_HOME/bin/java"
# d8 and apksigner are .bat files on Windows: call their jars instead, the same everywhere.
d8() { "$JAVA" -cp "$BT/lib/d8.jar" com.android.tools.r8.D8 "$@"; }
apksigner() { "$JAVA" -jar "$BT/lib/apksigner.jar" "$@"; }
