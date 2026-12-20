#!/bin/sh
set -e
sudo install -m 644 "$(dirname "$0")/99-risemode-vision01.rules" /etc/udev/rules.d/
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=hidraw --subsystem-match=usb
echo "OK. Se ainda negar acesso, replugue o dispositivo."
