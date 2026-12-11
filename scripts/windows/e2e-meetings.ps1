# Meetings on Windows, end to end on a GitHub runner
# (scripts/windows/windows-app.yml), after e2e.ps1 set Sokki up. Made-up
# audio only: the microphone side is probe-audio\en.wav, the call side a
# sentence from Windows' speech synthesis. Never on a machine someone works
# at: it plays sound and writes a made-up call app into the registry.
#
#   M1. A test meeting (test mode): two voices, processed, summary by
#       "Claude Code", a stand-in (scripts/fake-llm-cli) installed where npm
#       puts claude.cmd. Also: Windows keeps the PC awake while it records
#       (powercfg), one notification reaches the Action Center, the
#       Credential Manager stores and deletes a secret, Windows' spell
#       checker knows a word.
#   M2. The same meeting summarised by the built-in model (llama-server.exe
#       with Gemma 4 E4B on the CPU), when -Llm holds its files.
#   M3. `sokki --start-meeting` / `--stop-meeting` from a second process,
#       the call side played through the speakers (a virtual sound card):
#       Sokki records what the PC plays (WASAPI loopback).
#   M4. Call detection: a made-up Zoom entry in the microphone's consent
#       store starts the "record this call?" row, answered "record"; when
#       Zoom lets go of the microphone the recording stops by itself.
#   M5. The meetings page with these meetings, in the real window.
#   M6. The `sokki` command inside the app (resources\bin\sokki.exe): over
#       the app's AF_UNIX socket (status, notes, meeting record/stop), the
#       index (search), MCP for AI programs (connect Claude Code in a
#       made-up home, then a session: initialize, tools/list, search), a
#       workflow (a hook on meeting.note_ready, run by Git Bash, that calls
#       "$SOKKI_BIN"), and the folder on the user's PATH.
#   M7. Classic Outlook, made up (fake-outlook.wsc registered as
#       Outlook.Application, a stand-in OUTLOOK.EXE running): Sokki reads
#       its calendar, shows the reminder for its event, takes a speaker's
#       address from the invite, reads a "stop" reply in its inbox, and
#       mails the notes through it (to a test address only).
#   M8. "Meeting with screen": a test meeting that records the screen (a
#       window with a ticking clock on it), takes the screen out and puts
#       it back in from the pill's button, and renders each stretch with
#       the meeting's sound into an .mp4 in the Videos folder; ffprobe
#       (downloaded for the check only) reads them, one frame goes to the
#       shots. Needs Media Foundation (Windows Server lacks it; the
#       workflow adds it first).
#
# Steps with their times go to <Out>\meetings.txt, screenshots to
# <Out>\shots, the notes to <Out>\notes-*. Exits 1 if a step fails.
#
#   powershell -File scripts\windows\e2e-meetings.ps1 -Exe ...\sokki.exe -Out out -Audio probe-audio -Hf $env:RUNNER_TEMP\hf-de [-Llm dir]
param(
  [Parameter(Mandatory)] [string]$Exe,
  [Parameter(Mandatory)] [string]$Out,
  [Parameter(Mandatory)] [string]$Audio,
  [Parameter(Mandatory)] [string]$Hf,
  [string]$Llm = ""
)
$ErrorActionPreference = "Stop"
# Invoke-WebRequest's progress bar slows a download down many times over.
$ProgressPreference = "SilentlyContinue"
$Out = (New-Item -ItemType Directory -Force $Out).FullName
$Shots = (New-Item -ItemType Directory -Force "$Out\shots").FullName
$Audio = (Resolve-Path $Audio).Path
$t0 = Get-Date
$failed = @()
. "$PSScriptRoot\lib.ps1"
# Steps go to their own file (e2e.ps1 has e2e.txt), and to the console
# only: functions here return values, which printed lines would join.
function Step([string]$m) {
  $line = "{0,6:N1}s  {1}" -f ((Get-Date) - $t0).TotalSeconds, $m
  Write-Host $line
  Add-Content -Path "$Out\meetings.txt" -Value $line -Encoding UTF8
}
$script:shot = 50

# ---------- The audio ----------
$mic = "$Audio\en.wav"
$call = "$Out\call.wav"
Add-Type -AssemblyName System.Speech
$s = New-Object System.Speech.Synthesis.SpeechSynthesizer
$fmt = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(16000, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono)
$s.SetOutputToWaveFile($call, $fmt)
$s.Speak("Thanks for joining. The new printers for the office arrive in two weeks, and then we install the drivers on every computer.")
$s.Dispose()
$micS = Wav-Seconds $mic
$callS = Wav-Seconds $call
Step ("microphone {0:N1} s, call {1:N1} s" -f $micS, $callS)

# ---------- Claude Code, a stand-in where npm installs claude.cmd ----------
$npm = (New-Item -ItemType Directory -Force "$env:APPDATA\npm").FullName
Copy-Item "$PSScriptRoot\..\fake-llm-cli" "$npm\claude" -Force
# Forward slashes: the script names its output after its own file name.
Set-Content -Path "$npm\claude.cmd" -Encoding ASCII -Value "@echo off`r`nset `"d=%~dp0`"`r`n`"%ProgramFiles%\Git\bin\sh.exe`" `"%d:\=/%claude`" %*"
$claudeLog = "$Out\claude-calls.log"

function Meeting-Settings([string]$notes, [string]$provider, [bool]$summary, [bool]$detect) {
  Edit-Settings {
    param($s)
    Set-Field $s "onboarding_completed" $true
    Set-Field $s "start_hidden" $true
    Set-Field $s "update_checks_enabled" $false
    $m = $s.meetings
    Set-Field $m "notes_dir" $notes
    Set-Field $m "summary_enabled" $summary
    Set-Field $m "llm_provider" $provider
    Set-Field $m "cli_model" ""
    Set-Field $m "cli_path" ""
    Set-Field $m "detection_enabled" $detect
    Set-Field $m "correction_enabled" $false
    Set-Field $m "phone_link_enabled" $false
    Set-Field $m "chat_notice" "never"
    Set-Field $m "mail_notes_auto" $false
  }
}

# The log from $from on ("" if it is shorter, e.g. after a rotation).
function Log-Since([int]$from) {
  $log = Log-Text
  if ($log.Length -le $from) { return "" }
  return $log.Substring($from)
}

# Starts a second sokki.exe with $flag (it hands the flag to the running
# one and exits) and waits at most 30 s for it.
function Send-Flag([string]$flag) {
  $p = Start-Process -FilePath $Exe -ArgumentList $flag -PassThru
  if (-not $p.WaitForExit(30000)) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; Fail "sokki $flag did not return within 30 s" }
}

