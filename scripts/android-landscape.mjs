import {existsSync, readFileSync, writeFileSync} from 'node:fs'

// Tauri regenerates this untracked project during android init.
const file = new URL('../src-tauri/gen/android/app/src/main/AndroidManifest.xml', import.meta.url)
if (existsSync(file)) {
  const xml = readFileSync(file, 'utf8')
  const activity = /<activity\b[^>]*\bandroid:name="(?:[^"]*\.)?MainActivity"[^>]*>/
  if (!activity.test(xml)) throw Error('Android MainActivity not found')
  const updated = xml.replace(activity, tag =>
    tag.replace(/\s+android:screenOrientation="[^"]*"/g, '')
      .replace('<activity', '<activity android:screenOrientation="sensorLandscape"'))
  if (updated !== xml) writeFileSync(file, updated)
}
