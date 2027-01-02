#!/usr/bin/env bash
# Installs what was built, starts it, and takes a picture of it. For the release workflow: it changes the computer it runs on.
# Usage: start-installed.sh linux|macos|windows INSTALLERS PICTURES
set -euo pipefail
system=$1 installers=$2 shots=$3
mkdir -p "$shots"

picture() {
  case $system in
    linux) import -window root "$1" ;;
    macos) screencapture -x "$1" ;;
    windows)
      powershell -NoProfile -Command "
        Add-Type -AssemblyName System.Windows.Forms, System.Drawing
        \$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
        \$p = New-Object System.Drawing.Bitmap \$b.Width, \$b.Height
        [System.Drawing.Graphics]::FromImage(\$p).CopyFromScreen(0, 0, 0, 0, \$p.Size)
        \$p.Save('$(cygpath -w "$1")')" ;;
  esac
}

# It has to be still there after a while. What its window shows is for somebody to look at.
start() {
  local name=$1
  shift
  "$@" > "$shots/$name.log" 2>&1 &
  local app=$!
  sleep 20
  picture "$shots/$name.png"
  # There's nothing else on this screen, so it's black until the app draws its window.
  if [ "$system" = linux ]; then
    for _ in $(seq 20); do
      colours=$(identify -format %k "$shots/$name.png")
      echo "$name: $colours colours"
      if [ "$colours" -gt 1000 ]; then break; fi
      sleep 5
      picture "$shots/$name.png"
    done
    if [ "$colours" -le 1000 ]; then
      cat "$shots/$name.log"
      echo "$name drew nothing"
      exit 1
    fi
  fi
  cat "$shots/$name.log"
  if ! kill -0 $app; then
    echo "$name didn't keep running"
    exit 1
  fi
  kill $app
  wait $app || true
}

case $system in
  linux)
    Xvfb :99 -screen 0 1280x960x24 &
    export DISPLAY=:99
    sleep 2
    sudo apt-get install -y "./$(ls "$installers"/*.deb)"
    test -s /usr/lib/Dataslab/licences/Libraries.txt
    start deb dbus-run-session -- dataslab
    image=$(ls "$PWD/$installers"/*.AppImage)
    chmod +x "$image"
    start appimage dbus-run-session -- env APPIMAGE_EXTRACT_AND_RUN=1 "$image"
    ;;
  macos)
    volume=$(hdiutil attach -nobrowse "$installers"/*.dmg | grep -o '/Volumes/.*')
    cp -R "$volume/Dataslab.app" /Applications/
    hdiutil detach "$volume"
    codesign --verify --deep --strict --verbose=2 /Applications/Dataslab.app
    lipo -archs /Applications/Dataslab.app/Contents/MacOS/dataslab | grep x86_64 | grep arm64
    test -s /Applications/Dataslab.app/Contents/Resources/licences/Libraries.txt
    start macos /Applications/Dataslab.app/Contents/MacOS/dataslab
    ;;
  windows)
    setup=$(cygpath -w "$(ls "$PWD/$installers"/*-setup.exe)")
    powershell -NoProfile -Command "\$p = Start-Process -Wait -PassThru '$setup' '/S'; exit \$p.ExitCode"
    folder="$(cygpath "$LOCALAPPDATA")/Dataslab"
    test -s "$folder/licences/Libraries.txt"
    start windows "$folder/dataslab.exe"
    ;;
  *)
    echo "No such system: $system"
    exit 1
    ;;
esac
