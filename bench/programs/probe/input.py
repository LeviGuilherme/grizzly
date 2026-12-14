import sys

VERBS = ["read 4", "write 5 1", "!", "status", "reset all now", "write 12 7 3"]
sys.stdout.write("\n".join(VERBS[i % len(VERBS)] for i in range(6_000_000)) + "\n\n")
