# Nikki Smart clean recovery

For the x86_64 local feed, install overlay-restore 0.2.0-r23 or newer and use the matching router/backup_overlay.sh on the backup disk. Create a new backup, refresh the local feed, and inspect the new archive. Do not apply plans made with an older version. Existing backups are not retroactively extended.

The site backup keeps the two Tsubasa profiles, their shared executable, restricted service definitions, capability file, health checks and merge script. It captures Model.bin and a byte-checked cache.db copy. It excludes generated runtime YAML, package scripts, saved fallback binaries, and temporary repair copies. Certificates managed by esa-cert-sync are stored at their source. Keep the archive private.

Clean recovery checks the known service files in smart.rs, recreates boot links and sets client ownership from the restored restricted accounts. Restore credentials or provide matching accounts. No arbitrary init scripts or boot links are imported. Updating the local transport or its service scripts requires reviewing the new checksums.

The local cache checks the pinned Smart APK, with myfeed first in its private repository list. A fresh inactive root forgets only its copied stock mihomo-meta APK record before signed installation. The running database is never edited for this operation. Both the cache and installed core are checked. When changing the approved Smart build, update REQUEST, APK and BINARY in smart.rs together. Refresh the snapshot and inspect a new plan before recovery. Dashboard-only core updates do not update the recovery pin.
