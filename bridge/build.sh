#!/bin/sh
# Builds data/bridge.jar, the Java half of plugin support. Needs a JDK 8 in JAVA_HOME.
# The libraries come from a server that has started with plugins once.
set -e
cd "$(dirname "$0")"

libraries="${1:-../run/plugins/libraries}"
classes="../target/bridge"
jars=$(find "$libraries" -name '*.jar' ! -name 'gravel-bridge.jar' | tr '\n' ':')

rm -rf "$classes"
mkdir -p "$classes"
find src -name '*.java' > "$classes/sources.txt"
"$JAVA_HOME/bin/javac" -source 8 -target 8 -Xlint:all,-serial,-processing,-deprecation,-classfile -encoding UTF-8 -cp "$jars" -d "$classes" "@$classes/sources.txt"
rm "$classes/sources.txt"
cp res/* "$classes"
"$JAVA_HOME/bin/jar" cfM ../data/bridge.jar -C "$classes" .
