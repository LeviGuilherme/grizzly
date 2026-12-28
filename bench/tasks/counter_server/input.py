import sys

NAMES = ["pulses", "readings", "errors", "resets", "door", "pump", "valve", "fan"]
lines = []
for i in range(1_000_000):
    name = NAMES[(i * 5) % len(NAMES)]
    step = i % 10
    if step < 5:
        lines.append(f"add {name} {i % 97 - 48}")
    elif step < 8:
        lines.append(f"get {name}")
    elif step == 8:
        lines.append(f"set {name} {i % 1000}")
    else:
        lines.append(f"del {name}")
lines.append("quit")
sys.stdout.write("\n".join(lines) + "\n")
