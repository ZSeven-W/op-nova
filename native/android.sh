#!/bin/bash
set -euo pipefail
sdk="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
bt="$sdk/build-tools/36.1.0"
jar="$sdk/platforms/android-36/android.jar"
export JAVA_HOME="${OP_NOVA_JAVA_HOME:-${FORGE_JAVA_HOME:-/Applications/Android Studio.app/Contents/jbr/Contents/Home}}"
export PATH="$JAVA_HOME/bin:/opt/homebrew/bin:/usr/bin:/bin"
mkdir -p classes dex res/drawable-nodpi
cp icon.png res/drawable-nodpi/icon.png
"$bt/aapt2" compile --dir res -o res.zip
"$bt/aapt2" link -I "$jar" --manifest AndroidManifest.xml -A Assets --min-sdk-version 26 --target-sdk-version 36 -o unsigned.apk res.zip
javac -source 8 -target 8 -encoding UTF-8 -classpath "$jar" -d classes Player.java
"$bt/d8" --lib "$jar" --min-api 26 --output dex classes/studio/opforge/*.class
zip -jq unsigned.apk dex/classes.dex
"$bt/zipalign" -f -P 16 4 unsigned.apk aligned.apk
key="$HOME/.android/debug.keystore"
if [[ ! -f "$key" ]]; then
    key="$1/test.keystore"
    if [[ ! -f "$key" ]];then keytool -genkeypair -keystore "$key" -storepass android -keypass android -alias androiddebugkey -keyalg RSA -validity 3650 -dname "CN=Android Debug,O=Android,C=US"; fi
fi
"$bt/apksigner" sign --ks "$key" --ks-pass pass:android --key-pass pass:android --ks-key-alias androiddebugkey --out ../Preview.apk aligned.apk
"$bt/apksigner" verify ../Preview.apk
