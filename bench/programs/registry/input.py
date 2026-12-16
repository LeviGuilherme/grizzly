import sys

NAMES = ["read", "write", "measure", "count", "pulse", "sync", "reset", "flash",
         "erase", "probe", "scan", "tune", "wait", "log", "trace", "send",
         "recv", "ping", "open", "close", "seek", "tell", "lock", "free"]
lines = []
for i in range(1_500_000):
    lines.append(NAMES[(i * 7) % len(NAMES)])
    lines.append(str((i * 37) % 100 + 1))
sys.stdout.write("\n".join(lines) + "\n\n")
