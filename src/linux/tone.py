# Plays a steady tone for the tests: the pitch in Hz, the output (empty for the
# default), and the program that plays it (pacat or a link to it).
import array, math, subprocess, sys

pitch, output, program = int(sys.argv[1]), sys.argv[2], sys.argv[3]
second = array.array(
    "h", (int(8000 * math.sin(math.tau * pitch * i / 48000)) for i in range(48000))
).tobytes()
pacat = [program, "--playback", "--format=s16le", "--rate=48000", "--channels=1"]
player = subprocess.Popen(pacat + ([f"--device={output}"] if output else []), stdin=subprocess.PIPE)
try:
    for _ in range(20):
        player.stdin.write(second)
finally:
    player.kill()
