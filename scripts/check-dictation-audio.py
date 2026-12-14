"""Check explicitly supplied synthetic mic clips for the observed 256 ms replay."""
import array
import math
import sys
import wave
from pathlib import Path


def repeated_audio(samples):
    # Four consecutive 16 ms frames must match the earlier waveform.
    # Ignore near-silence. This flags a test failure, never edits speech.
    lag, size, run = 4096, 256, 0
    for end in range(lag + size, len(samples) + 1, size):
        a = samples[end-size:end]
        b = samples[end-size-lag:end-lag]
        energy = sum(x*x for x in a) * sum(y*y for y in b)
        dot = sum(x*y for x, y in zip(a, b))
        if energy > (size * 20**2)**2 and dot > 0.9 * math.sqrt(energy):
            run += 1
            if run >= 4:
                return True
        else:
            run = 0
    return False


def check(path):
    with wave.open(str(path)) as wav:
        if (wav.getframerate(), wav.getsampwidth(), wav.getnchannels()) != (16000, 2, 1):
            raise ValueError("Expected a 16 kHz mono PCM16 test recording")
        samples = array.array("h", wav.readframes(wav.getnframes()))
    if sys.byteorder != "little":
        samples.byteswap()
    repeated = repeated_audio(samples)
    print(path.name, "FAIL: repeated audio" if repeated else "No 256 ms repetition detected")
    return repeated


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit("Supply the synthetic test WAV paths")
    sys.exit(int(any([check(Path(arg)) for arg in sys.argv[1:]])))
