"""What the runner's sound card passes on, measured without Sokki
(e2e-meetings.ps1, M3). Plays a WAV through the default output and records
it for 6 s each time, printing the loudest sample (0 = exact silence,
1 = full scale):

  A  played with PlaySound (winmm, as the test's SoundPlayer), recorded by
     WASAPI loopback of the default output (what Sokki records)
  B  played with ffplay (SDL, WASAPI, as call apps play), same loopback
  C  played with PlaySound, recorded at the virtual cable's recording end

    python loopback-check.py call.wav [ffplay.exe]

Needs `pip install soundcard numpy`. Not part of Sokki.
"""

import subprocess
import sys
import time
import winsound

import numpy
import soundcard


def play_sound(wav):
    winsound.PlaySound(wav, winsound.SND_FILENAME | winsound.SND_ASYNC)
    return lambda: winsound.PlaySound(None, 0)


def play_ffplay(ffplay):
    def start(wav):
        p = subprocess.Popen(
            [ffplay, "-nodisp", "-autoexit", "-loglevel", "error", wav],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        return p.kill

    return start


def peak(mic, wav, start):
    with mic.recorder(samplerate=48000) as rec:
        rec.record(numframes=4800)  # the stream is running
        stop = start(wav)
        data = rec.record(numframes=48000 * 6)
    stop()
    time.sleep(0.5)
    return float(numpy.abs(data).max())


def run(label, mic, wav, start):
    try:
        print(f"{label}: peak {peak(mic, wav, start):.4f}")
    except Exception as e:  # noqa: BLE001 - a diagnosis, every failure is a result
        print(f"{label}: failed: {e!r}")


def main():
    wav = sys.argv[1]
    ffplay = sys.argv[2] if len(sys.argv) > 2 else None
    print("outputs: " + "; ".join(s.name for s in soundcard.all_speakers()))
    print("recording devices: " + "; ".join(m.name for m in soundcard.all_microphones()))
    speaker = soundcard.default_speaker()
    print(f"default output: {speaker.name}")
    loop = soundcard.get_microphone(id=str(speaker.name), include_loopback=True)
    run(f"A loopback of {speaker.name}, PlaySound", loop, wav, play_sound)
    if ffplay:
        run(f"B loopback of {speaker.name}, ffplay", loop, wav, play_ffplay(ffplay))
    cable = [m for m in soundcard.all_microphones() if "VB-Audio" in m.name or "CABLE" in m.name]
    if cable:
        run(f"C recording end {cable[0].name}, PlaySound", cable[0], wav, play_sound)
    else:
        print("C no recording end of the cable")


if __name__ == "__main__":
    main()
