# SPDX-License-Identifier: AGPL-3.0-or-later
"""Configure release signing of the generated Gradle project (app/src-tauri/gen/android).

The keystore comes from GitHub secrets and stays outside Git. Without secrets
nothing is changed: only the debug APK is published.
"""
import base64
import os
from pathlib import Path

names = ('ANDROID_KEYSTORE_BASE64', 'ANDROID_KEYSTORE_PASSWORD', 'ANDROID_KEY_ALIAS', 'ANDROID_KEY_PASSWORD')
values = [os.environ.get(name, '') for name in names]
if not any(values):
    print('No Android key: the release APK stays unsigned; the debug APK is published.')
    raise SystemExit(0)
if not all(values):
    raise SystemExit('Incomplete Android signing: set all four secrets (docs/releases.md).')
project = Path('app/src-tauri/gen/android')
keystore = project / 'release.jks'
keystore.write_bytes(base64.b64decode(values[0], validate=True))
keystore.chmod(0o600)
gradle = project / 'app/build.gradle.kts'
source = gradle.read_text()
anchor = 'android {'
if source.count(anchor) != 1:
    raise SystemExit('Unexpected Gradle file: signing not configured.')
source = source.replace(anchor, '''android {
    signingConfigs {
        create("release") {
            storeFile = rootProject.file("release.jks")
            storePassword = System.getenv("ANDROID_KEYSTORE_PASSWORD")
            keyAlias = System.getenv("ANDROID_KEY_ALIAS")
            keyPassword = System.getenv("ANDROID_KEY_PASSWORD")
        }
    }
''', 1)
# After the generated buildTypes, so that the release configuration exists.
source += '\nandroid.buildTypes.getByName("release").signingConfig = android.signingConfigs.getByName("release")\n'
gradle.write_text(source)
print('Android release signing configured.')
