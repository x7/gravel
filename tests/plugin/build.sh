#!/bin/sh
# Builds run/probe.jar, the plugin the tests use. Needs a JDK 8 in JAVA_HOME.
set -e
cd "$(dirname "$0")"

libraries="${1:-../../run/plugins/libraries}"
classes="../../target/probe"
jars=$(find "$libraries" -name '*.jar' ! -name 'gravel-bridge.jar' | tr '\n' ':')

rm -rf "$classes"
mkdir -p "$classes"
"$JAVA_HOME/bin/javac" -source 8 -target 8 -nowarn -encoding UTF-8 -cp "$jars" -d "$classes" src/*.java
cp plugin.yml config.yml "$classes"
"$JAVA_HOME/bin/jar" cfM ../../run/probe.jar -C "$classes" .