# Plays a WAV through the default output (the virtual sound card).
function Play([string]$wav) {
  try { (New-Object System.Media.SoundPlayer $wav).PlaySync(); return $true }
  catch { Fail "could not play sound: $_"; return $false }
}

# Runs a native program: its stderr lines are output, not errors (with
# "Stop", Windows PowerShell 5.1 ends the script at the first one).
function Native([scriptblock]$b) {
  $e = $ErrorActionPreference
  $ErrorActionPreference = "Continue"
  try { & $b } finally { $ErrorActionPreference = $e }
}

# ffmpeg and ffprobe for the checks (not part of Sokki); their folder.
function Get-Ffmpeg {
  $ff = "$env:RUNNER_TEMP\ffmpeg"
  if (-not (Test-Path "$ff\bin\ffprobe.exe")) {
    $zip = "$env:RUNNER_TEMP\ffmpeg.zip"
    Invoke-WebRequest "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-lgpl.zip" -OutFile $zip -UseBasicParsing
    Expand-Archive $zip "$env:RUNNER_TEMP\ffx" -Force
    Move-Item (Get-ChildItem "$env:RUNNER_TEMP\ffx" -Directory | Select-Object -First 1).FullName $ff
  }
  return $ff
}

# The default output's volume and mute, through Windows' audio API.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
[ComImport, Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioEndpointVolume {
  int RegisterControlChangeNotify(IntPtr n);
  int UnregisterControlChangeNotify(IntPtr n);
  int GetChannelCount(out uint n);
  int SetMasterVolumeLevel(float db, ref Guid ctx);
  int SetMasterVolumeLevelScalar(float level, ref Guid ctx);
  int GetMasterVolumeLevel(out float db);
  int GetMasterVolumeLevelScalar(out float level);
  int SetChannelVolumeLevel(uint ch, float db, ref Guid ctx);
  int SetChannelVolumeLevelScalar(uint ch, float level, ref Guid ctx);
  int GetChannelVolumeLevel(uint ch, out float db);
  int GetChannelVolumeLevelScalar(uint ch, out float level);
  int SetMute([MarshalAs(UnmanagedType.Bool)] bool mute, ref Guid ctx);
  int GetMute([MarshalAs(UnmanagedType.Bool)] out bool mute);
}
[ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDevice {
  int Activate(ref Guid iid, int ctx, IntPtr p, [MarshalAs(UnmanagedType.IUnknown)] out object o);
}
[ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDeviceEnumerator {
  int EnumAudioEndpoints(int flow, int mask, out IntPtr devices);
  int GetDefaultAudioEndpoint(int flow, int role, out IMMDevice d);
}
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MMDeviceEnumerator { }
public static class OutputVolume {
  static IAudioEndpointVolume Get() {
    var e = (IMMDeviceEnumerator)new MMDeviceEnumerator();
    IMMDevice d;
    Marshal.ThrowExceptionForHR(e.GetDefaultAudioEndpoint(0, 0, out d));
    Guid iid = typeof(IAudioEndpointVolume).GUID;
    object o;
    Marshal.ThrowExceptionForHR(d.Activate(ref iid, 23, IntPtr.Zero, out o));
    return (IAudioEndpointVolume)o;
  }
  public static string Show() {
    var v = Get();
    float l; bool m;
    Marshal.ThrowExceptionForHR(v.GetMasterVolumeLevelScalar(out l));
    Marshal.ThrowExceptionForHR(v.GetMute(out m));
    return string.Format("{0:0} %{1}", l * 100, m ? ", muted" : "");
  }
  public static void Full() {
    var v = Get();
    Guid g = Guid.Empty;
    Marshal.ThrowExceptionForHR(v.SetMute(false, ref g));
    Marshal.ThrowExceptionForHR(v.SetMasterVolumeLevelScalar(1.0f, ref g));
  }
}
'@

# The newest note in $dir, its text ("" if none).
function Note-Text([string]$dir) {
  $n = Get-ChildItem $dir -Recurse -Filter *.md -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
  if (-not $n) { return "" }
  return [string](Get-Content $n.FullName -Raw -Encoding UTF8)
}

# Waits until the log (from $from on) matches $pattern; $true if it did.
function Wait-Log([string]$pattern, [int]$from, [int]$secs, [scriptblock]$while = $null) {
  $end = (Get-Date).AddSeconds($secs)
  while ((Get-Date) -lt $end) {
    $log = Log-Text
    if ($log.Length -gt $from -and $log.Substring($from) -match $pattern) { return $true }
    if ($while) { & $while }
    Start-Sleep -Milliseconds 500
  }
  return $false
}

function Stop-Sokki($app) {
  if ($app -and -not $app.HasExited) { Stop-Process -Id $app.Id -Force }
  Get-Process sokki -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  Get-Process llama-server -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  # A killed Sokki can leave its WebView2 processes behind, holding the
  # profile the next Sokki's window needs (M5 got no window on 10.12.).
  Get-Process msedgewebview2 -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  Start-Sleep -Seconds 2
}

# What powercfg says about Sokki now: "display", "system", both or "".
$script:awake = @{}
function Note-Awake {
  $r = (powercfg /requests) -join "`n"
  foreach ($kind in "DISPLAY", "SYSTEM") {
    if ($r -match "(?s)$($kind):\s*\n(.*?)(\n[A-Z]+:|\z)" -and $Matches[1] -match "sokki") { $script:awake[$kind] = $true }
  }
}

# A test meeting (test mode drives it): mic and call voices one after the other.
function Run-TestMeeting([string]$tag, [string]$provider, [int]$summaryMins) {
  $notes = "$Out\notes-$tag"
  Remove-Item $notes -Recurse -Force -ErrorAction SilentlyContinue
  Meeting-Settings $notes $provider $true $false
  $from = (Log-Text).Length
  $hold = [Math]::Ceiling($micS + $callS + 3)
  $script:awake = @{}
  $app = Start-Sokki @{
    SOKKI_TEST_MIC = $mic; SOKKI_TEST_MEETING = "1"; SOKKI_TEST_SYSTEM = $call
    SOKKI_TEST_SYSTEM_DELAY_S = [string]([Math]::Ceiling($micS + 1)); SOKKI_TEST_HOLD_S = [string]$hold
    SOKKI_TEST_TOAST = "Test notification ($tag)"; SOKKI_TEST_SECRETS = "1"; SOKKI_TEST_SPELL = "printer,Quorbitzel"
    HF_HOME = $Hf; FAKE_CLI_LOG = $claudeLog
  }
  $recording = { $l = Log-Since $from; if ($l -match "Test mode: meeting starts" -and $l -notmatch "Meeting [^\n]*: mic ") { Note-Awake } }
  # "Processed" comes after the summary: on the runner's two cores the
  # built-in model takes minutes (146 s were too few on 10.12.).
  $done = Wait-Log "Test mode: (meeting processed|the meeting failed|the meeting didn|no speech)" $from (120 + $hold + 60 * $summaryMins) $recording
  if (-not $done) { Fail "$tag the test meeting was not processed in time" }
  # The summary may come after the note.
  if ($summaryMins -gt 0 -and -not (Wait-Log "Summary by " $from ($summaryMins * 60))) { Fail "$tag no summary within $summaryMins min" }
  Start-Sleep -Seconds 3
  Log-Lines "Test mode|Meeting step|Summary by|summary|Diarized|Live transcript|System audio|Meeting levels|Language model|llama|memory|WARN|ERROR" $from
  $text = Note-Text $notes
  Set-Content -Path "$Out\note-$tag.md" -Value $text -Encoding UTF8
  if (-not $text) { Fail "$tag no note was written" }
  else {
    if ($text -notmatch "meeting room|agenda") { Fail "$tag the microphone's words are not in the note" }
    if ($text -notmatch "printer") { Fail "$tag the call's words are not in the note" }
  }
  $log = Log-Since $from
  if ($log -match "recording ([\d.]+) ms after the click") { Step "$tag recording $($Matches[1]) ms after the click" }
  if ($log -match "dates follow ([^\r\n]*)") { Step "$tag dates follow $($Matches[1])" }
  Stop-Sokki $app
  return $text
}

# ---------- M1. A test meeting, summary by Claude Code (stand-in) ----------
try {
  Step "M1. Test meeting, summary by Claude Code (stand-in in %APPDATA%\npm)"
  $from1 = (Log-Text).Length
  $note1 = Run-TestMeeting "claude" "claude_cli" 5
  $log1 = Log-Since $from1
  if ($note1 -notmatch "Keep the fake CLI for tests") { Fail "M1 Claude Code's summary is not in the note" }
  # Not $calls: PowerShell names ignore case, and $callS is the call's length.
  $cliLog = [string](Get-Content $claudeLog -Raw -ErrorAction SilentlyContinue)
  Step ("M1 claude was called {0} times" -f (($cliLog -split "`n" | Where-Object { $_ -match "^claude " }).Count))
  if ($cliLog -notmatch "--system-prompt-file") { Fail "M1 claude did not get its system prompt as a file" }
  if (-not $script:awake["SYSTEM"]) { Fail "M1 Windows did not keep the PC awake while recording (powercfg /requests)" }
  else { Step "M1 powercfg saw Sokki keep the PC awake ($((@($script:awake.Keys) | Sort-Object) -join ', '))" }
  if ($log1 -match "password store works") { Step "M1 Credential Manager: stored, read, deleted" } else { Fail "M1 the Credential Manager test failed" }
  if ($log1 -match 'knows "printer": true' -and $log1 -match 'knows "Quorbitzel": false') { Step "M1 Windows' spell checker: knows printer, not Quorbitzel" }
  else { Fail "M1 Windows' spell checker answered wrong (printer known, Quorbitzel not)" }
  try {
    [void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
    $toasts = @([Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory("org.sokki.app")).Count
    Step "M1 notifications in the Action Center: $toasts"
    if ($toasts -lt 1) { Fail "M1 the notification did not reach the Action Center" }
  } catch { Fail "M1 the Action Center could not be read: $_" }
  Shot "m1-after"
} catch { Fail "M1 stopped: $_"; Stop-Sokki $null }

# ---------- M2. The built-in model ----------
try {
  if ($Llm -and (Test-Path "$Llm\gemma-4-E4B-it-Q4_K_M.gguf")) {
    Step "M2. Test meeting, summary by the built-in model (CPU)"
    $dest = (New-Item -ItemType Directory -Force "$env:APPDATA\org.sokki.app\meeting-models\llm").FullName
    foreach ($f in Get-ChildItem $Llm -Filter *.gguf) {
      if (-not (Test-Path "$dest\$($f.Name)")) { Copy-Item $f.FullName "$dest\$($f.Name)" }
    }
    $from2 = (Log-Text).Length
    $note2 = Run-TestMeeting "builtin" "builtin" 25
    $log2 = Log-Since $from2
    if ($log2 -match "Summary by ([^\r\n]*)") { Step "M2 Summary by $($Matches[1])" }
    if ($log2 -notmatch "Summary by [^\r\n]*gemma[^\r\n]*requests") { Fail "M2 the built-in model wrote no summary" }
  } else { Step "M2 skipped: no built-in model files in '$Llm'" }
} catch { Fail "M2 stopped: $_"; Stop-Sokki $null }

# ---------- M3. Second-process start/stop, the call through the speakers ----------
try {
  Step "M3. sokki --start-meeting / --stop-meeting, the call played through the speakers"
  # The virtual sound card: its volume (loopback hears the mix after it),
  # and whether what PowerShell plays arrives at the cable's other end.
  try {
    Step "M3 the output's volume: $([OutputVolume]::Show())"
    [OutputVolume]::Full()
    Step "M3 the output's volume now: $([OutputVolume]::Show())"
  } catch { Step "M3 the output's volume can't be read: $_" }
  # The same sound recorded without Sokki (Python's soundcard): whether
  # loopback hears anything on this sound card at all.
  # The cable's recording end needs the microphone allowed for desktop
  # apps: without it the check's C row fails with 0x80070005 (access denied).
  foreach ($k in "HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone", "HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone\NonPackaged") {
    try { New-Item -Force $k | Out-Null; Set-ItemProperty $k -Name Value -Value Allow } catch { Step "M3 microphone consent not set: $_" }
  }
  $loopSilent = $false
  try {
    $ffplay = "$(Get-Ffmpeg)\bin\ffplay.exe"
    $check = Native { python -m pip install -q soundcard numpy 2>&1; python "$PSScriptRoot\loopback-check.py" $call $ffplay 2>&1 }
    foreach ($l in @($check | ForEach-Object { "$_" } | Where-Object { $_ -match "peak|output|recording|failed|Error" })) { Step "M3 without Sokki: $l" }
    # The runner's VB-CABLE: what is played reaches the cable (C hears it),
    # but WASAPI loopback of its output is exact silence, also without Sokki
    # (audio probe 48745539753, 11 Dec 2026: C peak 0.4998, A and B 0.0000).
    # Then what Sokki records from loopback can't be checked here.
    $lines = @($check | ForEach-Object { "$_" })
    $loops = @($lines | Where-Object { $_ -match "^[AB] loopback.*peak ([0-9.]+)" } | ForEach-Object { [double]($_ -replace ".*peak ", "") })
    $cable = @($lines | Where-Object { $_ -match "^C .*peak ([0-9.]+)" } | ForEach-Object { [double]($_ -replace ".*peak ", "") })
    $loopSilent = $loops.Count -gt 0 -and ($loops | Measure-Object -Maximum).Maximum -eq 0 -and $cable.Count -gt 0 -and $cable[0] -gt 0.01
  } catch { Step "M3 the check without Sokki failed: $_" }
  $notes3 = "$Out\notes-loopback"
  Remove-Item $notes3 -Recurse -Force -ErrorAction SilentlyContinue
  Meeting-Settings $notes3 "claude_cli" $false $false
  $from3 = (Log-Text).Length
  $app = Start-Sokki @{ SOKKI_TEST_MIC = $mic; SOKKI_TEST_AUTO = "1"; HF_HOME = $Hf }
  Start-Sleep -Seconds 8
  $t = Measure-Command { Send-Flag "--start-meeting" }
  Step ("M3 --start-meeting returned in {0:N1} s" -f $t.TotalSeconds)
  if (-not (Wait-Log "Meeting \S+ shown as recording" $from3 15)) { Fail "M3 --start-meeting started no recording" }
  Start-Sleep -Seconds ([Math]::Ceiling($micS + 1))
  [void](Play $call)
  Start-Sleep -Seconds 2
  Send-Flag "--stop-meeting"
  if (-not (Wait-Log "Meeting [^\n]*: mic " $from3 15)) { Fail "M3 --stop-meeting stopped nothing" }
  $end = (Get-Date).AddMinutes(4)
  while ((Get-Date) -lt $end -and -not (Note-Text $notes3)) { Start-Sleep -Seconds 2 }
  Start-Sleep -Seconds 3
  Log-Lines "shown as recording|System audio|system audio|loopback|Meeting step|Meeting levels|: mic |: system |WARN|ERROR" $from3
  $note3 = Note-Text $notes3
  Set-Content -Path "$Out\note-loopback.md" -Value $note3 -Encoding UTF8
  if (-not $note3) { Fail "M3 no note was written" }
  elseif ($note3 -notmatch "printer" -and $loopSilent) {
    # Sokki's part still has to hold: its loopback started and it noticed the zeros.
    if (-not (Wait-Log "Loopback started on" $from3 1)) { Fail "M3 Sokki's loopback did not start" }
    if (-not (Wait-Log "System audio: rebuilding the tap|only exact zeros" $from3 1)) { Fail "M3 Sokki did not notice the silent loopback" }
    Step "M3 NOT CHECKABLE HERE: the runner's sound card passes sound on, but its loopback is silent without Sokki too; Sokki's loopback started and noticed the silence (check on a real PC)"
  }
  elseif ($note3 -notmatch "printer") { Fail "M3 what the PC played (WASAPI loopback) is not in the note" }
  else { Step "M3 the note has what the PC played" }
  Stop-Sokki $app
} catch { Fail "M3 stopped: $_"; Stop-Sokki $null }

# ---------- M4. Call detection ----------
try {
  Step "M4. Call detection: a made-up Zoom holds the microphone"
  $notes4 = "$Out\notes-detect"
  Remove-Item $notes4 -Recurse -Force -ErrorAction SilentlyContinue
  Meeting-Settings $notes4 "claude_cli" $false $true
  # The key's name is the program's path with # for \ (a colon in it, so
  # through .NET, not a PowerShell registry path).
  $keyPath = "Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone\NonPackaged\C:#Program Files#Zoom#bin#Zoom.exe"
  $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($keyPath)
  $QW = [Microsoft.Win32.RegistryValueKind]::QWord
  $key.SetValue("LastUsedTimeStart", [long](Get-Date).AddHours(-1).ToFileTime(), $QW)
  $key.SetValue("LastUsedTimeStop", [long](Get-Date).AddMinutes(-59).ToFileTime(), $QW)
  $from4 = (Log-Text).Length
  $app = Start-Sokki @{ SOKKI_TEST_MIC = $mic; SOKKI_TEST_AUTO = "1"; SOKKI_TEST_CALL_ANSWER = "record"; HF_HOME = $Hf }
  Start-Sleep -Seconds 8
  $callAt = Get-Date
  $key.SetValue("LastUsedTimeStart", [long](Get-Date).ToFileTime(), $QW)
  $key.SetValue("LastUsedTimeStop", [long]0, $QW)
  if (Wait-Log "Meeting start via call detection" $from4 30) {
    Step ("M4 recording started {0:N1} s after Zoom took the microphone" -f ((Get-Date) - $callAt).TotalSeconds)
  } else { Fail "M4 call detection started no recording" }
  Start-Sleep -Seconds ([Math]::Ceiling($micS + 1))
  [void](Play $call)
  $releasedAt = Get-Date
  $key.SetValue("LastUsedTimeStop", [long](Get-Date).ToFileTime(), $QW)
  if (Wait-Log "Meeting [^\n]*: mic " $from4 60) {
    Step ("M4 recording stopped {0:N1} s after Zoom let go of the microphone" -f ((Get-Date) - $releasedAt).TotalSeconds)
  } else { Fail "M4 the recording did not stop after the call" }
  $end = (Get-Date).AddMinutes(4)
  while ((Get-Date) -lt $end -and -not (Note-Text $notes4)) { Start-Sleep -Seconds 2 }
  Start-Sleep -Seconds 3
  Log-Lines "Call detection|call detection|Meeting prompt|call row|Zoom|shown as recording|: mic |Meeting step|WARN|ERROR" $from4
  $note4 = Note-Text $notes4
  Set-Content -Path "$Out\note-detect.md" -Value $note4 -Encoding UTF8
  if (-not $note4) { Fail "M4 no note was written" }
  Stop-Sokki $app
  $key.Close()
  [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKey($keyPath, $false)
} catch { Fail "M4 stopped: $_"; Stop-Sokki $null }

# ---------- M6. The sokki command, MCP, a workflow ----------
# Runs the app's sokki.exe; its output as text ($null when it failed).
# Not "Cli": PowerShell's alias cli (Clear-Item) wins over a function.
function Sokki-Cmd([string[]]$a, [string]$stdin = $null) {
  # Not $out: PowerShell's names ignore case, so it would hide $Out.
  $res = if ($null -ne $stdin) { $stdin | & $script:cli @a 2>&1 } else { & $script:cli @a 2>&1 }
  $code = $LASTEXITCODE
  $text = ($res | ForEach-Object { "$_" }) -join "`n"
  Add-Content -Path "$Out\cli.txt" -Value ("> sokki " + ($a -join " ") + "  (exit $code)`n" + $text + "`n") -Encoding UTF8
  if ($code -ne 0) { return $null }
  return $text
}
try {
  Step "M6. The sokki command, MCP for AI programs, a workflow in Git Bash"
  $script:cli = Join-Path (Split-Path $Exe) "resources\bin\sokki.exe"
  if (-not (Test-Path $script:cli)) { throw "the app has no sokki command at $script:cli" }
  $notes6 = "$Out\notes-cli"
  Remove-Item $notes6 -Recurse -Force -ErrorAction SilentlyContinue
  Meeting-Settings $notes6 "claude_cli" $true $false
  $hooks = "$Out\hooks"
  Remove-Item $hooks -Recurse -Force -ErrorAction SilentlyContinue
  $hooks = (New-Item -ItemType Directory -Force $hooks).FullName
  [IO.File]::WriteAllText("$hooks\hooks.toml", "[[hook]]`nname = `"note-ready`"`non = `"meeting.note_ready`"`nrun = `"./note-ready.sh`"`ntimeout = `"1m`"`n")
  # LF line ends: Git Bash runs it. It calls the app back through $SOKKI_BIN.
  [IO.File]::WriteAllText("$hooks\note-ready.sh", "#!/bin/sh`nprintf '%s %s\n' `"`$SOKKI_EVENT`" `"`$SOKKI_ID`" > ran.txt`ncat > event.json`n`"`$SOKKI_BIN`" status --json > status.json`n")
  $from6 = (Log-Text).Length
  $hold = [Math]::Ceiling($micS + $callS + 3)
  $app = Start-Sokki @{
    SOKKI_TEST_MIC = $mic; SOKKI_TEST_MEETING = "1"; SOKKI_TEST_SYSTEM = $call
    SOKKI_TEST_SYSTEM_DELAY_S = [string]([Math]::Ceiling($micS + 1)); SOKKI_TEST_HOLD_S = [string]$hold
    SOKKI_HOOKS_DIR = $hooks; HF_HOME = $Hf; FAKE_CLI_LOG = $claudeLog
  }
  if (-not (Wait-Log "Test mode: (meeting processed|the meeting failed|the meeting didn|no speech)" $from6 (120 + $hold))) { Fail "M6 the test meeting was not processed in time" }
  # The workflow: Git Bash ran the hook, and the hook reached the app.
  $end = (Get-Date).AddSeconds(90)
  while ((Get-Date) -lt $end -and -not (Test-Path "$hooks\status.json")) { Start-Sleep -Seconds 1 }
  Start-Sleep -Seconds 1
  $ran = [string](Get-Content "$hooks\ran.txt" -Raw -ErrorAction SilentlyContinue)
  if ($ran -match "^meeting\.note_ready \S+") { Step "M6 workflow: Git Bash ran the hook ($($ran.Trim()))" } else { Fail "M6 the hook on meeting.note_ready did not run" }
  try {
    $st = Get-Content "$hooks\status.json" -Raw | ConvertFrom-Json
    Step "M6 workflow: the hook asked the app through `$SOKKI_BIN (ok: $($st.ok))"
  } catch { Fail "M6 the hook's `"`$SOKKI_BIN`" status --json gave no JSON" }
  if (Test-Path "$hooks\event.json") {
    try { $ev = Get-Content "$hooks\event.json" -Raw | ConvertFrom-Json; Step "M6 workflow: the event on stdin ($($ev.event))" } catch { Fail "M6 the hook's stdin was not JSON" }
  }
  Get-ChildItem "$env:APPDATA\org.sokki.app\hooks" -Recurse -Filter *.log -ErrorAction SilentlyContinue | Select-Object -First 3 | ForEach-Object { Copy-Item $_.FullName "$Out\hook-$($_.Name)" }

  # The command over the socket.
  $t = Measure-Command { $status = Sokki-Cmd @("status", "--json") }
  if ($status) { Step ("M6 sokki status --json answered in {0:N0} ms" -f $t.TotalMilliseconds) } else { Fail "M6 sokki status failed (the app's socket)" }
  $notes = Sokki-Cmd @("notes", "--json")
  $n6 = if ($notes) { @(($notes | ConvertFrom-Json).notes).Count } else { 0 }
  if ($n6 -ge 1) { Step "M6 sokki notes: $n6 meeting(s)" } else { Fail "M6 sokki notes listed no meeting" }
  $hit = $null; $end = (Get-Date).AddSeconds(60)
  while ((Get-Date) -lt $end -and -not $hit) {
    $r = Sokki-Cmd @("search", "printer", "--json")
    if ($r -and $r -match "printer") { $hit = $r } else { Start-Sleep -Seconds 3 }
  }
  if ($hit) { Step "M6 sokki search finds the meeting's words" } else { Fail "M6 sokki search found nothing for a word of the meeting" }
  $from6b = (Log-Text).Length
  if ($null -ne (Sokki-Cmd @("meeting", "record"))) {
    if (Wait-Log "Meeting \S+ shown as recording" $from6b 15) { Step "M6 sokki meeting record started a recording" } else { Fail "M6 sokki meeting record started nothing" }
    Start-Sleep -Seconds 4
    [void](Sokki-Cmd @("meeting", "stop"))
    if (Wait-Log "Meeting [^\n]*: mic " $from6b 15) { Step "M6 sokki meeting stop stopped it" } else { Fail "M6 sokki meeting stop stopped nothing" }
  } else { Fail "M6 sokki meeting record failed" }

  # MCP: connect Claude Code (a made-up home), then a session.
  $mh = "$Out\mcp-home"
  Remove-Item $mh -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Force "$mh\.claude" | Out-Null
  New-Item -ItemType Directory -Force "$mh\AppData\Local\Packages\Claude_madeup123" | Out-Null
  $env:SOKKI_MCP_HOME = $mh
  [void](Sokki-Cmd @("mcp", "connect", "claude-code", "claude-desktop", "--json"))
  $mstat = Sokki-Cmd @("mcp", "status", "--json")
  Remove-Item Env:\SOKKI_MCP_HOME
  try {
    $cc = Get-Content "$mh\.claude.json" -Raw | ConvertFrom-Json
    if ($cc.mcpServers.sokki.command -ieq $script:cli) { Step "M6 MCP: Claude Code's .claude.json runs $($cc.mcpServers.sokki.command) mcp" } else { Fail "M6 MCP: Claude Code's entry runs '$($cc.mcpServers.sokki.command)'" }
    $msix = Get-Content "$mh\AppData\Local\Packages\Claude_madeup123\LocalCache\Roaming\Claude\claude_desktop_config.json" -Raw | ConvertFrom-Json
    $roam = Get-Content "$mh\AppData\Roaming\Claude\claude_desktop_config.json" -Raw | ConvertFrom-Json
    if ($msix.mcpServers.sokki -and $roam.mcpServers.sokki) { Step "M6 MCP: Claude Desktop's file and its MSIX copy have the entry" } else { Fail "M6 MCP: Claude Desktop's files lack the entry" }
  } catch { Fail "M6 MCP: the programs' files could not be read: $_" }
  if ($mstat -match '"state":"connected"') { Step "M6 MCP: sokki mcp status says connected" } else { Fail "M6 MCP: sokki mcp status does not say connected" }
  $session = @(
    '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"e2e","version":"1"}}}',
    '{"jsonrpc":"2.0","method":"notifications/initialized"}',
    '{"jsonrpc":"2.0","id":2,"method":"tools/list"}',
    '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"search","arguments":{"query":"printer"}}}'
  ) -join "`n"
  $answers = Sokki-Cmd @("mcp") $session
  if ($answers -and $answers -match '"id":2' -and $answers -match '"name":"search"') { Step "M6 MCP: initialize and tools/list answered" } else { Fail "M6 MCP: the server did not list its tools" }
  if ($answers -and $answers -match '"id":3' -and $answers -match "printer") { Step "M6 MCP: the search tool finds the meeting" } else { Fail "M6 MCP: the search tool found nothing" }

  # On the person's PATH (new terminals, Git Bash, Claude Code).
  $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
  $binDir = Split-Path $script:cli
  if (($userPath -split ";") -contains $binDir) { Step "M6 the sokki folder is on the user's PATH" } else { Fail "M6 the sokki folder is not on the user's PATH" }
  Log-Lines "Hook|hook|Local API|sokki command|AI programs|WARN|ERROR" $from6
  Stop-Sokki $app
} catch { Fail "M6 stopped: $_"; Stop-Sokki $null }

# ---------- M7. Classic Outlook (made up): calendar, reminder, mail ----------
try {
  Step "M7. Outlook (made up): its calendar, the reminder, the notes by mail"
  $ol = (New-Item -ItemType Directory -Force "$Out\outlook").FullName
  Get-ChildItem $ol -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue
  $wsc = (Resolve-Path "$PSScriptRoot\fake-outlook.wsc").Path
  $clsid = "{6F1E0C5A-3D2B-4F7A-9C1E-5B0D7A2E4C91}"
  function Reg-Default([string]$path, [string]$value) { New-Item -Path $path -Force | Out-Null; Set-Item -Path $path -Value $value }
  Reg-Default "HKCU:\Software\Classes\Outlook.Application" "Outlook.Application"
  Reg-Default "HKCU:\Software\Classes\Outlook.Application\CLSID" $clsid
  Reg-Default "HKCU:\Software\Classes\CLSID\$clsid" "Sokki test: a made-up Outlook"
  Reg-Default "HKCU:\Software\Classes\CLSID\$clsid\ProgID" "Outlook.Application"
  Reg-Default "HKCU:\Software\Classes\CLSID\$clsid\InprocServer32" "$env:windir\System32\scrobj.dll"
  New-ItemProperty -Path "HKCU:\Software\Classes\CLSID\$clsid\InprocServer32" -Name ThreadingModel -Value Apartment -Force | Out-Null
  Reg-Default "HKCU:\Software\Classes\CLSID\$clsid\ScriptletURL" $wsc
  # Outlook counts as set up with a profile.
  New-Item -Path "HKCU:\Software\Microsoft\Office\16.0\Outlook\Profiles\Outlook" -Force | Out-Null
  # Made-up events: one now (the meeting), one in a little over 3 minutes.
  $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
  $link = "https://teams.microsoft.com/l/meetup-join/19%3amadeup%40thread.v2/0"
  $utf8 = New-Object System.Text.UTF8Encoding $false
  [IO.File]::WriteAllText("$ol\events.txt", ((
    "Planning (made up)`t$($now - 60)`t$($now + 1800)`tMicrosoft Teams Meeting`tJoin: $link\nAgenda: the printers`t0`tSam Beispiel|sam.beispiel@example.org|1|1;Ada Muster|ada.muster@example.org|1|3;Room 2|room2@example.org|3|3",
    "Review (made up)`t$($now + 200)`t$($now + 2000)`tMicrosoft Teams Meeting`tJoin: $link`t1`tSam Beispiel|sam.beispiel@example.org|1|1;Ben Beispiel|ben.beispiel@example.org|1|5"
  ) -join "`n"), $utf8)
  [IO.File]::WriteAllText("$ol\inbox.txt", "stop.bitte@example.org`tRe: Notes: Planning`tStop, please\nthanks`t$($now - 3600)", $utf8)
  $env:SOKKI_FAKE_OUTLOOK_DIR = $ol
  # The made-up Outlook through COM, as Sokki calls it.
  try {
    $o = New-Object -ComObject Outlook.Application
    $ns = $o.GetNamespace("MAPI")
    Step "M7 the made-up Outlook answers through COM ($(if ($ns) { 'its namespace' } else { 'nothing' }))"
  } catch { Step "M7 PowerShell can't call the made-up Outlook: $_" }
  # Sokki reads the calendar only while OUTLOOK.EXE runs: a stand-in.
  $fakeExe = (New-Item -ItemType Directory -Force "$env:RUNNER_TEMP\fake-outlook").FullName + "\OUTLOOK.EXE"
  Copy-Item "$env:windir\System32\PING.EXE" $fakeExe -Force
  $olProc = Start-Process -FilePath $fakeExe -ArgumentList "-n", "1200", "127.0.0.1" -WindowStyle Hidden -PassThru

  $notes7 = "$Out\notes-outlook"
  Remove-Item $notes7 -Recurse -Force -ErrorAction SilentlyContinue
  Meeting-Settings $notes7 "claude_cli" $true $false
  Edit-Settings {
    param($s)
    $m = $s.meetings
    Set-Field $m "outlook_calendar" $true
    Set-Field $m "mail_notes_auto" $true
    Set-Field $m "mail_transcript" $true
    Set-Field $m "reminders_enabled" $true
    Set-Field $m "reminder_lead_s" 180
  }
  $from7 = (Log-Text).Length
  $hold = [Math]::Ceiling($micS + $callS + 3)
  $app = Start-Sokki @{
    SOKKI_TEST_MIC = $mic; SOKKI_TEST_MEETING = "1"; SOKKI_TEST_SYSTEM = $call
    SOKKI_TEST_SYSTEM_DELAY_S = [string]([Math]::Ceiling($micS + 1)); SOKKI_TEST_HOLD_S = [string]$hold
    SOKKI_TEST_NAME_SPEAKER = "Speaker 2=Ada Muster"
    SOKKI_TEST_MAIL_TO = "sokki-test@example.org"; SOKKI_TEST_MAIL_DELAY_S = "15"
    SOKKI_FAKE_OUTLOOK_DIR = $ol; HF_HOME = $Hf; FAKE_CLI_LOG = $claudeLog
  }
  if (Wait-Log "Meeting reminder shown: [^\n]*Teams" $from7 90) { Step "M7 the reminder showed for the Outlook event (Teams)" } else { Fail "M7 no reminder for the Outlook event" }
  if (-not (Wait-Log "Test mode: (meeting processed|the meeting failed|the meeting didn|no speech)" $from7 (420 + $hold))) { Fail "M7 the test meeting was not processed in time" }
  if (Wait-Log "notes mailed[^\n]* through Outlook|notes not mailed" $from7 150) {
    $l = Log-Since $from7
    if ($l -match "notes mailed[^\n]* through Outlook[^\n]*") { Step "M7 $($Matches[0])" } else { Fail "M7 the notes were not mailed: $(([regex]::Match($l, 'notes not mailed[^\n]*')).Value)" }
  } else { Fail "M7 no mail within 150 s after the meeting" }
  $sent = @(Get-ChildItem "$ol\sent-*.txt" -ErrorAction SilentlyContinue)
  if ($sent.Count -ge 1) {
    $mail = Get-Content $sent[0].FullName -Raw -Encoding UTF8
    Copy-Item $sent[0].FullName "$Out\outlook-sent.txt"
    if ($mail -match "To: sokki-test@example\.org; \r?\n") { Step "M7 Outlook sent it to the test address only" } else { Fail "M7 the mail went to: $(([regex]::Match($mail, 'To: [^\r\n]*')).Value)" }
    if ($mail -match "Subject: \S") { Step "M7 $(([regex]::Match($mail, 'Subject: [^\r\n]*')).Value)" } else { Fail "M7 the mail has no subject" }
    # The made-up summary (the fake Claude Code's) in the HTML, the meeting's
    # words in the attached transcript.
    if ($mail -match "TL;DR") { Step "M7 the mail holds the notes (HTML)" } else { Fail "M7 the mail lacks the notes" }
    if ($mail -match "Attachments: [^\r\n]*Transcript\.txt" -and $mail -match "Attachment text: [\s\S]*\[00:00\]") { Step "M7 the transcript went along as a file" } else { Fail "M7 no transcript attached" }
  } else { Fail "M7 Outlook sent nothing" }
  if (Log-Has "a stop reply put one more address on the objection list") { Step "M7 the stop reply in Outlook's inbox is on the objection list" } else { Fail "M7 Sokki did not read the stop reply in Outlook's inbox" }
  $olAsked = Get-Content "$ol\calls.txt" -Encoding UTF8 -ErrorAction SilentlyContinue
  foreach ($c in @($olAsked | Where-Object { $_ -match "^Restrict" } | Select-Object -First 2)) { Step "M7 Sokki asked Outlook: $c" }
  Log-Lines "Outlook|Calendar|reminder|mailed|Mail:|named" $from7
  Stop-Sokki $app
  if ($olProc -and -not $olProc.HasExited) { Stop-Process -Id $olProc.Id -Force }
  Remove-Item Env:\SOKKI_FAKE_OUTLOOK_DIR -ErrorAction SilentlyContinue
} catch { Fail "M7 stopped: $_"; Stop-Sokki $null }

# ---------- M8. Meeting with screen ----------
try {
  Step "M8. Meeting with screen: the screen recorded with the meeting, rendered with its sound"
  $mf = Test-Path "$env:WINDIR\System32\mfplat.dll"
  Step "M8 Media Foundation on this PC: $mf"
  # Something on the screen that changes: a window with a ticking clock.
  $card = "$env:RUNNER_TEMP\screen-card.ps1"
  Set-Content -Path $card -Encoding UTF8 -Value @'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$f = New-Object Windows.Forms.Form
$f.Text = "Sokki screen test"; $f.TopMost = $true; $f.Width = 900; $f.Height = 360
$f.StartPosition = "CenterScreen"; $f.BackColor = [Drawing.Color]::FromArgb(30, 60, 140)
$l = New-Object Windows.Forms.Label
$l.Dock = "Fill"; $l.ForeColor = [Drawing.Color]::White; $l.TextAlign = "MiddleCenter"
$l.Font = New-Object Drawing.Font("Segoe UI", 40, [Drawing.FontStyle]::Bold)
$f.Controls.Add($l)
$t = New-Object Windows.Forms.Timer; $t.Interval = 250
$t.Add_Tick({ $l.Text = "SCREEN TEST`n" + (Get-Date).ToString("HH:mm:ss.f") })
$t.Start(); [void]$f.ShowDialog()
'@
  $cardProc = Start-Process powershell -ArgumentList "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", $card -PassThru
  $videos = "$env:USERPROFILE\Videos\Sokki"
  Remove-Item $videos -Recurse -Force -ErrorAction SilentlyContinue
  $notes8 = "$Out\notes-screen"
  Remove-Item $notes8 -Recurse -Force -ErrorAction SilentlyContinue
  Meeting-Settings $notes8 "claude_cli" $false $false
  # A video's sound goes with the meeting's (Robin, 10 Dec 2026), by default
  # right after the note: run 48672542319 saw both videos lose it. Keep the
  # audio here, so the render's sound can be checked.
  Edit-Settings { param($s) Set-Field $s.meetings "keep_audio_days" 7 }
  $from8 = (Log-Text).Length
  $hold = [Math]::Max(16, [Math]::Ceiling($micS + $callS + 3))
  # Out at 6 s, back in at 10 s: two stretches, two videos.
  $app = Start-Sokki @{
    SOKKI_TEST_MIC = $mic; SOKKI_TEST_MEETING = "1"; SOKKI_TEST_SYSTEM = $call
    SOKKI_TEST_SYSTEM_DELAY_S = [string]([Math]::Ceiling($micS + 1)); SOKKI_TEST_HOLD_S = [string]$hold
    SOKKI_TEST_WITH_SCREEN = "1"; SOKKI_TEST_SCREEN_TOGGLE_AT_S = "6,10"
    HF_HOME = $Hf; FAKE_CLI_LOG = $claudeLog
  }
  if (-not (Wait-Log "Test mode: \d+ screen video\(s\) for meeting|the screen video: none|the screen video was not ready|the meeting failed|the meeting didn" $from8 (300 + $hold))) { Fail "M8 no screen video within $(300 + $hold) s" }
  Start-Sleep -Seconds 2
  Log-Lines "Screen video|screen button|screen video|Media Foundation|H.264|AAC" $from8
  $l = Log-Since $from8
  if ($l -match "Screen video [^\n]*\((\d+) ms to start\)") { Step "M8 the screen joined the meeting $($Matches[1]) ms after the start" }
  foreach ($m in [regex]::Matches($l, "screen button pressed [^\n]*")) { Step "M8 $($m.Value)" }
  $ready = [regex]::Matches($l, "screen video ready [^\n]*")
  foreach ($m in $ready) { Step "M8 $($m.Value)" }
  if ($ready.Count -ge 2) { Step "M8 two stretches of screen, two videos" }
  elseif ($ready.Count -eq 1) { Fail "M8 only one screen video (taking the screen out and back in should make two)" }
  else { Fail "M8 no screen video: $(([regex]::Match($l, '(screen video failed|Screen video[^\n]*(failed|could not|no frame)|screen_failed)[^\n]*')).Value)" }
  if ($l -match "real capture") { Step "M8 the screen itself was recorded (not a test file)" } elseif ($ready.Count) { Fail "M8 a test file stood in for the screen" }
  $mp4s = @(Get-ChildItem $videos -Recurse -Filter *.mp4 -ErrorAction SilentlyContinue | Sort-Object FullName)
  Step "M8 in the Videos folder: $(($mp4s | ForEach-Object { "$($_.Directory.Name)\$($_.Name) ($([int]($_.Length / 1KB)) KB)" }) -join ', ')"
  if ($mp4s.Count) {
    $ff = Get-Ffmpeg
    $i = 0
    foreach ($v in $mp4s) {
      $i++
      Copy-Item $v.FullName "$Out\screen-$i.mp4" -Force
      $probe = Native { & "$ff\bin\ffprobe.exe" -v error -show_entries "stream=codec_type,codec_name,width,height,sample_rate,nb_frames:format=duration" -of compact $v.FullName 2>&1 }
      Step "M8 video $i ffprobe: $(($probe | Out-String).Trim() -replace '\r?\n', ' | ')"
      $p = ($probe | Out-String)
      if ($p -notmatch "codec_name=h264") { Fail "M8 video $i has no H.264 picture" }
      if ($p -notmatch "codec_name=aac") { Fail "M8 video $i has no AAC sound" }
      $vol = (Native { & "$ff\bin\ffmpeg.exe" -hide_banner -nostats -i $v.FullName -map 0:a:0 -af volumedetect -f null NUL 2>&1 } | Select-String "mean_volume|max_volume") -join " "
      Step "M8 video $i sound: $vol"
      if ($vol -match "max_volume: -(9\d|\d{3})") { Fail "M8 video $i is silent" }
      Native { & "$ff\bin\ffmpeg.exe" -hide_banner -loglevel error -y -sseof -1 -i $v.FullName -frames:v 1 "$Shots\m8-screen-$i.png" 2>&1 } | Out-Null
      if (Test-Path "$Shots\m8-screen-$i.png") { Step "M8 video ${i}: its last frame is shots\m8-screen-$i.png" } else { Fail "M8 video ${i}: no frame could be taken from it" }
    }
  }
  $meta = @(Get-ChildItem $videos -Recurse -Filter video.json -ErrorAction SilentlyContinue)
  foreach ($j in $meta) { Step "M8 $($j.Directory.Name)\video.json: $((Get-Content $j.FullName -Raw) -replace '\s+', ' ')" }
  Stop-Sokki $app
} catch { Fail "M8 stopped: $_"; Stop-Sokki $null }
finally {
  # The test window goes, whatever happened: M5 photographs the window next.
  if ($cardProc -and -not $cardProc.HasExited) { Stop-Process -Id $cardProc.Id -Force }
}

# ---------- M5. The meetings page ----------
# Presses the first element named like one of $patterns, a button or not.
function Press-Any([int]$procId, [string[]]$patterns, [int]$secs = 10) {
  if (Press $procId $patterns 3) { return $true }
  $end = (Get-Date).AddSeconds($secs)
  while ((Get-Date) -lt $end) {
    $e = Find $procId $patterns
    if ($e) { $n = $e.Current.Name; Invoke-Element $e; Step "pressed `"$n`""; return $true }
    Start-Sleep -Milliseconds 400
  }
  return $false
}
# Texts in the window that say "Mac" as a word (not "machen").
function Mac-Texts([int]$procId) {
  foreach ($e in @(Elements $procId)) {
    try { $n = $e.Current.Name; if ($n -cmatch "\bMacs?\b") { $n } } catch {}
  }
}
try {
  Step "M5. The meetings page in the window"
  Meeting-Settings "$Out\notes-claude" "claude_cli" $true $false
  # The other phases start hidden in the tray; this one needs the window.
  Edit-Settings { param($s) Set-Field $s "start_hidden" $false }
  $app = Start-Sokki @{ SOKKI_TEST_MIC = $mic; SOKKI_TEST_AUTO = "1"; SOKKI_TEST_SHOW_MAIN = "1"; HF_HOME = $Hf }
  if (Wait-Text $app.Id @("Meetings") 60) {
    Start-Sleep -Seconds 2
    if (Press-Any $app.Id @("Meetings") 10) {
      Start-Sleep -Seconds 3
      Shot "m5-meetings"
      if (Press-Any $app.Id @("Fake meeting about the test*") 10) {
        Start-Sleep -Seconds 2; Shot "m5-meeting"
        foreach ($tab in @(@("Transcript", "Transkript"), @("AI Summary", "AI-Zusammenfassung"))) {
          if (Press-Any $app.Id $tab 5) { Start-Sleep -Seconds 2; Shot ("m5-" + ($tab[0].ToLower() -replace "\W", "-")) }
        }
      } else { Shot "m5-no-meeting"; Fail "M5 the meeting summarised by Claude Code is not in the list" }
      foreach ($m in @(Mac-Texts $app.Id)) { Fail "M5 the window says Mac: '$m'" }
    } else { Fail "M5 no Meetings in the sidebar" }
  } else {
    Shot "m5-no-window"
    $alive = -not $app.HasExited
    $wins = @(Get-Process sokki -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Id) '$($_.MainWindowTitle)' $($_.MainWindowHandle)" }) -join ", "
    $views = @(Get-Process msedgewebview2 -ErrorAction SilentlyContinue).Count
    Fail "M5 the window did not show (Sokki $($app.Id) alive: $alive; sokki processes: $wins; WebView2 processes: $views)"
  }
  Stop-Sokki $app
} catch { Fail "M5 stopped: $_"; Stop-Sokki $null }

# ---------- The log ----------
$log = Log-Since $from1
Set-Content -Path "$Out\sokki-meetings.log" -Value $log -Encoding UTF8
$errors = $log -split "`n" | Where-Object { $_ -match "\]\[ERROR\]" }
foreach ($e in $errors) { Step "log error: $($e.Trim())" }
if ($errors) { Fail "Sokki logged errors" }

if ($failed.Count) { Step "FAILED: $($failed -join '; ')"; exit 1 }
Step "PASSED"
