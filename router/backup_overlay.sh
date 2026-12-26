#!/bin/sh
# Configuration and site-specific files for overlay-restore, not a disk image.
set -eu
umask 077
disk=/mnt/sda1
dest="$disk/OpenWrt_Backup"
awk -v d="$disk" '$2==d {found=1} END {exit !found}' /proc/mounts ||
    { echo "Backup disk is not mounted at $disk" >&2; exit 1; }
cd /
for required in network firewall dhcp fstab; do
    test -s "overlay/upper/etc/config/$required" ||
        { echo "Missing upper configuration: $required" >&2; exit 1; }
done
mkdir -p "$dest"
lock=/tmp/backup-essential.lock
mkdir "$lock" || { echo "Backup already running" >&2; exit 1; }
out="$dest/overlay_essential_$(date +%Y_%m_%d_%H_%M_%S).tar.gz"
part="$out.part.$$"
db=overlay/upper/etc/nikki/run/cache.db
cleanup() {
    rm -f "$part" "$lock/list" "$lock/base.tar" "$lock/$db"
    for p in overlay/upper/etc/nikki/run overlay/upper/etc/nikki overlay/upper/etc overlay/upper overlay; do
        rmdir "$lock/$p" 2>/dev/null || :
    done
    rmdir "$lock"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM
test ! -e "$out"

# Keep APK ownership metadata so custom binaries can be identified.
include='etc
root
lib/apk/db/installed
usr/bin/hy2-cert-watch
usr/share/aurora/classic.template
usr/share/bandix/hostname_bindings.txt
usr/share/bandix/rate_limit_policy.txt
www/iptv_logo'
exclude='etc/overlay-restore
etc/nikki/core-guard
etc/zgo-yama/core-guard
root/restore-nikki-1226
root/zgo-smart-20261224
root/nikki-repair-20261224
root/nikki-smart-channel
etc/overlay-restore-bootstrap
etc/apk
etc/opkg
etc/init.d
etc/rc.d
etc/uci-defaults
etc/modules.d
etc/modules-boot.d
etc/board.json
etc/banner
etc/banner.failsafe
etc/openwrt_release
etc/openwrt_version
etc/os-release
etc/urandom.seed
etc/resolv.conf
etc/mtab
etc/bench.log
etc/passwd-
etc/shadow-
etc/group-
etc/smartdns/data/smartdns.db*
etc/smartdns/data/smartdns.cache*
etc/smartdns/smartdns.cache*
etc/nikki/run
etc/nikki/ucode
etc/nikki/scripts/firewall_include.sh
etc/nikki/scripts/include.sh
etc/nikki/scripts/debug.sh
etc/nikki/scripts/update_china_ip.sh
root/.cache
root/.bash_history
root/.ash_history
root/.wget-hsts'
set -f
set -- --exclude='*.apk-new' --exclude='*.apk-old' --exclude='*.bak-*' --exclude='*.bak.*' --exclude='*.before-*'
for path in $exclude; do set -- "$@" "--exclude=overlay/upper/$path"; done
for path in $include; do
    if [ -e "overlay/upper/$path" ]; then set -- "$@" "overlay/upper/$path"; fi
done
tar -cf "$lock/base.tar" "$@"
if [ -s /etc/zgo-yama/merge.sh ]; then
    set -- overlay/upper/usr/libexec/zgo-yama overlay/upper/etc/nikki/run/Model.bin
    for service in zgo-yama zgo-yudp; do
        set -- "$@" "overlay/upper/etc/init.d/$service" "overlay/upper/etc/init.d/$service-health"
        test -s "overlay/upper/etc/$service/client.toml"
        test -s "overlay/upper/etc/$service/health.sh"
    done
    for item in "$@"; do test -s "$item" && test ! -L "$item" || exit 1; done
    set +f
    for cert in overlay/upper/etc/nikki/run/certs/*.key overlay/upper/etc/nikki/run/certs/*.crt; do
        if [ -f "$cert" ] && [ ! -L "$cert" ]; then set -- "$@" "$cert"; fi
    done
    set -f
    tar -rf "$lock/base.tar" "$@"
    mkdir -p "$lock/overlay/upper/etc/nikki/run"
    test -s "$db" && test ! -L "$db" || exit 1
    stable=0
    for attempt in 1 2 3 4 5; do
        cp "$db" "$lock/$db"
        if cmp -s "$db" "$lock/$db"; then stable=1; break; fi
        sleep 1
    done
    test "$stable" = 1 || { echo "Smart cache changed during backup" >&2; exit 1; }
    tar -rf "$lock/base.tar" -C "$lock" "$db"
fi
gzip -c "$lock/base.tar" > "$part"
gzip -t "$part"
tar -tzf "$part" > "$lock/list"
if ! grep -qx 'overlay/upper/etc/config/network' "$lock/list" ||
    grep -Eq '^overlay/upper/etc/(overlay-restore(/|-bootstrap/)|smartdns/data/smartdns\.db|nikki/ucode/|nikki/scripts/(firewall_include|include|debug|update_china_ip)\.sh$)' "$lock/list" ||
    grep '^overlay/upper/etc/nikki/run/' "$lock/list" | grep -Evq '/run/(Model\.bin|cache\.db|certs/[^/]+\.(key|crt))$'; then
    echo "Unexpected backup contents" >&2
    exit 1
fi
mv "$part" "$out"
ls -lh "$out"
# Never expire the original full archives.
[ "${KEEP_OLD_BACKUPS:-0}" = 0 ] || exit 0
set +f
find "$dest" -maxdepth 1 -type f -name 'overlay_essential_????_??_??_??_??_??.tar.gz' -mtime +7 -exec rm -f '{}' ';'
