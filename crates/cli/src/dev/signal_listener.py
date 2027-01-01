"""Isolated Linux pidfd adapter. Only the caller's own TCP listeners qualify."""
import os
import signal
import sys

port, pid = map(int, sys.argv[1:3])
uid = os.getuid()
if uid == 0 or uid != os.geteuid() or pid in (0, 1, os.getpid(), os.getppid()):
    sys.exit("Refusing privileged or reserved process")
try:
    handle = os.pidfd_open(pid)
    proc = f"/proc/{pid}"
    if os.stat(proc).st_uid != uid:
        sys.exit("Process is not owned by this user")
    sockets = set()
    for family in ("tcp", "tcp6"):
        path = f"/proc/net/{family}"
        if not os.path.exists(path):
            continue
        with open(path, encoding="ascii") as table:
            next(table)
            for line in table:
                row = line.split()
                if (row[3] == "0A" and int(row[1].split(":")[1], 16) == port
                        and int(row[7]) == uid):
                    sockets.add(f"socket:[{row[9]}]")
    for entry in os.scandir(f"{proc}/fd"):
        try:
            if os.readlink(entry.path) not in sockets:
                continue
        except FileNotFoundError:
            continue
        signal.pidfd_send_signal(handle, {"TERM": signal.SIGTERM, "KILL": signal.SIGKILL}[sys.argv[3]])
        print(f"Sent {sys.argv[3]} to PID {pid}. Check the port again for other listeners.")
        break
    else:
        sys.exit("PID does not own a matching TCP listener")
except (AttributeError, OSError) as error:
    sys.exit(f"Cannot safely signal this listener: {error}")
